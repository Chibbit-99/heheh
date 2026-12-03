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
    let extra_css = include_str!("print_dialog.css");
    let theme = if dark { "dark" } else { "light" };
    let page = format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Print</title>
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; base-uri 'none'; form-action https://{ACTION_HOST}">
        <style>{css}{extra_css}</style></head><body data-theme="{theme}"></body></html>"#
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
                dialog.problem = None;
                Ok((id, dialog.directory.clone(), plan, dialog.choice.clone()))
            }
            Err(problem) if dialog.preview.pages.is_none() && problem.starts_with("Pages must") => {
                Err("Use page numbers such as 1-3, 5.".into())
            }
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
            }
            Ok(Output::Preview(preview)) => {
                if dialog.preview.printers.is_empty()
                    && dialog.choice.destination == "pdf"
                    && dialog.preview.pages.is_none()
                {
                    if let Some(printer) = preview
                        .printers
                        .iter()
                        .find(|printer| printer.is_default)
                        .or(preview.printers.first())
                    {
                        dialog.choice.destination.clone_from(&printer.name);
                    }
                }
                dialog.preview = preview;
                dialog.busy = false;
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
        (dialog.view.clone(), render(dialog))
    };
    if let Some(frame) = markup.0.browser().and_then(|browser| browser.main_frame())
        && CefString::from(&frame.url())
            .to_string()
            .starts_with("data:text/html;base64,")
        && let Ok(markup) = serde_json::to_string(&markup.1)
    {
        let script = CefString::from(format!("document.body.innerHTML={markup};").as_str());
        frame.execute_java_script(Some(&script), None, 0);
    }
}

fn render(dialog: &Dialog) -> String {
    let choice = &dialog.choice;
    let print_to_pdf = choice.destination == "pdf";
    let mut sheets = String::new();
    for (page, image) in &dialog.preview.sheets {
        let _ = write!(
            sheets,
            r#"<figure><img alt="Page {page}" src="data:image/png;base64,{image}"><figcaption>{page}</figcaption></figure>"#
        );
    }
    if sheets.is_empty() {
        sheets.push_str(if dialog.busy {
            "<p>Preparing the preview…</p>"
        } else {
            "<p>Page thumbnails are unavailable.</p>"
        });
    }
    let selected_pages = dialog
        .preview
        .pages
        .and_then(|count| parse_page_ranges(&choice.pages, count))
        .map(|ranges| pages_in(&ranges).count());
    if let Some(count) = selected_pages.filter(|count| *count > MAX_PREVIEW as usize)
        && !dialog.preview.sheets.is_empty()
    {
        let _ = write!(
            sheets,
            r#"<p class="print-more">and {} more</p>"#,
            count - MAX_PREVIEW as usize
        );
    }
    let count = selected_pages.map_or_else(String::new, |count| {
        if print_to_pdf {
            format!("{count} {}", if count == 1 { "page" } else { "pages" })
        } else {
            let count =
                (count * usize::from(choice.copies)).div_ceil(if choice.two_sided { 2 } else { 1 });
            format!(
                "{count} {} of paper",
                if count == 1 { "sheet" } else { "sheets" }
            )
        }
    });
    let selected = |value| if value { " selected" } else { "" };
    let mut destination = String::new();
    for printer in &dialog.preview.printers {
        let _ = write!(
            destination,
            r#"<option value="{}"{}>{}</option>"#,
            pages::escape(&printer.name),
            selected(printer.name == choice.destination),
            pages::escape(&printer.display_name)
        );
    }
    let _ = write!(
        destination,
        "<option value=\"pdf\"{}>Save as PDF</option>",
        selected(print_to_pdf)
    );
    let problem = dialog
        .problem
        .as_deref()
        .map_or_else(String::new, |problem| {
            format!("<p role=\"alert\">{}</p>", pages::escape(problem))
        });
    let no_printers = if dialog.preview.printers.is_empty() && !dialog.busy {
        "<small>No printers found. You can still save as PDF.</small>"
    } else {
        ""
    };
    let disabled = if dialog.busy { " disabled" } else { "" };
    let button = if dialog.busy {
        "Preparing…"
    } else if print_to_pdf {
        "Save"
    } else {
        "Print"
    };
    let title = pages::escape(&dialog.title);
    let theme = if dialog.dark { "dark" } else { "light" };
    format!(
        r#"<div class="print-backdrop" data-theme="{theme}">
        <a class="print-scrim" href="https://{ACTION_HOST}/change?action=close" aria-hidden="true" tabindex="-1"></a>
        <div class="print-dialog" role="dialog" aria-modal="true" aria-label="Print">
        <section class="print-preview" aria-label="Preview">{sheets}</section>
        <form action="https://{ACTION_HOST}/change" method="get" aria-label="Print settings">
          <header><h1>Print</h1><span>{count}</span><a href="https://{ACTION_HOST}/change?action=close" aria-label="Close">×</a></header>
          <div class="print-settings">
            <div class="print-title">{title}</div>
            <label>Destination<select name="destination">{destination}</select>{no_printers}</label>
            <label>Pages<select name="page-selection"><option value="all">All</option><option value="custom"{}>Custom</option></select></label>
            <label class="print-range">Page range<input name="pages" aria-label="Page range" maxlength="200" placeholder="e.g. 1-3, 5" value="{}"></label>
            <label class="print-paper">Copies<input type="number" name="copies" min="1" max="99" value="{}"></label>
            <label>Layout<select name="layout"><option value="portrait">Portrait</option><option value="landscape"{}>Landscape</option></select></label>
            <label class="print-paper">Colour<select name="color"><option value="color">Colour</option><option value="mono"{}>Black and white</option></select></label>
            <label class="print-paper print-check"><input type="checkbox" name="duplex"{}>Print on both sides</label>
            {problem}
          </div>
          <footer>
            <div><button class="print-submit" name="action" value="print"{disabled}>{button}</button><button name="action" value="preview"{disabled}>Update preview</button><a href="https://{ACTION_HOST}/change?action=close">Cancel</a></div>
            <a href="https://{ACTION_HOST}/change?action=system">Use the system print dialog…</a>
          </footer>
        </form></div></div>"#,
        selected(!choice.pages.is_empty()),
        pages::escape(&choice.pages),
        choice.copies,
        selected(choice.landscape),
        selected(!choice.color),
        if choice.two_sided { " checked" } else { "" }
    )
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
            if frame.is_some_and(|frame| frame.is_main() != 0) && let Some(window) = state(self.window) {
                let visible = window.borrow().print_dialog.as_ref().is_some_and(|dialog| dialog.token == self.token);
                if visible { paint_current(&window); }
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
