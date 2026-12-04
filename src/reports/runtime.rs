//! Durable reporter operations shared by the desktop and integration tests.
//! State is flushed before a payload is handed to the transport. Consent is read
//! on every operation, not cached when the browser starts.
use std::{io, time::Duration};

use crate::profile::Profile;

use super::diagnostics::{CrashKind, ReportEnvironment, ReportPayload};

pub const USAGE_CHECK_MS: u64 = 60 * 60_000;

pub fn start(
    profile: &mut Profile,
    now_ms: i64,
    environment: &ReportEnvironment,
) -> io::Result<Vec<ReportPayload>> {
    if profile.is_private() {
        return Ok(Vec::new());
    }
    let mut payloads = Vec::new();
    if let Some(entry) = profile.data.reporter.start(now_ms)
        && let Some(payload) =
            ReportPayload::crash(&entry, profile.data.settings.crash_reports, environment)
    {
        payloads.push(payload);
    }
    if let Some(payload) =
        profile
            .data
            .reporter
            .usage_payload(now_ms, profile.data.settings.usage_stats, environment)
    {
        payloads.push(payload);
    }
    profile.changed();
    profile.flush()?;
    Ok(payloads)
}

pub fn usage(
    profile: &mut Profile,
    now_ms: i64,
    environment: &ReportEnvironment,
) -> io::Result<Vec<ReportPayload>> {
    if profile.is_private() || !profile.data.reporter.is_running() {
        return Ok(Vec::new());
    }
    let payload =
        profile
            .data
            .reporter
            .usage_payload(now_ms, profile.data.settings.usage_stats, environment);
    if payload.is_some() {
        profile.changed();
        profile.flush()?;
    }
    Ok(payload.into_iter().collect())
}

pub fn record(
    profile: &mut Profile,
    now_ms: i64,
    kind: CrashKind,
    reason: &str,
    stack: Option<&str>,
    environment: &ReportEnvironment,
) -> io::Result<Vec<ReportPayload>> {
    if profile.is_private() {
        return Ok(Vec::new());
    }
    let entry = profile.data.reporter.record(now_ms, kind, reason, stack);
    let payload = ReportPayload::crash(&entry, profile.data.settings.crash_reports, environment);
    profile.changed();
    profile.flush()?;
    Ok(payload.into_iter().collect())
}

pub fn finish(profile: &mut Profile) -> io::Result<()> {
    if !profile.is_private() {
        profile.data.reporter.finish();
        profile.changed();
        profile.flush()?;
    }
    Ok(())
}

pub fn clear(profile: &mut Profile) -> io::Result<()> {
    if !profile.is_private() {
        profile.data.reporter.clear();
        profile.changed();
        profile.flush()?;
    }
    Ok(())
}

/// `off` disables delivery, independently of local logging and consent.
pub fn endpoint(base: &str) -> Option<String> {
    let url = url::Url::parse(base).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
        .then(|| format!("{}/reports", base.trim_end_matches('/')))
}

/// No credentials, cookies or redirects: only the scrubbed protocol payload.
/// Callers deliberately ignore delivery errors, like the original reporter.
pub async fn deliver(endpoint: &str, payload: &ReportPayload) -> Result<(), reqwest::Error> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()?
        .post(endpoint)
        .json(payload)
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}
