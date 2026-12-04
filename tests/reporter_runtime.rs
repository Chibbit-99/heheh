use scterra::{
    profile::Profile,
    reports::{
        diagnostics::{CrashKind, ReportEnvironment},
        runtime::{self, USAGE_CHECK_MS},
    },
};
use serde_json::{Value, json};

fn environment() -> ReportEnvironment {
    ReportEnvironment {
        version: "1".into(),
        electron: "2".into(),
        platform: "linux".into(),
        arch: "x64".into(),
    }
}

#[test]
fn defaults_log_locally_without_sending_and_round_trip_on_disk() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(!profile.data.settings.crash_reports);
    assert!(!profile.data.settings.usage_stats);
    assert!(
        runtime::start(&mut profile, 1, &environment())
            .unwrap()
            .is_empty()
    );
    assert!(
        runtime::record(
            &mut profile,
            2,
            CrashKind::Page,
            "crashed",
            None,
            &environment()
        )
        .unwrap()
        .is_empty()
    );
    runtime::finish(&mut profile).unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.reporter.list().len(), 1);
    assert_eq!(profile.data.reporter.list()[0].reason, "crashed");
}

#[test]
fn crash_payload_contains_only_scrubbed_details_after_explicit_consent() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    profile.data.settings.crash_reports = true;
    let payloads = runtime::record(
        &mut profile,
        2,
        CrashKind::Exception,
        "TypeError",
        Some("TypeError: secret\n    at f (/home/alex/x/a.js:1:1)"),
        &environment(),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(&payloads).unwrap(),
        json!([{
            "type":"crash", "version":"1", "electron":"2", "platform":"linux", "arch":"x64",
            "kind":"exception", "reason":"TypeError", "stack":"at f (a.js:1:1)"
        }])
    );
    // Consent is checked per operation, not cached at startup.
    profile.data.settings.crash_reports = false;
    assert!(
        runtime::record(
            &mut profile,
            3,
            CrashKind::Page,
            "crashed",
            None,
            &environment()
        )
        .unwrap()
        .is_empty()
    );
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.reporter.list().len(), 2);
    assert!(!profile.data.settings.crash_reports);
}

#[test]
fn durable_running_marker_distinguishes_unclean_and_clean_restarts() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    runtime::start(&mut profile, 1, &environment()).unwrap();
    // No finish: reopen the real profile, not a cloned Reporter value.
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    runtime::start(&mut profile, 2, &environment()).unwrap();
    assert_eq!(profile.data.reporter.list()[0].reason, "unclean-exit");
    runtime::finish(&mut profile).unwrap();
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    runtime::start(&mut profile, 3, &environment()).unwrap();
    runtime::finish(&mut profile).unwrap();
    assert_eq!(profile.data.reporter.list().len(), 1);
}

#[test]
fn usage_is_opt_in_and_deduplicated_across_restarts_and_utc_midnight() {
    assert_eq!(USAGE_CHECK_MS, 3_600_000);
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    runtime::start(&mut profile, 1, &environment()).unwrap();
    assert!(
        runtime::usage(&mut profile, 2, &environment())
            .unwrap()
            .is_empty()
    );
    profile.data.settings.usage_stats = true;
    assert_eq!(
        runtime::usage(&mut profile, 3, &environment())
            .unwrap()
            .len(),
        1
    );
    runtime::finish(&mut profile).unwrap();
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(
        runtime::start(&mut profile, 4, &environment())
            .unwrap()
            .is_empty()
    );
    assert!(
        runtime::usage(&mut profile, 86_399_999, &environment())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        runtime::usage(&mut profile, 86_400_000, &environment())
            .unwrap()
            .len(),
        1
    );
    profile.data.settings.usage_stats = false;
    assert!(
        runtime::usage(&mut profile, 172_800_000, &environment())
            .unwrap()
            .is_empty()
    );
    profile.data.settings.usage_stats = true;
    assert_eq!(
        runtime::usage(&mut profile, 172_800_001, &environment())
            .unwrap()
            .len(),
        1
    );
    runtime::finish(&mut profile).unwrap();
}

#[test]
fn bounded_log_and_clear_survive_profile_reloads() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    for i in 0..60 {
        runtime::record(
            &mut profile,
            i,
            CrashKind::Page,
            &i.to_string(),
            None,
            &environment(),
        )
        .unwrap();
    }
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.reporter.list().len(), 50);
    assert_eq!(profile.data.reporter.list()[0].reason, "59");
    assert_eq!(profile.data.reporter.list()[49].reason, "10");
    runtime::clear(&mut profile).unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.reporter.list().is_empty());
}

#[test]
fn private_profiles_neither_inherit_consent_nor_log_or_send() {
    let directory = tempfile::tempdir().unwrap();
    let mut regular = Profile::open(directory.path().into()).unwrap();
    regular.data.settings.crash_reports = true;
    regular.data.settings.usage_stats = true;
    let mut private = Profile::private(&regular.data);
    assert!(!private.data.settings.crash_reports);
    assert!(!private.data.settings.usage_stats);
    // Even explicitly enabling the copied settings cannot bypass private mode.
    private.data.settings.crash_reports = true;
    private.data.settings.usage_stats = true;
    assert!(
        runtime::start(&mut private, 1, &environment())
            .unwrap()
            .is_empty()
    );
    assert!(
        runtime::record(
            &mut private,
            2,
            CrashKind::Page,
            "crashed",
            None,
            &environment()
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        runtime::usage(&mut private, 3, &environment())
            .unwrap()
            .is_empty()
    );
    runtime::finish(&mut private).unwrap();
    assert!(private.data.reporter.list().is_empty());
    assert!(regular.data.reporter.list().is_empty());
}

#[tokio::test]
async fn transport_posts_only_the_protocol_payload_and_does_not_follow_redirects() {
    use axum::{Router, extract::State, http::StatusCode, routing::post};
    use std::sync::{Arc, Mutex};
    let received = Arc::new(Mutex::new(Vec::<Value>::new()));
    async fn accept(
        State(received): State<Arc<Mutex<Vec<Value>>>>,
        axum::Json(body): axum::Json<Value>,
    ) -> StatusCode {
        received.lock().unwrap().push(body);
        StatusCode::NO_CONTENT
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route("/v1/reports", post(accept))
        .route(
            "/redirect/reports",
            post(|| async {
                (
                    StatusCode::TEMPORARY_REDIRECT,
                    [("location", "/v1/reports")],
                )
            }),
        )
        .route(
            "/fail/reports",
            post(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
        )
        .with_state(received.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    profile.data.settings.usage_stats = true;
    let payloads = runtime::start(&mut profile, 1, &environment()).unwrap();
    let endpoint = runtime::endpoint(&format!("{base}/v1/")).unwrap();
    runtime::deliver(&endpoint, &payloads[0]).await.unwrap();
    assert_eq!(
        *received.lock().unwrap(),
        vec![
            json!({"type":"usage", "version":"1", "electron":"2", "platform":"linux", "arch":"x64"})
        ]
    );
    runtime::deliver(&format!("{base}/redirect/reports"), &payloads[0])
        .await
        .unwrap();
    assert_eq!(
        received.lock().unwrap().len(),
        1,
        "never follow a redirect with telemetry"
    );
    assert!(
        runtime::deliver(&format!("{base}/fail/reports"), &payloads[0])
            .await
            .is_err()
    );
    assert!(
        runtime::usage(&mut profile, 2, &environment())
            .unwrap()
            .is_empty(),
        "failed delivery must not retry within the day"
    );
    assert!(runtime::endpoint("off").is_none());
    assert!(runtime::endpoint("file:///tmp/reports").is_none());
    server.abort();
}

#[test]
fn usage_checks_stop_after_finish_and_old_profiles_default_to_no_consent() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("profile.json"), "{}").unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(!profile.data.settings.crash_reports);
    assert!(!profile.data.settings.usage_stats);
    profile.data.settings.usage_stats = true;
    assert!(
        runtime::usage(&mut profile, 1, &environment())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        runtime::start(&mut profile, 1, &environment())
            .unwrap()
            .len(),
        1
    );
    runtime::finish(&mut profile).unwrap();
    assert!(
        runtime::usage(&mut profile, 86_400_000, &environment())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        runtime::start(&mut profile, 86_400_001, &environment())
            .unwrap()
            .len(),
        1
    );
    runtime::finish(&mut profile).unwrap();
}

#[test]
fn sharing_controls_in_native_settings_are_opt_in_and_resettable() {
    use scterra::{internal_pages::settings, profile::Settings};
    let mut preferences = Settings::default();
    for key in ["crash-reports", "usage-stats"] {
        assert_eq!(settings::setting(key).unwrap().group, "privacy");
        assert_eq!(settings::value(&preferences, key).as_deref(), Some("0"));
        assert!(!settings::set(&mut preferences, key, "invalid"));
        assert!(settings::set(&mut preferences, key, "1"));
        assert!(settings::is_changed(&preferences, key));
    }
    assert_eq!(settings::reset_group(&mut preferences, "privacy"), 2);
    assert!(!preferences.crash_reports);
    assert!(!preferences.usage_stats);
}
