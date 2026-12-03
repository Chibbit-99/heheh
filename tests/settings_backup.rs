use scterra::settings_backup::{is_changed_setting, settings_from_file};
use serde_json::{Value, json};

fn envelope(settings: Value) -> Value {
    json!({"kind":"scterra-settings","version":1,"settings":settings})
}

#[test]
fn rejects_wrong_kind_or_version_and_nonobject_settings() {
    for invalid in [
        Value::Null,
        json!([]),
        json!({"kind":"other","settings":{}}),
        json!({"kind":"scterra-settings","version":2,"settings":{}}),
        json!({"kind":"scterra-settings","version":"1","settings":{}}),
        json!({"kind":"scterra-settings","version":null,"settings":{}}),
        json!({"kind":"scterra-settings"}),
        envelope(json!([])),
    ] {
        assert!(settings_from_file(&invalid).is_none());
    }
    let legacy = json!({"kind":"scterra-settings","settings":{}});
    assert!(settings_from_file(&legacy).unwrap().is_empty());
}

#[test]
fn checks_each_preference_without_replacing_values_missing_from_a_backup() {
    let backup = envelope(json!({
        "addressAutofill":false,
        "theme":"dark",
        "trackingProtection":"strict",
        "cleanLinks":"true",
        "tabLayout":"left",
        "httpsOnly":true,
        "globalPrivacyControl":0,
        "bookmarksBar":"new-tab",
        "searchEngine":"duckduckgo",
        "startup":"new-tab",
        "rejectCookieBanners":null
    }));
    let imported = Value::Object(settings_from_file(&backup).unwrap());
    assert_eq!(
        imported,
        json!({
            "addressAutofill":false,
            "theme":"dark",
            "trackingProtection":"strict",
            "httpsOnly":true,
            "bookmarksBar":"new-tab",
            "searchEngine":"duckduckgo",
            "startup":"new-tab"
        })
    );
}

#[test]
fn excludes_device_specific_and_unknown_fields_by_allowlist() {
    let backup = envelope(json!({
        "theme":"light",
        "downloadDir":"/synthetic/path",
        "sidebarWidth":240,
        "startup":"pages",
        "startupPages":["https://private.example.test/"],
        "searchEngine":{"id":"google","url":"https://example.test/"},
        "password":"synthetic",
        "apiKey":"synthetic",
        "credentials":{"label":"synthetic"},
        "unknownNextReleaseField":true,
        "__proto__":{"theme":"dark"}
    }));
    assert_eq!(
        Value::Object(settings_from_file(&backup).unwrap()),
        json!({"theme":"light"})
    );
}

#[test]
fn recognizes_defaults_only_for_known_valid_portable_values() {
    assert_eq!(is_changed_setting("theme", &json!("system")), Some(false));
    assert_eq!(is_changed_setting("theme", &json!("dark")), Some(true));
    assert_eq!(is_changed_setting("cleanLinks", &json!(true)), Some(false));
    assert_eq!(is_changed_setting("cleanLinks", &json!(false)), Some(true));
    assert_eq!(is_changed_setting("cleanLinks", &json!("false")), None);
    assert_eq!(is_changed_setting("startup", &json!("pages")), None);
    assert_eq!(is_changed_setting("downloadDir", &json!("")), None);
}

#[cfg(feature = "desktop")]
#[test]
fn export_emits_utc_with_milliseconds_and_the_same_allowlisted_payload() {
    use scterra::settings_backup::settings_file;

    let settings = json!({"theme":"light","httpsOnly":false,"downloadDir":"/synthetic/path"});
    let file = serde_json::to_value(settings_file(&settings, -1).unwrap()).unwrap();
    assert_eq!(
        file,
        json!({
            "kind":"scterra-settings",
            "version":1,
            "exportedAt":"1969-12-31T23:59:59.999Z",
            "settings":{"theme":"light","httpsOnly":false}
        })
    );
    assert_eq!(
        Value::Object(settings_from_file(&file).unwrap()),
        file["settings"]
    );
    assert!(
        serde_json::to_value(settings_file(&json!({}), 0).unwrap()).unwrap()["exportedAt"]
            == "1970-01-01T00:00:00.000Z"
    );
    assert!(settings_file(&json!([]), 0).is_none());
    assert!(settings_file(&settings, i64::MAX).is_none());
}
