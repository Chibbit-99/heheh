use std::{
    fmt::Write,
    fs::Metadata,
    io::{self, ErrorKind},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::Command as Process,
    sync::Arc,
};

use base64::Engine;
use cef::*;
use scterra::{
    page_tools::print::{Duplex, PrintPlan, print_plan},
    print::{
        DEFAULT_PRINT, PrintChoice, PrinterChoice, pages_in, parse_page_ranges,
        print_choice_from_value,
    },
    web_ui::{Size, Variant, button_class, cx, icon, icon_button_class, input_class, select_class},
};
use tempfile::{Builder, NamedTempFile, TempDir};
use url::Url;

use super::{BrowserWindow, Command, TabId, WindowId, client, enqueue, focus_page, pages, state};

const ACTION_HOST: &str = "sc-print.invalid";
const MAX_PREVIEW: u32 = 12;

#[derive(Clone)]
pub(super) enum Action {
    Open,
    Close(u64),
    Form(u64, Url),
    Finished(u64, Result<Output, String>),
}

#[derive(Clone)]
pub(super) enum Output {
    Preview(Arc<Preview>),
    ChoosePdf {
        file: PathBuf,
        directory: Arc<TempDir>,
        filename: String,
    },
    Complete,
    Cancelled,
}

#[derive(Clone, Default)]
pub(super) struct Preview {
    pages: Option<u32>,
    sheets: Vec<(u32, String)>,
    printers: Vec<PrinterChoice>,
}

pub(super) struct Dialog {
    token: u64,
    source: TabId,
    address: String,
    title: String,
    dark: bool,
    view: BrowserView,
    overlay: OverlayController,
    directory: Arc<TempDir>,
    choice: PrintChoice,
    preview: Arc<Preview>,
    busy: bool,
    /// Busy saving or printing rather than drawing the preview.
    printing: bool,
    /// The pages and layout of the preview drawn last, or being drawn.
    previewed: String,
    problem: Option<String>,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        if let Some(host) = self.view.browser().and_then(|browser| browser.host()) {
            host.close_browser(1);
        }
        if self.overlay.is_valid() != 0 {
            self.overlay.destroy();
        }
    }
}

pub(super) fn resize(window: &BrowserWindow, bounds: &Rect) {
    let overlay = window
        .borrow()
        .print_dialog
        .as_ref()
        .map(|dialog| dialog.overlay.clone());
    if let Some(overlay) = overlay.filter(|overlay| overlay.is_valid() != 0) {
        overlay.set_bounds(Some(&Rect {
            x: 0,
            y: 0,
            width: bounds.width,
            height: bounds.height,
        }));
    }
}

pub(super) fn run(window: &BrowserWindow, action: Action) {
    match action {
        Action::Open => open(window),
        Action::Close(token) => close(window, token),
        Action::Form(token, form) => submit(window, token, &form),
        Action::Finished(token, result) => finished(window, token, result),
    }
}

fn open(window: &BrowserWindow) {
    let Some(host) = super::browser(window).and_then(|browser| browser.host()) else {
        return;
    };
    let (id, source, native, mut context, dark) = {
        let state = window.borrow();
        if state.print_dialog.is_some() {
            return;
        }
        let Some(native) = state.window.clone() else {
            return;
        };
        let dark = state
            .profile
            .lock()
            .ok()
            .map_or(state.system_dark, |profile| {
                profile.data.settings.theme.is_dark(state.system_dark)
            });
        (state.id, state.active, native, state.context.clone(), dark)
    };
    let Ok(directory) = Builder::new().prefix("scterra-print-").tempdir() else {
        host.print();
        return;
    };
    let source_page = super::active_saved(window);
    let token = rand::random::<u64>();
    let css = pages::styles();
    let kit = scterra::web_ui::internal_styles();
    let extra_css = include_str!("print_dialog.css");
    let theme = if dark { "dark" } else { "light" };
    let page = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Print</title>
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; base-uri 'none'; form-action https://{ACTION_HOST}">
        <style>{css}{kit}{extra_css}</style></head><body data-theme="{theme}"></body></html>"#
    );
    let address = format!(
        "data:text/html;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(page)
    );
    let mut client = DialogClient::new(id, token, address.clone());
    let Some(view) = browser_view_create(
        Some(&mut client),
        Some(&CefString::from(address.as_str())),
        Some(&BrowserSettings::default()),
        None,
        Some(&mut context),
        Some(&mut DialogView::new()),
    ) else {
        host.print();
        return;
    };
    let Some(overlay) =
        native.add_overlay_view(Some(&mut View::from(&view)), DockingMode::CUSTOM, 1)
    else {
        host.print();
        return;
    };
    let directory = Arc::new(directory);
    let dialog = Dialog {
        token,
        source,
        address: source_page.url,
        title: source_page.title,
        dark,
        view: view.clone(),
        overlay: overlay.clone(),
        directory: directory.clone(),
        choice: PrintChoice {
            destination: "pdf".into(),
            ..DEFAULT_PRINT
        },
        preview: Arc::default(),
        busy: true,
        printing: false,
        previewed: preview_key("", false),
        problem: None,
    };
    window.borrow_mut().print_dialog = Some(dialog);
    let bounds = native.bounds();
    resize(window, &bounds);
    overlay.set_visible(1);
    view.request_focus();
    paint_current(window);
    generate_pdf(
        &host,
        id,
        token,
        directory,
        Stage::Preview(String::new()),
        false,
        "",
    );
}

fn close(window: &BrowserWindow, token: u64) {
    let removed = {
        let mut state = window.borrow_mut();
        state
            .print_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.token == token)
            .then(|| state.print_dialog.take())
            .flatten()
    };
    if removed.is_some() {
        drop(removed);
        focus_page(window);
    }
}

fn source_host(window: &BrowserWindow, token: u64) -> Option<BrowserHost> {
    let state = window.borrow();
    let dialog = state
        .print_dialog
        .as_ref()
        .filter(|dialog| dialog.token == token)?;
    state
        .tabs
        .iter()
        .find(|tab| tab.id == dialog.source && tab.saved.url == dialog.address)?
        .view
        .as_ref()?
        .browser()?
        .host()
}

fn submit(window: &BrowserWindow, token: u64, route: &Url) {
    let action = pages::parameter(route, "action");
    if action == "close" {
        close(window, token);
        return;
    }
    let Some(host) = source_host(window, token) else {
        finished(
            window,
            token,
            Err("This page changed. Open Print preview again.".into()),
        );
        return;
    };
    if action == "system" {
        close(window, token);
        host.print();
        return;
    }
    if !matches!(action.as_str(), "preview" | "print")
        || !window
            .borrow()
            .print_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.token == token && !dialog.busy)
    {
        return;
    }
    let Some(choice) = choice_from_form(route) else {
        finished(window, token, Err("Invalid print options.".into()));
        return;
    };
    let staged = {
        let mut state = window.borrow_mut();
        let id = state.id;
        let Some(dialog) = state
            .print_dialog
            .as_mut()
            .filter(|dialog| dialog.token == token && !dialog.busy)
        else {
            return;
        };
        let page_count = dialog.preview.pages.unwrap_or(u32::MAX);
        dialog.choice = choice.clone();
        match print_plan(
            Some(&choice),
            &dialog.preview.printers,
            &dialog.title,
            page_count,
        ) {
            Ok(plan) => {
                dialog.busy = true;
                dialog.printing = action == "print";
                if action == "preview" {
                    dialog.previewed = preview_key(&choice.pages, choice.landscape);
                }
                dialog.problem = None;
                Ok((id, dialog.directory.clone(), plan, dialog.choice.clone()))
            }
            // The original's words for a page list it can't read.
            Err(problem) if problem.starts_with("Pages must") => Err(match dialog.preview.pages {
                Some(count) => format!("Use page numbers from 1 to {count}, like 1-3, 5."),
                None => "Use page numbers such as 1-3, 5.".into(),
            }),
            Err(problem) => Err(problem),
        }
    };
    let (id, directory, plan, choice) = match staged {
        Ok(staged) => staged,
        Err(problem) => {
            finished(window, token, Err(problem));
            return;
        }
    };
    paint_current(window);
    if action == "preview" {
        generate_pdf(
            &host,
            id,
            token,
            directory,
            Stage::Preview(choice.pages),
            choice.landscape,
            "",
        );
        return;
    }
    match plan {
        PrintPlan::Pdf {
            file_name,
            landscape,
            ranges,
        } => {
            generate_pdf(
                &host,
                id,
                token,
                directory,
                Stage::Save(file_name),
                landscape,
                ranges.as_deref().unwrap_or(""),
            );
        }
        PrintPlan::Printer {
            name,
            copies,
            landscape,
            color,
            duplex,
            zero_based_ranges,
        } => {
            let ranges = zero_based_ranges
                .iter()
                .map(|range| {
                    let from = range.from + 1;
                    let to = range.to + 1;
                    if from == to {
                        from.to_string()
                    } else {
                        format!("{from}-{to}")
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            generate_pdf(
                &host,
                id,
                token,
                directory,
                Stage::Printer {
                    name,
                    copies,
                    color,
                    duplex,
                },
                landscape,
                &ranges,
            );
        }
        PrintPlan::SystemDialog => unreachable!("a custom choice was supplied"),
    }
}

fn choice_from_form(route: &Url) -> Option<PrintChoice> {
    let destination = pages::parameter(route, "destination");
    let copies = if destination == "pdf" {
        1
    } else {
        pages::parameter(route, "copies").parse::<u8>().ok()?
    };
    let pages = if pages::parameter(route, "page-selection") == "custom" {
        pages::parameter(route, "pages")
    } else {
        String::new()
    };
    print_choice_from_value(&serde_json::json!({
        "destination": destination, "pages": pages, "copies": copies,
        "landscape": pages::parameter(route, "layout") == "landscape",
        "color": pages::parameter(route, "color") != "mono",
        "twoSided": pages::parameter(route, "duplex") == "on",
    }))
}

#[derive(Clone)]
enum Stage {
    Preview(String),
    Save(String),
    Printer {
        name: String,
        copies: u8,
        color: bool,
        duplex: Duplex,
    },
}

fn generate_pdf(
    host: &BrowserHost,
    window: WindowId,
    token: u64,
    directory: Arc<TempDir>,
    stage: Stage,
    landscape: bool,
    ranges: &str,
) {
    let file = directory
        .path()
        .join(format!("{:016x}.pdf", rand::random::<u64>()));
    let settings = PdfPrintSettings {
        landscape: i32::from(landscape),
        print_background: 1,
        page_ranges: CefString::from(ranges),
        ..Default::default()
    };
    let address = CefString::from(file.to_string_lossy().as_ref());
    host.print_to_pdf(
        Some(&address),
        Some(&settings),
        Some(&mut PdfDone::new(window, token, directory, file, stage)),
    );
}

wrap_pdf_print_callback! {
    struct PdfDone { window: WindowId, token: u64, directory: Arc<TempDir>, file: PathBuf, stage: Stage }

    impl PdfPrintCallback {
        fn on_pdf_print_finished(&self, _path: Option<&CefString>, ok: i32) {
            if ok == 0 {
                report(self.window, self.token, Err("Chromium could not prepare this document. Check the page range or use the system print dialog.".into()));
                return;
            }
            let (window, token, directory, file, stage) =
                (self.window, self.token, self.directory.clone(), self.file.clone(), self.stage.clone());
            std::thread::spawn(move || {
                let result = match stage {
                    Stage::Preview(pages) => Ok(Output::Preview(Arc::new(read_preview(&file, &pages)))),
                    Stage::Save(filename) => Ok(Output::ChoosePdf { file: file.clone(), directory, filename }),
                    Stage::Printer { name, copies, color, duplex } => print(&file, &name, copies, color, duplex).map(|_| Output::Complete),
                };
                if !matches!(result, Ok(Output::ChoosePdf { .. })) {
                    let _ = std::fs::remove_file(&file);
                }
                report(window, token, result);
            });
        }
    }
}

fn report(window: WindowId, token: u64, result: Result<Output, String>) {
    enqueue(
        window,
        Command::PrintDialog(Action::Finished(token, result)),
    );
}

fn finished(window: &BrowserWindow, token: u64, result: Result<Output, String>) {
    let mut choose = None;
    {
        let mut state = window.borrow_mut();
        let id = state.id;
        let Some(dialog) = state
            .print_dialog
            .as_mut()
            .filter(|dialog| dialog.token == token)
        else {
            return;
        };
        match result {
            Err(problem) => {
                dialog.problem = Some(problem);
                dialog.busy = false;
                dialog.printing = false;
            }
            Ok(Output::Preview(preview)) => {
                if dialog.preview.printers.is_empty()
                    && dialog.choice.destination == "pdf"
                    && dialog.preview.pages.is_none()
                    && let Some(printer) = preview
                        .printers
                        .iter()
                        .find(|printer| printer.is_default)
                        .or(preview.printers.first())
                {
                    dialog.choice.destination.clone_from(&printer.name);
                }
                dialog.preview = preview;
                dialog.busy = false;
                dialog.printing = false;
            }
            Ok(Output::ChoosePdf {
                file,
                directory,
                filename,
            }) => {
                choose = Some((id, dialog.view.clone(), file, directory, filename));
            }
            Ok(Output::Cancelled) => {
                dialog.busy = false;
                dialog.printing = false;
            }
            Ok(Output::Complete) => {
                drop(state);
                close(window, token);
                return;
            }
        }
    }
    if let Some((id, view, file, directory, filename)) = choose {
        if let Some(host) = view.browser().and_then(|browser| browser.host()) {
            let mut filters = CefStringList::new();
            filters.append("PDF|.pdf");
            host.run_file_dialog(
                FileDialogMode::SAVE,
                Some(&CefString::from("Save as PDF")),
                Some(&CefString::from(filename.as_str())),
                Some(&mut filters),
                Some(&mut SavePdf::new(id, token, file, directory)),
            );
        } else {
            finished(window, token, Err("The save dialog is unavailable.".into()));
        }
    }
    paint_current(window);
}

wrap_run_file_dialog_callback! {
    struct SavePdf { window: WindowId, token: u64, file: PathBuf, directory: Arc<TempDir> }

    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, paths: Option<&mut CefStringList>) {
            let active = state(self.window).is_some_and(|window| {
                window.borrow().print_dialog.as_ref().is_some_and(|dialog| dialog.token == self.token)
            });
            if !active { return; }
            let Some(destination) = super::file_actions::selected_path(paths) else {
                let _ = std::fs::remove_file(&self.file);
                report(self.window, self.token, Ok(Output::Cancelled));
                return;
            };
            let target = selected_file(&destination);
            let (window, token, file, directory) = (self.window, self.token, self.file.clone(), self.directory.clone());
            std::thread::spawn(move || {
                let result = target.and_then(|target| save_pdf(&file, &destination, target.as_ref()))
                    .map(|_| Output::Complete).map_err(|error| format!("Could not save PDF. {error}"));
                let _ = std::fs::remove_file(file);
                drop(directory);
                report(window, token, result);
            });
        }
    }
}

fn selected_file(path: &Path) -> io::Result<Option<Metadata>> {
    match path.symlink_metadata() {
        Ok(metadata) if metadata.is_file() => Ok(Some(metadata)),
        Ok(_) => Err(io::Error::new(
            ErrorKind::InvalidInput,
            "Choose a regular file.",
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn save_pdf(source: &Path, destination: &Path, expected: Option<&Metadata>) -> io::Result<()> {
    let parent = destination
        .parent()
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "Choose a file to save."))?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    io::copy(&mut std::fs::File::open(source)?, temporary.as_file_mut())?;
    temporary.as_file().sync_all()?;
    if let Some(expected) = expected {
        let unchanged = selected_file(destination)?.is_some_and(|actual| {
            actual.dev() == expected.dev()
                && actual.ino() == expected.ino()
                && actual.len() == expected.len()
                && actual.modified().ok() == expected.modified().ok()
        });
        if !unchanged {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                "The selected file changed. Choose a destination again.",
            ));
        }
        // The native save dialog already confirmed replacing this file.
        temporary.persist(destination)?;
    } else {
        temporary.persist_noclobber(destination)?;
    }
    Ok(())
}

fn read_preview(file: &Path, page_selection: &str) -> Preview {
    let pages = Process::new("pdfinfo")
        .env("LC_ALL", "C")
        .arg(file)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .find_map(|line| line.strip_prefix("Pages:")?.trim().parse().ok())
        });
    let sheets = pages
        .and_then(|count| parse_page_ranges(page_selection, count))
        .map(|ranges| {
            pages_in(&ranges)
                .take(MAX_PREVIEW as usize)
                .filter_map(|page| {
                    let number = page.to_string();
                    let output = Process::new("pdftoppm")
                        .args([
                            "-png",
                            "-scale-to",
                            "320",
                            "-f",
                            &number,
                            "-l",
                            &number,
                            "-singlefile",
                        ])
                        .arg(file)
                        .output()
                        .ok()?;
                    (output.status.success()
                        && !output.stdout.is_empty()
                        && output.stdout.len() <= 512 * 1024)
                        .then(|| {
                            (
                                page,
                                base64::engine::general_purpose::STANDARD.encode(output.stdout),
                            )
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    Preview {
        pages,
        sheets,
        printers: printers(),
    }
}

fn printers() -> Vec<PrinterChoice> {
    let Some(output) = Process::new("lpstat")
        .env("LC_ALL", "C")
        .args(["-p", "-d"])
        .output()
        .ok()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let default = text
        .lines()
        .find_map(|line| line.strip_prefix("system default destination: "))
        .map(str::trim);
    text.lines()
        .filter_map(|line| {
            let name = line.strip_prefix("printer ")?.split_whitespace().next()?;
            if name.is_empty()
                || name.starts_with('-')
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
            {
                return None;
            }
            Some(PrinterChoice {
                name: name.into(),
                display_name: name.into(),
                is_default: default == Some(name),
            })
        })
        .collect()
}

fn print(file: &Path, name: &str, copies: u8, color: bool, duplex: Duplex) -> Result<(), String> {
    let sides = match duplex {
        Duplex::Simplex => "sides=one-sided",
        Duplex::ShortEdge => "sides=two-sided-short-edge",
        Duplex::LongEdge => "sides=two-sided-long-edge",
    };
    let color = if color {
        "print-color-mode=color"
    } else {
        "print-color-mode=monochrome"
    };
    let output = Process::new("lp")
        .args([
            "-d",
            name,
            "-n",
            &copies.to_string(),
            "-o",
            sides,
            "-o",
            color,
        ])
        .arg(file)
        .output()
        .map_err(|_| "The printer is unavailable. Try the system print dialog.".to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err("The printer refused the document.".into())
    }
}

fn paint_current(window: &BrowserWindow) {
    let markup = {
        let state = window.borrow();
        let Some(dialog) = state.print_dialog.as_ref() else {
            return;
        };
        (dialog.view.clone(), render(&dialog.markup()))
    };
    if let Some(frame) = markup.0.browser().and_then(|browser| browser.main_frame())
        && CefString::from(&frame.url())
            .to_string()
            .starts_with("data:text/html;base64,")
        && let Ok(markup) = serde_json::to_string(&markup.1)
    {
        let script = CefString::from(format!("({PAINT})({markup});").as_str());
        frame.execute_java_script(Some(&script), None, 0);
    }
}

/// The page's live parts, run once it has loaded.
const SCRIPT: &str = include_str!("print_dialog.js");

/// Draws the box the first time, and after that only what the browser decides: the preview, the
/// problem, the button and the form's state, so what is being typed or chosen stays as it is.
const PAINT: &str = r#"(markup) => {
  const old = document.querySelector('form[data-print]')
  if (!old) {
    document.body.innerHTML = markup
  } else {
    const next = document.createElement('div')
    next.innerHTML = markup
    const fresh = next.querySelector('form[data-print]')
    for (const selector of ['[data-print-preview-area]', '[data-print-problem]', '[data-print-submit]', '[data-print-no-printers]']) {
      const before = document.querySelector(selector)
      const after = next.querySelector(selector)
      if (before && after) before.replaceWith(after)
    }
    for (const name of ['pages', 'busy', 'printing', 'previewed']) {
      if (fresh.dataset[name] === undefined) delete old.dataset[name]
      else old.dataset[name] = fresh.dataset[name]
    }
    const list = old.querySelector('select[name=destination]')
    const printers = fresh.querySelector('select[name=destination]')
    if (list && printers && list.options.length !== printers.options.length) list.replaceWith(printers)
    // Off only while the first preview is drawn: a disabled list isn't sent with the form.
    else if (list && printers) list.disabled = printers.disabled
    old.querySelector('input[name=pages]').placeholder = fresh.querySelector('input[name=pages]').placeholder
  }
  window.__scPrint?.sync()
}"#;

/// What the box shows, apart from the Chromium views it is drawn in.
struct Markup<'a> {
    choice: &'a PrintChoice,
    preview: &'a Preview,
    busy: bool,
    printing: bool,
    problem: Option<&'a str>,
    dark: bool,
    previewed: &'a str,
}

impl Dialog {
    fn markup(&self) -> Markup<'_> {
        Markup {
            choice: &self.choice,
            preview: &self.preview,
            busy: self.busy,
            printing: self.printing,
            problem: self.problem.as_deref(),
            dark: self.dark,
            previewed: &self.previewed,
        }
    }
}

/// The pages and layout a preview is drawn for, as the page script compares them.
fn preview_key(pages: &str, landscape: bool) -> String {
    format!(
        "{}|{}",
        pages.trim(),
        if landscape { "landscape" } else { "portrait" }
    )
}

const FIELD_LABEL: &str = "text-2xs font-semibold tracking-[0.06em] text-text-muted uppercase";
const SEGMENT: &str = "grid h-7 flex-1 cursor-pointer place-items-center rounded-sm px-3 text-sm font-medium whitespace-nowrap text-text-muted transition-colors hover:bg-surface-hover hover:text-text peer-checked:bg-text peer-checked:text-surface peer-checked:hover:bg-text peer-checked:hover:text-surface peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-focus-ring";

/// The original's `Field`: a small capitalised label over its control.
fn field(label: &str, class: &str, body: &str) -> String {
    format!(
        r#"<div class="{}"><span class="{FIELD_LABEL}">{label}</span>{body}</div>"#,
        cx(&["flex flex-col gap-1.5", class])
    )
}

/// The kit's `Segmented`, as radio buttons so the form sends the choice by itself.
fn segmented(label: &str, name: &str, options: &[(&str, &str)], chosen: &str) -> String {
    let mut out = format!(
        r#"<div role="radiogroup" aria-label="{label}" class="flex gap-0.5 rounded-md border border-border bg-surface p-[3px]">"#
    );
    for (value, text) in options {
        let checked = if *value == chosen { " checked" } else { "" };
        let _ = write!(
            out,
            r#"<label class="flex flex-1"><input type="radio" name="{name}" value="{value}" class="peer sr-only"{checked}><span class="{SEGMENT}">{text}</span></label>"#
        );
    }
    out.push_str("</div>");
    out
}

fn render(view: &Markup) -> String {
    let choice = view.choice;
    let to_pdf = choice.destination == "pdf";
    let count = view.preview.pages;
    let ranges = count.and_then(|count| parse_page_ranges(&choice.pages, count));
    let chosen = ranges.as_ref().map(|ranges| pages_in(ranges).count());

    let mut sheets = String::new();
    for (page, image) in &view.preview.sheets {
        let _ = write!(
            sheets,
            r#"<figure class="flex flex-col items-center gap-1.5"><div class="print-sheet grid place-items-center overflow-hidden rounded-sm bg-[white] p-2 shadow-1 transition-[width,height] duration-150"><img alt="Page {page}" class="max-h-full max-w-full object-contain" src="data:image/png;base64,{image}"></div><figcaption class="text-2xs text-text-muted tabular-nums">{page}</figcaption></figure>"#
        );
    }
    if let Some(more) = chosen
        .filter(|chosen| *chosen > MAX_PREVIEW as usize && !view.preview.sheets.is_empty())
        .map(|chosen| chosen - MAX_PREVIEW as usize)
    {
        let _ = write!(
            sheets,
            r#"<p class="w-full text-center text-xs text-text-muted">and {more} more</p>"#
        );
    }
    let sheets = if !sheets.is_empty() {
        format!(r#"<div class="flex flex-wrap content-start justify-center gap-5">{sheets}</div>"#)
    } else {
        // Drawing the page takes a moment, and needs Poppler's tools.
        let note = if view.busy {
            "Preparing the preview…"
        } else {
            "Page thumbnails are unavailable."
        };
        format!(r#"<p class="grid h-full place-items-center text-text-muted">{note}</p>"#)
    };
    let no_pages = count.is_some() && ranges.is_none();
    let preview = format!(
        r#"<div data-print-preview-area class="contents"><div data-print-sheets class="contents"{}>{sheets}</div><p data-print-none class="grid h-full place-items-center text-text-muted"{}>No pages chosen</p></div>"#,
        if no_pages { " hidden" } else { "" },
        if no_pages { "" } else { " hidden" },
    );

    let count_text = match (count, chosen) {
        (Some(_), Some(pages)) if to_pdf => {
            format!("{pages} {}", if pages == 1 { "page" } else { "pages" })
        }
        (Some(_), Some(pages)) => {
            let sheets =
                (pages * usize::from(choice.copies)).div_ceil(if choice.two_sided { 2 } else { 1 });
            format!(
                "{sheets} {} of paper",
                if sheets == 1 { "sheet" } else { "sheets" }
            )
        }
        (Some(_), None) if to_pdf => "0 pages".into(),
        (Some(_), None) => "0 sheets of paper".into(),
        _ => String::new(),
    };

    let mut destination = format!(
        r#"<select name="destination" aria-label="Destination" class="{}"{}>"#,
        select_class(""),
        if view.busy && view.preview.pages.is_none() {
            " disabled"
        } else {
            ""
        }
    );
    for printer in &view.preview.printers {
        let _ = write!(
            destination,
            r#"<option value="{}"{}>{}</option>"#,
            pages::escape(&printer.name),
            if printer.name == choice.destination {
                " selected"
            } else {
                ""
            },
            pages::escape(&printer.display_name)
        );
    }
    let _ = write!(
        destination,
        r#"<option value="pdf"{}>Save as PDF</option></select><span data-print-no-printers class="text-xs text-text-muted"{}>No printers found. You can still save as PDF.</span>"#,
        if to_pdf { " selected" } else { "" },
        if view.preview.printers.is_empty() && !view.busy {
            ""
        } else {
            " hidden"
        }
    );

    let placeholder = count.map_or_else(
        || "e.g. 1-3, 5".to_owned(),
        |count| format!("e.g. 1-{}, {count}", count.min(3)),
    );
    let custom = !choice.pages.is_empty();
    let pages_field = format!(
        r#"{}<input name="pages" aria-label="Page range" aria-invalid="{no_pages}" maxlength="200" spellcheck="false" autocomplete="off" placeholder="{}" value="{}" class="print-range {}">"#,
        segmented(
            "Pages",
            "page-selection",
            &[("all", "All"), ("custom", "Custom")],
            if custom { "custom" } else { "all" }
        ),
        pages::escape(&placeholder),
        pages::escape(&choice.pages),
        input_class("")
    );
    let copies = format!(
        r#"<input type="number" name="copies" aria-label="Copies" min="1" max="99" value="{}" class="{}">"#,
        choice.copies,
        input_class("")
    );
    let switch = format!(
        r#"<label class="print-paper flex items-center justify-between gap-3">Print on both sides<input type="checkbox" role="switch" name="duplex" aria-label="Print on both sides" class="peer sr-only"{}><span aria-hidden="true" class="relative h-5 w-9 shrink-0 rounded-full bg-border-strong transition-colors peer-checked:bg-accent peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-focus-ring after:absolute after:top-0.5 after:left-0.5 after:size-4 after:rounded-full after:bg-surface after:shadow-1 after:transition-transform peer-checked:after:translate-x-4"></span></label>"#,
        if choice.two_sided { " checked" } else { "" }
    );
    let problem = view.problem.map_or_else(String::new, |problem| {
        format!(
            r#"<p role="alert" class="text-xs text-danger">{}</p>"#,
            pages::escape(problem)
        )
    });
    let label = match (view.busy && view.printing, to_pdf) {
        (true, true) => "Saving…",
        (true, false) => "Printing…",
        (false, true) => "Save",
        (false, false) => "Print",
    };
    let disabled = view.busy || chosen == Some(0) || no_pages;
    let submit = format!(
        r#"<button type="submit" name="action" value="print" data-print-submit class="{}"{}><span data-print-icon="pdf"{}>{}</span><span data-print-icon="printer"{}>{}</span><span data-print-label>{label}</span></button>"#,
        button_class(Variant::Primary, Size::Md, "flex-1"),
        if disabled { " disabled" } else { "" },
        if to_pdf { "" } else { " hidden" },
        icon("file-down", 14, 1.75, ""),
        if to_pdf { " hidden" } else { "" },
        icon("printer", 14, 1.75, ""),
    );
    let state = format!(
        r#"{}{}{} data-previewed="{}""#,
        count.map_or_else(String::new, |count| format!(r#" data-pages="{count}""#)),
        if view.busy { " data-busy" } else { "" },
        if view.printing { " data-printing" } else { "" },
        pages::escape(view.previewed),
    );
    let close = format!("https://{ACTION_HOST}/change?action=close");
    let theme = if view.dark { "dark" } else { "light" };
    format!(
        r#"<div class="print-backdrop grid place-items-center p-6" data-theme="{theme}"><a class="print-scrim" href="{close}" aria-hidden="true" tabindex="-1"></a><div role="dialog" aria-modal="true" aria-label="Print" class="print-dialog relative flex h-[min(640px,100%)] w-[min(880px,100%)] overflow-hidden rounded-lg border border-border bg-surface shadow-2"><section aria-label="Preview" class="min-w-0 flex-1 overflow-y-auto bg-bg p-6">{preview}</section><form data-print action="https://{ACTION_HOST}/change" method="get" aria-label="Print settings" class="flex w-80 shrink-0 flex-col border-l border-border"{state}><header class="flex h-12 shrink-0 items-center justify-between border-b border-border pr-2 pl-4"><h2 class="font-semibold">Print</h2><span data-print-count class="ml-auto pr-2 text-xs text-text-muted tabular-nums">{count_text}</span><a href="{close}" aria-label="Close" data-tooltip="Close" class="{}">{}</a></header><div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4">{}{}{}{}{}{switch}<div data-print-problem>{problem}</div></div><footer class="flex shrink-0 flex-col gap-2 border-t border-border p-4"><div class="flex gap-2">{submit}<a href="{close}" class="{}">Cancel</a><button type="submit" name="action" value="preview" hidden data-print-preview></button></div><a href="https://{ACTION_HOST}/change?action=system" class="self-start text-xs text-text-muted underline-offset-2 hover:text-text hover:underline">Use the system print dialog…</a></footer></form></div></div>"#,
        icon_button_class(true, ""),
        icon("x", 14, 1.75, ""),
        field("Destination", "", &destination),
        field("Pages", "", &pages_field),
        field("Copies", "print-paper", &copies),
        field(
            "Layout",
            "",
            &segmented(
                "Layout",
                "layout",
                &[("portrait", "Portrait"), ("landscape", "Landscape")],
                if choice.landscape {
                    "landscape"
                } else {
                    "portrait"
                }
            )
        ),
        field(
            "Colour",
            "print-paper",
            &segmented(
                "Colour",
                "color",
                &[("color", "Colour"), ("mono", "Black and white")],
                if choice.color { "color" } else { "mono" }
            )
        ),
        button_class(Variant::Ghost, Size::Md, ""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(pages: Option<u32>, sheets: usize, printers: bool) -> Preview {
        Preview {
            pages,
            sheets: (1..=sheets as u32)
                .map(|page| (page, "AA==".into()))
                .collect(),
            printers: if printers {
                vec![PrinterChoice {
                    name: "office".into(),
                    display_name: "Office printer".into(),
                    is_default: true,
                }]
            } else {
                Vec::new()
            },
        }
    }

    fn markup<'a>(choice: &'a PrintChoice, preview: &'a Preview, busy: bool) -> Markup<'a> {
        Markup {
            choice,
            preview,
            busy,
            printing: false,
            problem: None,
            dark: false,
            previewed: "|portrait",
        }
    }

    #[test]
    fn draws_the_original_box_for_saving_as_pdf() {
        let choice = PrintChoice {
            destination: "pdf".into(),
            ..DEFAULT_PRINT
        };
        let preview = preview(Some(14), 12, false);
        let html = render(&markup(&choice, &preview, false));
        assert!(html.contains(r#"<h2 class="font-semibold">Print</h2>"#));
        assert!(html.contains(">14 pages</span>"));
        assert!(html.contains(r#"<option value="pdf" selected>Save as PDF</option>"#));
        assert!(
            html.contains(r#"data-print-no-printers class="text-xs text-text-muted">No printers"#)
        );
        assert!(html.contains(r#"role="radiogroup" aria-label="Pages""#));
        assert!(html.contains(r#"value="all" class="peer sr-only" checked"#));
        assert!(html.contains(r#"placeholder="e.g. 1-3, 14""#));
        assert!(html.contains(r#"role="radiogroup" aria-label="Layout""#));
        assert!(html.contains(r#"role="switch" name="duplex""#));
        assert!(html.contains("and 2 more"));
        assert_eq!(html.matches("<figure").count(), 12);
        assert!(html.contains(r#"<span data-print-label>Save</span>"#));
        assert!(html.contains("Use the system print dialog…"));
        assert!(html.contains(r#" data-pages="14" data-previewed="|portrait""#));
        assert!(!html.contains("Update preview"));
    }

    #[test]
    fn counts_sheets_of_paper_for_a_printer() {
        let choice = PrintChoice {
            destination: "office".into(),
            pages: "1-3".into(),
            copies: 2,
            two_sided: true,
            ..DEFAULT_PRINT
        };
        let preview = preview(Some(5), 3, true);
        let mut view = markup(&choice, &preview, true);
        view.printing = true;
        let html = render(&view);
        assert!(html.contains(">3 sheets of paper</span>"));
        assert!(html.contains(r#"<option value="office" selected>Office printer</option>"#));
        assert!(html.contains(r#"value="custom" class="peer sr-only" checked"#));
        assert!(html.contains(r#"<span data-print-label>Printing…</span>"#));
        assert!(html.contains(r#"data-print-submit class="#) && html.contains(" disabled>"));
        assert!(html.contains(" data-busy data-printing"));
    }

    #[test]
    fn a_range_outside_the_document_chooses_no_pages() {
        let choice = PrintChoice {
            destination: "pdf".into(),
            pages: "9".into(),
            ..DEFAULT_PRINT
        };
        let preview = preview(Some(4), 0, false);
        let html = render(&markup(&choice, &preview, false));
        assert!(html.contains(r#"<p data-print-none class="grid h-full place-items-center text-text-muted">No pages chosen</p>"#));
        assert!(html.contains(r#"aria-invalid="true""#));
        assert_eq!(preview_key(" 1-2 ", true), "1-2|landscape");
    }
}

wrap_client! {
    struct DialogClient { window: WindowId, token: u64, address: String }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(client::LifespanEvents::new(0, 0))
        }
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(DialogNavigation::new(self.window, self.token, self.address.clone()))
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(DialogLoad::new(self.window, self.token))
        }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(DialogKeys::new(self.window, self.token))
        }
    }
}

wrap_browser_view_delegate! {
    struct DialogView {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

wrap_request_handler! {
    struct DialogNavigation { window: WindowId, token: u64, address: String }

    impl RequestHandler {
        fn on_before_browse(
            &self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>,
            gesture: i32, redirected: i32,
        ) -> i32 {
            let (Some(frame), Some(request)) = (frame, request) else { return 1 };
            if frame.is_main() == 0 || redirected != 0 { return 1; }
            let target = CefString::from(&request.url()).to_string();
            let current = CefString::from(&frame.url()).to_string();
            if matches!(current.as_str(), "" | "about:blank") && target == self.address {
                return 0;
            }
            if gesture != 0 && current == self.address
                && let Ok(route) = Url::parse(&target)
                && route.scheme() == "https"
                && route.host_str() == Some(ACTION_HOST)
                && route.path() == "/change"
            {
                enqueue(self.window, Command::PrintDialog(Action::Form(self.token, route)));
            }
            1
        }
    }
}

wrap_load_handler! {
    struct DialogLoad { window: WindowId, token: u64 }

    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            let Some(frame) = frame.filter(|frame| frame.is_main() != 0) else { return };
            if let Some(window) = state(self.window) {
                let visible = window.borrow().print_dialog.as_ref().is_some_and(|dialog| dialog.token == self.token);
                if visible {
                    frame.execute_java_script(Some(&CefString::from(SCRIPT)), None, 0);
                    paint_current(&window);
                }
            }
        }
    }
}

wrap_keyboard_handler! {
    struct DialogKeys { window: WindowId, token: u64 }

    impl KeyboardHandler {
        fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut sys::XEvent>, _shortcut: Option<&mut i32>) -> i32 {
            if event.is_some_and(|event| event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 27) {
                enqueue(self.window, Command::PrintDialog(Action::Close(self.token)));
                return 1;
            }
            0
        }
    }
}
