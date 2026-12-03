use std::{collections::BTreeMap, path::Path};

use cef::*;
use scterra::profile::{Download, DownloadStatus};

use super::{APP, BrowserWindow, SharedProfile, flush};

#[derive(Default)]
pub struct Transfers {
    next: u32,
    ids: BTreeMap<u32, u32>,
    controls: BTreeMap<u32, DownloadItemCallback>,
}

impl Transfers {
    pub fn seed(next: u32) -> Self {
        Self {
            next,
            ..Self::default()
        }
    }

    fn identify(&mut self, engine: u32) -> Option<u32> {
        if let Some(id) = self.ids.get(&engine) {
            return Some(*id);
        }
        self.next = self.next.checked_add(1)?;
        self.ids.insert(engine, self.next);
        Some(self.next)
    }
}

pub fn update(
    profile: &SharedProfile,
    item: &DownloadItem,
    callback: Option<&mut DownloadItemCallback>,
) {
    if item.is_valid() == 0 {
        return;
    }
    let path = CefString::from(&item.full_path()).to_string();
    if path.is_empty() {
        return;
    }
    let status = if item.is_complete() != 0 {
        DownloadStatus::Complete
    } else if item.is_canceled() != 0 {
        DownloadStatus::Cancelled
    } else if item.is_interrupted() != 0 {
        DownloadStatus::Interrupted
    } else if item.is_paused() != 0 {
        DownloadStatus::Paused
    } else {
        DownloadStatus::Running
    };
    let id = APP.with(|state| {
        let mut state = state.borrow_mut();
        let app = state.as_mut()?;
        let transfers = &mut app.transfers;
        let id = transfers.identify(item.id())?;
        if status.active() {
            if let Some(callback) = callback {
                transfers.controls.insert(id, callback.clone());
            }
        } else {
            transfers.controls.remove(&id);
        }
        Some(id)
    });
    let Some(id) = id else { return };
    let name = Path::new(&path)
        .file_name()
        .and_then(|file| file.to_str())
        .unwrap_or("Download")
        .to_owned();
    let record = Download {
        id,
        url: CefString::from(&item.url()).to_string(),
        name,
        path,
        received: u64::try_from(item.received_bytes()).unwrap_or_default(),
        total: u64::try_from(item.total_bytes()).ok(),
        status,
        changed_ms: scterra::profile::now_ms(),
        speed: status
            .active()
            .then(|| u64::try_from(item.current_speed()).ok())
            .flatten(),
    };
    if let Ok(mut profile) = profile.lock() {
        let fresh = if let Some(previous) = profile
            .data
            .downloads
            .iter_mut()
            .find(|record| record.id == id)
        {
            let changed = previous.status != status;
            *previous = record;
            changed
        } else {
            profile.data.downloads.push(record);
            true
        };
        profile.changed();
        if fresh {
            flush(&mut profile);
        }
    }
}

pub fn action(window: &BrowserWindow, id: u32, action: &str) {
    let profile = window.borrow().profile.clone();
    let (status, path) = {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        let Some(index) = profile
            .data
            .downloads
            .iter()
            .position(|download| download.id == id)
        else {
            return;
        };
        let status = profile.data.downloads[index].status;
        if action == "remove" && !status.active() {
            profile.data.downloads.remove(index);
            profile.changed();
            flush(&mut profile);
            return;
        }
        (status, profile.data.downloads[index].path.clone())
    };
    if action == "folder" && status == DownloadStatus::Complete {
        if let Some(folder) = Path::new(&path)
            .parent()
            .filter(|path| path.is_absolute() && path.is_dir())
        {
            let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
        }
        return;
    }
    let callback = APP.with(|state| {
        state
            .borrow()
            .as_ref()?
            .transfers
            .controls
            .get(&id)
            .cloned()
    });
    let Some(callback) = callback else { return };
    match (action, status) {
        ("pause", DownloadStatus::Running) => callback.pause(),
        ("resume", DownloadStatus::Paused) => callback.resume(),
        ("cancel", status) if status.active() => callback.cancel(),
        _ => {}
    }
}
