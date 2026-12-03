//! Passive downloads-panel data for caller-provided rows. This never
//! opens files, changes transfers, invokes controls, or loads previews.

use crate::library::{DownloadInfo, DownloadState, download_line, is_picture_file};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DownloadControl {
    OpenWhenDone { pressed: bool },
    Pause,
    Resume,
    Cancel,
    CopyImage,
    ShowInFolder,
    RemoveFromList,
}

impl DownloadControl {
    pub fn accessible_label(self, filename: &str) -> String {
        match self {
            Self::OpenWhenDone { .. } => format!("Open {filename} when it's done"),
            Self::Pause => format!("Pause {filename}"),
            Self::Resume => format!("Resume {filename}"),
            Self::Cancel => format!("Cancel {filename}"),
            Self::CopyImage => format!("Copy {filename}"),
            Self::ShowInFolder => format!("Show {filename} in its folder"),
            Self::RemoveFromList => format!("Remove {filename} from the list"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProgressAmount {
    Indeterminate,
    Determinate {
        aria_percent: u8,
        visual_percent: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownloadProgress {
    pub label: String,
    pub paused: bool,
    pub amount: ProgressAmount,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownloadRowView<'a> {
    /// Plain text; consumers must render it as text rather than markup.
    pub filename: &'a str,
    pub caption: String,
    pub struck_through: bool,
    pub open_title: Option<String>,
    pub progress: Option<DownloadProgress>,
    pub controls: Vec<DownloadControl>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownloadsPanelView<'a> {
    pub active_count: usize,
    pub can_clear_finished: bool,
    pub empty_message: Option<&'static str>,
    pub rows: Vec<DownloadRowView<'a>>,
}

pub fn download_row_view(download: &DownloadInfo) -> DownloadRowView<'_> {
    use DownloadControl as Control;
    use DownloadState as State;

    let filename = download.filename.as_str();
    let state = download.state;
    let completed = state == State::Completed;
    let progress = (!state.finished()).then(|| {
        let amount = if download.total_bytes == 0 {
            ProgressAmount::Indeterminate
        } else {
            let percent =
                (download.received_bytes as f64 / download.total_bytes as f64).min(1.0) * 100.0;
            ProgressAmount::Determinate {
                aria_percent: percent.round() as u8,
                visual_percent: percent.max(2.0),
            }
        };
        DownloadProgress {
            label: format!("{filename} progress"),
            paused: state == State::Paused,
            amount,
        }
    });

    let controls = match state {
        State::Progressing | State::Paused => vec![
            Control::OpenWhenDone {
                pressed: download.open_when_done,
            },
            if state == State::Paused {
                Control::Resume
            } else {
                Control::Pause
            },
            Control::Cancel,
        ],
        State::Completed if is_picture_file(filename) => {
            vec![Control::CopyImage, Control::ShowInFolder]
        }
        State::Completed => vec![Control::ShowInFolder],
        State::Cancelled => Vec::new(),
        State::Interrupted => vec![Control::RemoveFromList],
    };

    DownloadRowView {
        filename,
        caption: download_line(
            state,
            download.received_bytes,
            download.total_bytes,
            download.speed,
        ),
        struck_through: matches!(state, State::Cancelled | State::Interrupted),
        open_title: completed.then(|| format!("Open {filename}")),
        progress,
        controls,
    }
}

/// Present rows in the supplied order. All availability flags describe the
/// display only; nothing here dispatches or authorizes actions.
pub fn downloads_panel_view(downloads: &[DownloadInfo]) -> DownloadsPanelView<'_> {
    let rows: Vec<_> = downloads.iter().map(download_row_view).collect();
    let active_count = rows.iter().filter(|row| row.progress.is_some()).count();
    DownloadsPanelView {
        active_count,
        can_clear_finished: active_count < rows.len(),
        empty_message: rows
            .is_empty()
            .then_some("Files you download show here with their progress."),
        rows,
    }
}
