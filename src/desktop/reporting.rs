//! Native lifecycle adapter. The UI thread owns reporter state; a bounded worker
//! handles optional HTTP delivery without blocking Chromium or spawning per-crash threads.
use std::sync::mpsc::{SyncSender, sync_channel};

use cef::*;
use scterra::{
    assistant::shared::HOSTED_AI_URL,
    profile::now_ms,
    reports::{
        diagnostics::{CrashKind, ReportEnvironment, ReportPayload},
        runtime,
    },
};

use super::{APP, SharedProfile};

pub(super) struct Reporting {
    profile: SharedProfile,
    environment: ReportEnvironment,
    sender: Option<SyncSender<ReportPayload>>,
}

impl Reporting {
    pub(super) fn start(profile: SharedProfile) -> Self {
        let base = std::env::var("SCTERRA_AI_URL").unwrap_or_else(|_| HOSTED_AI_URL.into());
        let sender = runtime::endpoint(&base).and_then(|endpoint| {
            let (sender, receiver) = sync_channel::<ReportPayload>(64);
            std::thread::Builder::new()
                .name("report-delivery".into())
                .spawn(move || {
                    let Ok(executor) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    else {
                        return;
                    };
                    for payload in receiver {
                        let _ = executor.block_on(runtime::deliver(&endpoint, &payload));
                    }
                })
                .ok()
                .map(|_| sender)
        });
        let reporting = Self {
            profile,
            environment: ReportEnvironment {
                version: env!("CARGO_PKG_VERSION").into(),
                // Retain the original wire field, without claiming to run Electron.
                electron: String::new(),
                platform: std::env::consts::OS.into(),
                arch: match std::env::consts::ARCH {
                    "x86_64" => "x64",
                    "aarch64" => "arm64",
                    other => other,
                }
                .into(),
            },
            sender,
        };
        if let Ok(mut profile) = reporting.profile.lock() {
            if let Some(directory) = profile.directory() {
                let journal = directory.join(scterra::reports::panic_log::FILE_NAME);
                reporting.dispatch(scterra::reports::panic_log::recover(
                    &mut profile,
                    &journal,
                    &reporting.environment,
                ));
            }
            reporting.dispatch(runtime::start(
                &mut profile,
                now_ms() as i64,
                &reporting.environment,
            ));
        }
        post_delayed_task(
            ThreadId::UI,
            Some(&mut CheckUsage::new()),
            runtime::USAGE_CHECK_MS as i64,
        );
        reporting
    }

    fn dispatch(&self, result: std::io::Result<Vec<ReportPayload>>) {
        match result {
            Ok(payloads) => {
                if let Some(sender) = &self.sender {
                    for payload in payloads {
                        // Telemetry is best-effort. Never block the browser on a full queue.
                        let _ = sender.try_send(payload);
                    }
                }
            }
            Err(error) => eprintln!("Could not persist diagnostic state: {error}"),
        }
    }

    fn usage(&self) {
        if let Ok(mut profile) = self.profile.lock() {
            self.dispatch(runtime::usage(
                &mut profile,
                now_ms() as i64,
                &self.environment,
            ));
        }
    }

    pub(super) fn finish(&self) {
        if let Ok(mut profile) = self.profile.lock()
            && let Err(error) = runtime::finish(&mut profile)
        {
            eprintln!("Could not persist clean shutdown: {error}");
        }
    }

    fn record(&self, kind: CrashKind, reason: &str) {
        if let Ok(mut profile) = self.profile.lock() {
            self.dispatch(runtime::record(
                &mut profile,
                now_ms() as i64,
                kind,
                reason,
                None,
                &self.environment,
            ));
        }
    }
}

pub(super) fn page_stopped(profile: &SharedProfile, status: TerminationStatus) {
    // Private browsing must not leave a diagnostic trail in the regular profile.
    if profile.lock().map_or(true, |profile| profile.is_private()) {
        return;
    }
    let reason = if status == TerminationStatus::PROCESS_CRASHED {
        "crashed"
    } else if status == TerminationStatus::PROCESS_OOM {
        "oom"
    } else if status == TerminationStatus::ABNORMAL_TERMINATION {
        "abnormal-exit"
    } else if status == TerminationStatus::LAUNCH_FAILED {
        "launch-failed"
    } else if status == TerminationStatus::INTEGRITY_FAILURE {
        "integrity-failure"
    } else {
        // Explicit kills and Chromium's normal memory eviction are not crashes.
        return;
    };
    APP.with(|app| {
        if let Some(reporting) = app.borrow().as_ref().and_then(|app| app.reporting.as_ref()) {
            reporting.record(CrashKind::Page, reason);
        }
    });
}

wrap_task! {
    struct CheckUsage;

    impl Task {
        fn execute(&self) {
            let running = APP.with(|app| {
                let app = app.borrow();
                let Some(app) = app.as_ref().filter(|app| !app.quitting) else { return false };
                let Some(reporting) = app.reporting.as_ref() else { return false };
                reporting.usage();
                true
            });
            if running {
                post_delayed_task(ThreadId::UI, Some(&mut CheckUsage::new()), runtime::USAGE_CHECK_MS as i64);
            }
        }
    }
}
