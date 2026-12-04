//! sc://downloads, as the original's `DownloadsPage`: a count and the list's actions, then every
//! download in one box, newest first, with its progress and what can be done with it.

use std::fmt::Write;

use url::Url;

use crate::{
    download_text::{DownloadState, DownloadText, download_line},
    profile::{Download, DownloadStatus},
    web_ui::{
        Size, Variant, button_class, cx, empty_state, escape, icon, icon_button, input_class,
    },
};

pub const PAGE: &str = "sc://downloads/";
/// How often the page draws itself again while a download is running, as the original polled.
pub const POLL_MS: u32 = 1000;

pub fn state(status: DownloadStatus) -> DownloadState {
    match status {
        DownloadStatus::Running => DownloadState::Progressing,
        DownloadStatus::Paused => DownloadState::Paused,
        DownloadStatus::Complete => DownloadState::Completed,
        DownloadStatus::Cancelled => DownloadState::Cancelled,
        DownloadStatus::Interrupted => DownloadState::Interrupted,
    }
}

/// The status line under a download's name: "18 B · Done", "1 MB of 4 MB · 2 MB/s · 2 seconds left".
pub fn line(download: &Download) -> String {
    download_line(DownloadText {
        state: state(download.status),
        received_bytes: download.received as f64,
        total_bytes: download.total.unwrap_or_default() as f64,
        speed: download.speed.map(|speed| speed as f64),
    })
}

/// A file's name split before its extension, which renaming keeps: ("report", ".pdf").
pub fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

/// The new name a rename asks for: the stem typed, with the old extension kept. `None` when it's
/// empty or would leave the file's folder.
pub fn renamed(current: &str, typed: &str) -> Option<String> {
    let stem = typed.trim();
    if stem.is_empty() || stem == "." || stem == ".." || stem.contains(['/', '\\', '\0']) {
        return None;
    }
    Some(format!("{stem}{}", split_extension(current).1))
}

pub fn change_url(id: u32, action: &str) -> String {
    let mut url = Url::parse("sc://downloads/change").expect("downloads change URL");
    url.query_pairs_mut()
        .append_pair("id", &id.to_string())
        .append_pair("action", action);
    url.into()
}

fn action_button(
    label: &str,
    id: u32,
    action: &str,
    class: &str,
    extra: &str,
    content: &str,
) -> String {
    icon_button(
        label,
        None,
        false,
        class,
        &format!(r#" data-href="{}"{extra}"#, escape(&change_url(id, action))),
        content,
    )
}

fn rename_form(download: &Download, error: &str) -> String {
    let (stem, extension) = split_extension(&download.name);
    let extension = if extension.is_empty() {
        String::new()
    } else {
        format!(
            r#"<span class="text-xs text-text-faint">{}</span>"#,
            escape(extension)
        )
    };
    let note = if error.is_empty() {
        String::new()
    } else {
        format!(
            r#"<span role="alert" class="text-xs text-danger">{}</span>"#,
            escape(error)
        )
    };
    format!(
        r#"<form action="sc://downloads/change" method="get" class="flex min-w-0 flex-1 flex-col gap-1" data-escape-href="{PAGE}"><input type="hidden" name="id" value="{id}"><input type="hidden" name="action" value="rename"><div class="flex items-center gap-1.5"><input name="name" required data-autofocus="select" spellcheck="false" autocomplete="off" aria-label="New name for {name}" class="{input}" value="{stem}">{extension}<button type="submit" class="{rename}">Rename</button><a href="{PAGE}" class="{cancel}">Cancel</a></div>{note}</form>"#,
        id = download.id,
        name = escape(&download.name),
        input = input_class("min-w-0 flex-1"),
        stem = escape(stem),
        rename = button_class(Variant::Primary, Size::Md, ""),
        cancel = button_class(Variant::Ghost, Size::Md, ""),
    )
}

fn row(output: &mut String, download: &Download, renaming: Option<u32>, error: &str) {
    let running = download.status.active();
    let completed = download.status == DownloadStatus::Complete;
    let failed = matches!(
        download.status,
        DownloadStatus::Cancelled | DownloadStatus::Interrupted
    );
    let title = if completed && renaming != Some(download.id) {
        r#" title="Drag the file into another app""#
    } else {
        ""
    };
    let _ = write!(
        output,
        r#"<li{title} class="{}">"#,
        cx(&[
            "group flex min-h-16 items-center gap-3 px-3 py-2.5 first:rounded-t-[inherit] last:rounded-b-[inherit] hover:bg-surface-hover",
            if completed {
                "cursor-grab active:cursor-grabbing"
            } else {
                ""
            },
        ])
    );
    if renaming == Some(download.id) && completed {
        output.push_str(&rename_form(download, error));
        output.push_str("</li>");
        return;
    }
    let _ = write!(
        output,
        r#"<span aria-hidden="true" class="{}">{}</span>"#,
        cx(&[
            "grid size-9 shrink-0 place-items-center rounded-md border border-border",
            if running {
                "bg-surface text-accent"
            } else {
                "bg-bg text-text-muted"
            },
        ]),
        if running {
            icon("arrow-down-to-line", 16, 1.75, "")
        } else {
            icon("file", 16, 1.75, "")
        }
    );
    let progress = if running {
        let fraction = download
            .total
            .filter(|total| *total > 0)
            .map(|total| (download.received as f64 / total as f64).min(1.0));
        format!(
            r#"<span class="block h-1 overflow-hidden rounded-full bg-surface-active"><span class="{}" style="width: {}%"></span></span>"#,
            cx(&[
                "block h-full rounded-full",
                if download.status == DownloadStatus::Paused {
                    "bg-text-faint"
                } else {
                    "bg-accent"
                },
            ]),
            (fraction.unwrap_or(0.3) * 100.0).max(2.0)
        )
    } else {
        String::new()
    };
    let _ = write!(
        output,
        r#"<div class="flex min-w-0 flex-1 flex-col gap-1"><span class="{}">{}</span>{progress}<span class="truncate text-xs text-text-faint tabular-nums">{}</span></div>"#,
        cx(&[
            "truncate",
            if failed {
                "text-text-muted line-through decoration-text-faint"
            } else {
                "font-medium"
            }
        ]),
        escape(&download.name),
        escape(&line(download)),
    );
    let id = download.id;
    if running {
        let (label, class) = if download.open_when_done {
            ("Opens when it’s done", "bg-surface-active text-accent")
        } else {
            ("Open when it’s done", "")
        };
        output.push_str(&action_button(
            label,
            id,
            "open-when-done",
            class,
            &format!(r#" aria-pressed="{}""#, download.open_when_done),
            &icon("square-arrow-out-up-right", 14, 1.75, ""),
        ));
    }
    match download.status {
        DownloadStatus::Running => output.push_str(&action_button(
            "Pause",
            id,
            "pause",
            "",
            "",
            &icon("pause", 14, 2.0, ""),
        )),
        DownloadStatus::Paused => output.push_str(&action_button(
            "Resume",
            id,
            "resume",
            "",
            "",
            &icon("play", 14, 2.0, ""),
        )),
        _ => {}
    }
    if running {
        output.push_str(&action_button(
            "Cancel",
            id,
            "cancel",
            "",
            "",
            &icon("x", 15, 2.0, ""),
        ));
    }
    if completed {
        let _ = write!(
            output,
            r#"<span class="flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">{}{}</span><button type="button" data-href="{}" class="{}">Open</button>"#,
            icon_button(
                "Rename",
                None,
                false,
                "",
                &format!(r#" data-href="{}""#, escape(&format!("{PAGE}?rename={id}"))),
                &icon("pencil", 14, 1.75, ""),
            ),
            action_button(
                "Show in folder",
                id,
                "show",
                "",
                "",
                &icon("folder-open", 14, 1.75, "")
            ),
            escape(&change_url(id, "open")),
            button_class(Variant::Secondary, Size::Sm, ""),
        );
    }
    if !running {
        output.push_str(&action_button(
            "Remove from list",
            id,
            "remove",
            "opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100",
            "",
            &icon("x", 14, 1.75, ""),
        ));
    }
    output.push_str("</li>");
}

/// The page under its heading. `downloads` are oldest first, as the profile keeps them.
pub fn render(downloads: &[Download], renaming: Option<u32>, error: &str) -> String {
    let mut downloads = downloads.iter().rev().collect::<Vec<_>>();
    downloads.sort_by_key(|download| std::cmp::Reverse(download.started_at()));
    downloads.truncate(500);
    if downloads.is_empty() {
        return empty_state(
            "download",
            "No downloads yet",
            "Files you download appear here, with their progress.",
            false,
        );
    }
    let running = downloads
        .iter()
        .filter(|download| download.status.active())
        .count();
    let count = format!(
        "{} {}{}",
        downloads.len(),
        if downloads.len() == 1 {
            "file"
        } else {
            "files"
        },
        if running > 0 {
            format!(", {running} in progress")
        } else {
            String::new()
        }
    );
    let mut output = format!(
        r##"<div class="flex items-center justify-between gap-2"{poll}><span class="px-1 text-xs text-text-faint">{count}</span><span class="flex items-center gap-1"><a href="sc://settings/#browsing" class="{ghost}">Folders and rules</a><button type="button" data-href="sc://downloads/change?action=clear" accesskey="c" class="{secondary}"{disabled}>Clear finished</button></span></div><ul aria-label="Downloads" class="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">"##,
        poll = if running > 0 && renaming.is_none() {
            format!(r#" data-poll="{POLL_MS}""#)
        } else {
            String::new()
        },
        ghost = button_class(Variant::Ghost, Size::Sm, ""),
        secondary = button_class(Variant::Secondary, Size::Sm, ""),
        disabled = if running == downloads.len() {
            " disabled"
        } else {
            ""
        },
    );
    for download in downloads {
        row(&mut output, download, renaming, error);
    }
    output.push_str("</ul>");
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download(id: u32, name: &str, status: DownloadStatus) -> Download {
        Download {
            id,
            repository_id: None,
            url: "https://example.com/file".into(),
            name: name.into(),
            path: format!("/tmp/{name}"),
            received: 18,
            total: Some(36),
            status,
            changed_ms: 0,
            started_ms: 0,
            speed: None,
            open_when_done: false,
        }
    }

    #[test]
    fn renaming_keeps_the_extension_and_the_folder() {
        assert_eq!(
            split_extension("report.final.pdf"),
            ("report.final", ".pdf")
        );
        assert_eq!(split_extension(".bashrc"), (".bashrc", ""));
        assert_eq!(split_extension("README"), ("README", ""));
        assert_eq!(renamed("report.pdf", " notes "), Some("notes.pdf".into()));
        assert_eq!(renamed("report.pdf", "../x"), None);
        assert_eq!(renamed("report.pdf", "  "), None);
        assert_eq!(renamed("report.pdf", ".."), None);
    }

    #[test]
    fn page_counts_files_and_offers_what_each_state_allows() {
        let downloads = [
            download(1, "done.txt", DownloadStatus::Complete),
            download(2, "going.zip", DownloadStatus::Running),
            download(3, "failed.iso", DownloadStatus::Interrupted),
        ];
        let html = render(&downloads, None, "");
        assert!(html.contains(">3 files, 1 in progress</span>"));
        assert!(html.contains(r#"data-poll="1000""#));
        assert!(html.find("failed.iso").unwrap() < html.find("done.txt").unwrap());
        assert!(html.contains(r#"aria-label="Pause""#) && html.contains(r#"aria-label="Cancel""#));
        assert!(
            html.contains(r#"aria-label="Open when it’s done""#)
                && html.contains(r#"aria-pressed="false""#)
        );
        assert!(html.contains("style=\"width: 50%\""));
        assert!(html.contains(r#"aria-label="Show in folder""#) && html.contains(">Open</button>"));
        assert!(html.contains("line-through decoration-text-faint\">failed.iso</span>"));
        assert!(html.contains(">Failed. Try again from the page.</span>"));
        assert!(html.contains(">36 B · Done</span>"));
        assert_eq!(html.matches(r#"aria-label="Remove from list""#).count(), 2);
    }

    #[test]
    fn rename_form_replaces_its_row() {
        let downloads = [download(7, "photo.jpeg", DownloadStatus::Complete)];
        let html = render(&downloads, Some(7), "That name is taken.");
        assert!(html.contains(r#"aria-label="New name for photo.jpeg""#));
        assert!(html.contains(r#"value="photo""#) && html.contains(">.jpeg</span>"));
        assert!(html.contains(">That name is taken.</span>"));
        assert!(!html.contains(r#"aria-label="Show in folder""#));
    }

    #[test]
    fn nothing_downloaded_says_so() {
        let html = render(&[], None, "");
        assert!(html.contains("No downloads yet") && html.contains("with their progress."));
        let only_running = [download(1, "a", DownloadStatus::Paused)];
        assert!(render(&only_running, None, "").contains(r#" disabled>Clear finished</button>"#));
    }
}
