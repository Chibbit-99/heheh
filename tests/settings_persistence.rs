//! Settings changes are recorded through the actual native profile mutation path.
use scterra::{native_theme::Theme, profile::Profile};

#[test]
fn timestamps_track_actual_changes_not_unrelated_writes_and_survive_restart() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.settings_changed_at().is_empty());
    profile.data.settings.theme = Theme::Dark;
    profile.data.settings.home_page = "https://home.test/".into();
    profile.record_settings_changes_at(100);
    assert_eq!(profile.settings_changed_at().get("theme"), Some(&100.0));
    assert_eq!(profile.settings_changed_at().get("homePage"), Some(&100.0));
    assert_eq!(profile.settings_changed_at().len(), 2);
    profile.record_visit("https://visited.test/", "An unrelated history change");
    profile.record_settings_changes_at(200);
    assert_eq!(profile.settings_changed_at().get("theme"), Some(&100.0));
    profile.data.settings.theme = Theme::System;
    profile.record_settings_changes_at(300);
    profile.flush().unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.settings_changed_at().get("theme"), Some(&300.0));
    assert_eq!(profile.settings_changed_at().get("homePage"), Some(&100.0));
}

#[test]
fn normal_profile_changed_captures_settings_and_filters_malformed_legacy_timestamps() {
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    profile.data.library.values.set(
        "settings:changed-at",
        serde_json::json!({
            "theme": 12, "oldPreference": -5, "bad": "12", "nested": {}, "null": null
        }),
    );
    profile.data.settings.crash_reports = true;
    profile.changed();
    let changes = profile.settings_changed_at();
    assert_eq!(changes.len(), 3);
    assert_eq!(changes.get("theme"), Some(&12.0));
    assert_eq!(changes.get("oldPreference"), Some(&-5.0));
    assert!(changes["crashReports"] > 0.0);
    let mut private = Profile::private(&profile.data);
    assert!(private.settings_changed_at().is_empty());
    private.data.settings.home_page = "https://private.test/".into();
    private.record_settings_changes_at(900);
    private.flush().unwrap();
    assert!(!profile.settings_changed_at().contains_key("homePage"));
}

#[test]
fn malformed_preferences_do_not_hide_valid_neighbors_or_break_profile_startup() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("profile.json"),
        serde_json::json!({
            "settings": {
                "theme": "dark", "address_autofill": "false", "restore_session": null,
                "home_page": "https://home.test/", "shortcut_overrides": "broken",
                "global_privacy_control": {}, "usage_stats": true,
                "startup_pages": [42], "bookmarks_bar": false
            },
            "bookmarks": [{"url":"https://saved.test/", "title":"Keep me"}]
        })
        .to_string(),
    )
    .unwrap();
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.settings.theme, Theme::Dark);
    assert!(
        profile.data.settings.address_autofill,
        "invalid value uses the true browser default"
    );
    assert!(profile.data.settings.restore_session);
    assert!(profile.data.settings.global_privacy_control);
    assert!(profile.data.settings.usage_stats);
    assert!(!profile.data.settings.bookmarks_bar);
    assert_eq!(profile.data.settings.home_page, "https://home.test/");
    assert!(profile.data.settings.shortcut_overrides.is_empty());
    assert!(profile.data.settings.startup_pages.is_empty());
    assert!(
        profile.settings_changed_at().is_empty(),
        "loading/sanitization is not a user change"
    );
    assert_eq!(profile.data.bookmarks[0].title, "Keep me");
}

#[test]
fn non_object_preferences_use_defaults_and_invalid_shortcut_definitions_are_ignored() {
    for raw in [
        serde_json::json!(null),
        serde_json::json!([]),
        serde_json::json!("bad"),
    ] {
        let settings: scterra::profile::Settings = serde_json::from_value(raw).unwrap();
        assert_eq!(settings, scterra::profile::Settings::default());
    }
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("profile.json"),
        serde_json::json!({
            "settings": {"shortcut_overrides": {"unknown-action":["Ctrl+Q"]}, "theme":"light"}
        })
        .to_string(),
    )
    .unwrap();
    let profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.settings.shortcut_overrides.is_empty());
    assert_eq!(profile.data.settings.theme, Theme::Light);
}

#[test]
fn partial_nested_preferences_keep_browser_defaults_and_valid_siblings() {
    use scterra::privacy::{blocker::CategoryMode, service::Protection};
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("profile.json"), serde_json::json!({
        "settings": {
            "privacy": {
                "tracking_protection": "strict", "off_hosts": 42,
                "blocker": {"enabled": "bad", "categoryMode": "focus", "messages": ["A reminder"]}
            },
            "startup_pages": [42, "https://valid.test/", null, "javascript:alert(1)"],
            "sidebar_sites": [{"url":"https://panel.test/", "title":"Kept panel"}, {"url":null, "title":42}]
        }
    }).to_string()).unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(
        profile.data.settings.privacy.https_only,
        "missing nested fields retain the browser default, not the DTO default"
    );
    assert_eq!(
        profile.data.settings.privacy.tracking_protection,
        Protection::Strict
    );
    assert!(profile.data.settings.privacy.off_hosts.is_empty());
    assert!(profile.data.settings.privacy.blocker.enabled);
    assert_eq!(
        profile.data.settings.privacy.blocker.category_mode,
        CategoryMode::Focus
    );
    assert_eq!(
        profile.data.settings.privacy.blocker.messages,
        ["A reminder"]
    );
    assert_eq!(profile.data.settings.startup_pages, ["https://valid.test/"]);
    assert_eq!(profile.data.settings.sidebar_sites[0].title, "Kept panel");
    let expected = profile.data.settings.clone();
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    assert_eq!(
        Profile::open(directory.path().into())
            .unwrap()
            .data
            .settings,
        expected
    );
}

#[test]
fn do_not_disturb_control_persists_and_tracks_the_original_changed_key() {
    use scterra::internal_pages::settings;
    let directory = tempfile::tempdir().unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(!profile.data.settings.hold_notifications);
    assert!(settings::set(
        &mut profile.data.settings,
        "hold-notifications",
        "1"
    ));
    profile.record_settings_changes_at(42);
    assert_eq!(
        profile.settings_changed_at().get("notificationQuiet"),
        Some(&42.0)
    );
    profile.changed();
    profile.flush().unwrap();
    drop(profile);
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert!(profile.data.settings.hold_notifications);
    assert_eq!(
        settings::value(&profile.data.settings, "hold-notifications").as_deref(),
        Some("1")
    );
    assert!(!settings::set(
        &mut profile.data.settings,
        "hold-notifications",
        "invalid"
    ));
    assert!(profile.data.settings.hold_notifications);
}

#[test]
fn merged_native_sidebar_widths_keep_tolerant_settings_decoding_tracking_and_restart() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("profile.json"), serde_json::json!({"settings": {
        "sidebar_width": 360, "sidebar_site_width": 640, "theme": "dark", "shortcut_overrides": null
    }}).to_string()).unwrap();
    let mut profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.settings.sidebar_width, 360);
    assert_eq!(profile.data.settings.sidebar_site_width, 640);
    assert_eq!(profile.data.settings.theme, Theme::Dark);
    assert!(profile.data.settings.shortcut_overrides.is_empty());
    profile.data.settings.sidebar_width = 400;
    profile.data.settings.sidebar_site_width = 500;
    profile.record_settings_changes_at(77);
    assert_eq!(
        profile.settings_changed_at().get("sidebarWidth"),
        Some(&77.0)
    );
    assert_eq!(
        profile.settings_changed_at().get("sidebarSiteWidth"),
        Some(&77.0)
    );
    profile.flush().unwrap();
    drop(profile);
    let profile = Profile::open(directory.path().into()).unwrap();
    assert_eq!(profile.data.settings.sidebar_width, 400);
    assert_eq!(profile.data.settings.sidebar_site_width, 500);
}

#[test]
fn invalid_sidebar_widths_are_independent_of_other_persisted_preferences() {
    for (tab_width, site_width, expected) in [
        (
            serde_json::json!("wide"),
            serde_json::json!(null),
            (240, 400),
        ),
        (
            serde_json::json!(-100),
            serde_json::json!(99999),
            (180, 720),
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join("profile.json"),
            serde_json::json!({"settings": {
                "sidebar_width": tab_width, "sidebar_site_width": site_width, "usage_stats": true
            }})
            .to_string(),
        )
        .unwrap();
        let profile = Profile::open(directory.path().into()).unwrap();
        assert_eq!(
            (
                profile.data.settings.sidebar_width,
                profile.data.settings.sidebar_site_width
            ),
            expected
        );
        assert!(profile.data.settings.usage_stats);
    }
}
