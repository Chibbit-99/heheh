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
    let mut record = Download {
        id,
        url: CefString::from(&item.url()).to_string(),
        name,
        path: path.clone(),
        received: u64::try_from(item.received_bytes()).unwrap_or_default(),
        total: u64::try_from(item.total_bytes()).ok(),
        status,
        changed_ms: scterra::profile::now_ms(),
        speed: status
            .active()
            .then(|| u64::try_from(item.current_speed()).ok())
            .flatten(),
        open_when_done: false,
    };
    let mut open_now = false;
    if let Ok(mut profile) = profile.lock() {
        let fresh = if let Some(previous) = profile
            .data
            .downloads
            .iter_mut()
            .find(|record| record.id == id)
        {
            let changed = previous.status != status;
            record.open_when_done = previous.open_when_done && status.active();
            open_now = changed && previous.open_when_done && status == DownloadStatus::Complete;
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
    if open_now {
        open_path(Path::new(&path));
    }
}

fn open_path(path: &Path) {
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

/// What sc://downloads asks of one download: `pause`, `resume`, `cancel`, `open`, `show` (its
/// folder), `open-when-done` (flips it) or `remove` (from the list, once it has stopped).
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
        if action == "open-when-done" && status.active() {
            let download = &mut profile.data.downloads[index];
            download.open_when_done = !download.open_when_done;
            profile.changed();
            flush(&mut profile);
            return;
        }
        (status, profile.data.downloads[index].path.clone())
    };
    if status == DownloadStatus::Complete {
        let file = Path::new(&path);
        match action {
            "show" => {
                if let Some(folder) = file
                    .parent()
                    .filter(|path| path.is_absolute() && path.is_dir())
                {
                    open_path(folder);
                }
            }
            "open" if file.is_absolute() && file.is_file() => open_path(file),
            _ => {}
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

/// Clears every download that has stopped from the list, as "Clear finished" did.
pub fn clear_finished(window: &BrowserWindow) {
    let profile = window.borrow().profile.clone();
    if let Ok(mut profile) = profile.lock() {
        let before = profile.data.downloads.len();
        profile
            .data
            .downloads
            .retain(|download| download.status.active());
        if profile.data.downloads.len() != before {
            profile.changed();
            flush(&mut profile);
        }
    }
}

/// Renames a finished file in its folder, keeping its extension. The error is shown under the name.
pub fn rename(window: &BrowserWindow, id: u32, typed: &str) -> Result<(), String> {
    let profile = window.borrow().profile.clone();
    let Ok(mut profile) = profile.lock() else {
        return Err("Couldn’t rename the file.".into());
    };
    let Some(download) = profile
        .data
        .downloads
        .iter_mut()
        .find(|download| download.id == id && download.status == DownloadStatus::Complete)
    else {
        return Err("That download has gone.".into());
    };
    let Some(name) = scterra::internal_pages::downloads::renamed(&download.name, typed) else {
        return Err("Enter a name for the file.".into());
    };
    if name == download.name {
        return Ok(());
    }
    let current = Path::new(&download.path).to_path_buf();
    let Some(folder) = current.parent().filter(|folder| folder.is_absolute()) else {
        return Err("The file isn’t where it was saved.".into());
    };
    let target = folder.join(&name);
    if target.exists() {
        return Err(format!("There’s already a file called {name}."));
    }
    std::fs::rename(&current, &target).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => "The file isn’t where it was saved.".to_owned(),
        _ => format!("Couldn’t rename the file: {error}."),
    })?;
    download.name = name;
    download.path = target.to_string_lossy().into_owned();
    profile.changed();
    flush(&mut profile);
    Ok(())
}
