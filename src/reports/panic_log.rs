//! A panic can occur while the profile mutex or the UI RefCell is borrowed.
//! Never enter either from a panic hook: leave a small durable journal instead,
//! then import it through the ordinary consent-gated reporter on next startup.
use super::{
    diagnostics::{CrashKind, ReportEnvironment, ReportPayload},
    runtime,
};
use crate::profile::{Profile, now_ms};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub const FILE_NAME: &str = "panic.json";
const MAX_JOURNAL: u64 = 16 * 1024;

#[derive(Serialize, Deserialize)]
struct PanicEvent {
    at: i64,
    stack: Option<String>,
}

/// Install only in the browser process, after acquiring its profile lease.
/// A second panic while unwinding must not overwrite the original failure.
pub fn install(path: PathBuf) {
    let previous = std::panic::take_hook();
    let written = AtomicBool::new(false);
    std::panic::set_hook(Box::new(move |info| {
        if !written.swap(true, Ordering::SeqCst) {
            let stack = info.location().and_then(|location| {
                let file = Path::new(location.file()).file_name()?.to_str()?;
                Some(format!(
                    "at {file}:{}:{}",
                    location.line(),
                    location.column()
                ))
            });
            // No panic payload, URL, thread name or absolute filesystem path:
            // these can contain page text, sign-in state or other private data.
            let event = PanicEvent {
                at: now_ms().min(i64::MAX as u64) as i64,
                stack,
            };
            if let Ok(bytes) = serde_json::to_vec(&event)
                && let Ok(mut file) = OpenOptions::new().create_new(true).write(true).open(&path)
            {
                let _ = file.write_all(&bytes).and_then(|_| file.sync_all());
            }
        }
        previous(info);
    }));
}

/// Retain an unreadable/incomplete journal for diagnosis rather than losing it.
/// If profile persistence succeeded but journal removal did not, retrying does
/// not duplicate the crash entry or send its payload a second time.
pub fn recover(
    profile: &mut Profile,
    path: &Path,
    environment: &ReportEnvironment,
) -> io::Result<Vec<ReportPayload>> {
    if profile.is_private() {
        return Ok(Vec::new());
    }
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    if file.metadata()?.len() > MAX_JOURNAL {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "panic journal exceeds limit",
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_JOURNAL + 1).read_to_end(&mut bytes)?;
    let event: PanicEvent = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let duplicate = profile.data.reporter.list().iter().any(|entry| {
        entry.at == event.at && entry.kind == CrashKind::Exception && entry.reason == "rust-panic"
    });
    let payloads = if duplicate {
        Vec::new()
    } else {
        runtime::record(
            profile,
            event.at,
            CrashKind::Exception,
            "rust-panic",
            event.stack.as_deref(),
            environment,
        )?
    };
    std::fs::remove_file(path)?;
    Ok(payloads)
}
