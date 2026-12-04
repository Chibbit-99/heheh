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
