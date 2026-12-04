use serde::{Deserialize, Serialize};

pub use crate::download_rules::*;
pub use crate::download_text::DownloadState;
use crate::download_text::{self, DownloadText};

impl DownloadState {
    pub fn finished(self) -> bool {
        !matches!(self, Self::Progressing | Self::Paused)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadInfo {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub path: String,
    pub received_bytes: u64,
    pub total_bytes: u64,
    pub state: DownloadState,
    pub started_at: u64,
    #[serde(default)]
    pub speed: Option<u64>,
    #[serde(default)]
    pub open_when_done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAction {
    Pause,
    Resume,
    Cancel,
    Open,
    Show,
    Remove,
    OpenWhenDone,
    CopyImage,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Downloads(Vec<DownloadInfo>);

impl Downloads {
    pub fn mark_interrupted(&mut self) {
        for entry in self.0.iter_mut().filter(|entry| !entry.state.finished()) {
            entry.state = DownloadState::Interrupted;
        }
    }

    pub fn save(&mut self, mut entry: DownloadInfo) {
        entry.speed = None;
        entry.open_when_done = false;
        self.remove(&entry.id);
        self.0.push(entry);
    }

    pub fn list(&self) -> Vec<&DownloadInfo> {
        let mut items: Vec<_> = self.0.iter().collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.started_at));
        items.truncate(500);
        items
    }

    pub fn remove(&mut self, id: &str) {
        self.0.retain(|item| item.id != id);
    }

    pub fn clear_finished(&mut self) -> usize {
        let before = self.0.len();
        self.0.retain(|item| !item.state.finished());
        before - self.0.len()
    }

    pub(crate) fn finished_ids_since(&self, since: u64) -> std::collections::BTreeSet<String> {
        // The original range operation iterates list(), including its 500-row
        // bound. Clear finished (without a range) deliberately has no bound.
        self.list()
            .into_iter()
            .filter(|item| item.state.finished() && item.started_at >= since)
            .map(|item| item.id.clone())
            .collect()
    }

    pub fn clear_finished_since(&mut self, since: u64) -> usize {
        let ids = self.finished_ids_since(since);
        self.0.retain(|item| !ids.contains(&item.id));
        ids.len()
    }
}

pub fn is_picture_file(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "avif"
        )
    })
}

pub fn short_bytes(count: u64) -> String {
    download_text::short_bytes(count as f64)
}

pub fn download_line(
    state: DownloadState,
    received: u64,
    total: u64,
    speed: Option<u64>,
) -> String {
    download_text::download_line(DownloadText {
        state,
        received_bytes: received as f64,
        total_bytes: total as f64,
        speed: speed.map(|bytes| bytes as f64),
    })
}
