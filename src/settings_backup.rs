//! Portable settings-file validation, with no profile, file, or browser I/O.

use serde_json::{Map, Value};

const KIND: &str = "scterra-settings";
const VERSION: u64 = 1;

#[derive(Clone, Copy)]
enum Rule {
    Bool {
        default: bool,
    },
    Choice {
        allowed: &'static [&'static str],
        default: &'static str,
    },
}

impl Rule {
    fn changed(self, value: &Value) -> Option<bool> {
        match self {
            Self::Bool { default } => value.as_bool().map(|value| value != default),
            Self::Choice { allowed, default } => value
                .as_str()
                .filter(|value| allowed.contains(value))
                .map(|value| value != default),
        }
    }
}

// An allowlist rather than a blocklist: unknown fields, personal addresses and
// device-local preferences must not leak as capabilities are added elsewhere.
const PORTABLE: &[(&str, Rule)] = &[
    ("addressAutofill", Rule::Bool { default: true }),
    ("globalPrivacyControl", Rule::Bool { default: true }),
    ("httpsOnly", Rule::Bool { default: true }),
    ("cleanLinks", Rule::Bool { default: true }),
    ("rejectCookieBanners", Rule::Bool { default: true }),
    (
        "theme",
        Rule::Choice {
            allowed: &["system", "light", "dark"],
            default: "system",
        },
    ),
    (
        "tabLayout",
        Rule::Choice {
            allowed: &["horizontal", "vertical"],
            default: "vertical",
        },
    ),
    (
        "bookmarksBar",
        Rule::Choice {
            allowed: &["always", "new-tab", "bookmarks-page"],
            default: "always",
        },
    ),
    (
        "trackingProtection",
        Rule::Choice {
            allowed: &["off", "standard", "strict"],
            default: "standard",
        },
    ),
    (
        "searchEngine",
        Rule::Choice {
            allowed: &[
                "google",
                "duckduckgo",
                "bing",
                "brave",
                "startpage",
                "ecosia",
            ],
            default: "google",
        },
    ),
    // A custom pages startup mode cannot be applied without its private URLs.
    (
        "startup",
        Rule::Choice {
            allowed: &["restore", "new-tab"],
            default: "restore",
        },
    ),
];

/// None means a field is not safely portable or is invalid, rather than unchanged.
pub fn is_changed_setting(name: &str, value: &Value) -> Option<bool> {
    PORTABLE
        .iter()
        .find(|(key, _)| name == *key)
        .and_then(|(_, rule)| rule.changed(value))
}

fn portable(settings: &Map<String, Value>) -> Map<String, Value> {
    PORTABLE
        .iter()
        .filter_map(|(key, rule)| {
            let value = settings.get(*key)?;
            rule.changed(value).map(|_| ((*key).into(), value.clone()))
        })
        .collect()
}

/// Inspect an export envelope and validate each supported preference separately.
/// Older kind-only envelopes are accepted; an explicit unknown version is not.
/// Missing preferences do not overwrite existing values at the caller.
pub fn settings_from_file(file: &Value) -> Option<Map<String, Value>> {
    let file = file.as_object()?;
    if file.get("kind")?.as_str()? != KIND
        || file
            .get("version")
            .is_some_and(|version| version.as_u64() != Some(VERSION))
    {
        return None;
    }
    Some(portable(file.get("settings")?.as_object()?))
}

#[cfg(feature = "desktop")]
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsBackup {
    kind: &'static str,
    version: u64,
    exported_at: String,
    settings: Map<String, Value>,
}

/// Create an export with an explicitly supplied UTC Unix timestamp in milliseconds.
#[cfg(feature = "desktop")]
pub fn settings_file(settings: &Value, exported_at_ms: i64) -> Option<SettingsBackup> {
    let time = jiff::Timestamp::from_millisecond(exported_at_ms).ok()?;
    Some(SettingsBackup {
        kind: KIND,
        version: VERSION,
        exported_at: time.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        settings: portable(settings.as_object()?),
    })
}
