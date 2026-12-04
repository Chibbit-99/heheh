use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CrashKind {
    Browser,
    Page,
    Gpu,
    Utility,
    Exception,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashEntry {
    pub at: i64,
    pub kind: CrashKind,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportEnvironment {
    pub version: String,
    // This field retains the telemetry protocol name.
    pub electron: String,
    pub platform: String,
    pub arch: String,
}

pub fn scrub_stack(stack: Option<&str>) -> Option<String> {
    static DIRECTORIES: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:file://)?(?:[A-Za-z]:)?[\\/][^\s()]*[\\/]").unwrap());
    let frames = stack?
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("at "))
        .take(8)
        .map(|line| DIRECTORIES.replace_all(line, "").into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    (!frames.is_empty()).then_some(frames)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reporter {
    crashes: Vec<CrashEntry>,
    running: bool,
    usage_day: Option<i64>,
}

impl Reporter {
    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn list(&self) -> &[CrashEntry] {
        &self.crashes
    }

    pub fn clear(&mut self) {
        self.crashes.clear();
    }

    pub fn start(&mut self, now_ms: i64) -> Option<CrashEntry> {
        let entry = if self.running {
            Some(self.record(now_ms, CrashKind::Browser, "unclean-exit", None))
        } else {
            None
        };
        self.running = true;
        entry
    }

    pub fn finish(&mut self) {
        self.running = false;
    }

    pub fn record(
        &mut self,
        now_ms: i64,
        kind: CrashKind,
        reason: &str,
        stack: Option<&str>,
    ) -> CrashEntry {
        let entry = CrashEntry {
            at: now_ms,
            kind,
            reason: reason.into(),
            stack: scrub_stack(stack),
        };
        self.crashes.insert(0, entry.clone());
        self.crashes.truncate(50);
        entry
    }

    // The caller persists state and transmits this payload only after recording explicit consent.
    pub fn usage_payload(
        &mut self,
        now_ms: i64,
        opted_in: bool,
        environment: &ReportEnvironment,
    ) -> Option<ReportPayload> {
        let today = now_ms.div_euclid(86_400_000);
        if !opted_in || self.usage_day == Some(today) {
            return None;
        }
        self.usage_day = Some(today);
        Some(ReportPayload::Usage {
            environment: environment.clone(),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ReportPayload {
    Crash {
        #[serde(flatten)]
        environment: ReportEnvironment,
        kind: CrashKind,
        reason: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        stack: Option<String>,
    },
    Usage {
        #[serde(flatten)]
        environment: ReportEnvironment,
    },
}

impl ReportPayload {
    pub fn crash(
        entry: &CrashEntry,
        opted_in: bool,
        environment: &ReportEnvironment,
    ) -> Option<Self> {
        opted_in.then(|| Self::Crash {
            environment: environment.clone(),
            kind: entry.kind,
            reason: entry.reason.clone(),
            stack: entry.stack.clone(),
        })
    }
}
