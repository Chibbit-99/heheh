use std::cmp::Ordering::{Equal, Greater, Less};

use scterra::release_selection::{UpdatePhase, UpdateState, compare_versions, previous_release};
use serde_json::{Value, json};

#[test]
fn compares_numeric_components_and_missing_or_nonnumeric_parts() {
    assert_eq!(compare_versions("1.10.0", "1.9.25"), Greater);
    assert_eq!(compare_versions("2.0.0", "2"), Equal);
    assert_eq!(compare_versions("2.invalid.1", "2.0"), Greater);
    assert_eq!(compare_versions("1.2.3-beta", "1.2.3"), Equal);
    assert_eq!(compare_versions("1.02.+3", "1.2.3"), Equal);
    assert_eq!(compare_versions("1.-3.4", "1.-2.4"), Less);
    assert_eq!(compare_versions("1.-0.0", "1"), Equal);
}

#[test]
fn version_components_cannot_overflow_or_tie_when_their_values_differ() {
    assert_eq!(
        compare_versions("1.9007199254740993.0", "1.9007199254740992.0"),
        Greater
    );
    let enormous = format!("1.{}.0", "9".repeat(512));
    assert_eq!(compare_versions(&enormous, "2"), Less);
    assert_eq!(compare_versions(&enormous, "1.99"), Greater);
}

#[test]
fn selects_the_newest_older_stable_published_version_independent_of_feed_order() {
    let mut releases = json!([
        {"tag_name":"v1.8.0"},
        {"tag_name":"v1.11.0"},
        {"tag_name":"v1.10.1","draft":true},
        {"tag_name":"v1.10.1","prerelease":true},
        {"tag_name":"v1.10.1-beta"},
        {"tag_name":"v1.10.1","draft":false,"prerelease":false},
        {"tag_name":"v1.10.0"}
    ]);
    assert_eq!(previous_release(&releases, "1.11.0"), Some("1.10.1"));
    releases.as_array_mut().unwrap().remove(5);
    releases.as_array_mut().unwrap().reverse();
    assert_eq!(previous_release(&releases, "1.11.0"), Some("1.10.0"));
    assert_eq!(previous_release(&releases, "1.10.0"), Some("1.8.0"));
}

#[test]
fn ignores_malformed_entries_and_requires_three_ascii_numeric_tag_components() {
    let invalid = json!([
        null,
        "v1.2.3",
        {"tag_name":7},
        {"tag_name":"V1.2.3"},
        {"tag_name":"1.2.3"},
        {"tag_name":"v1.2"},
        {"tag_name":"v1..3"},
        {"tag_name":"v1.2.3.4"},
        {"tag_name":"v1.2.٣"},
        {"tag_name":"v1.2.3 "},
        {"tag_name":"v1.2.3\n"}
    ]);
    assert_eq!(previous_release(&invalid, "2.0.0"), None);
    assert_eq!(previous_release(&json!({}), "2.0.0"), None);
    assert_eq!(previous_release(&Value::Null, "2.0.0"), None);
    assert_eq!(previous_release(&json!([]), "2.0.0"), None);
}

#[test]
fn idle_update_state_and_wire_names_match_the_shared_contract() {
    let idle = UpdateState::default();
    assert_eq!(
        serde_json::to_value(idle).unwrap(),
        json!({
            "phase": "idle",
            "version": null,
            "percent": null,
            "error": null,
            "supported": false,
            "installsOnQuit": false,
            "whatsNew": null
        })
    );
    for (phase, wire) in [
        (UpdatePhase::Idle, "idle"),
        (UpdatePhase::Checking, "checking"),
        (UpdatePhase::Current, "current"),
        (UpdatePhase::Available, "available"),
        (UpdatePhase::Downloading, "downloading"),
        (UpdatePhase::Ready, "ready"),
        (UpdatePhase::Installing, "installing"),
        (UpdatePhase::Manual, "manual"),
        (UpdatePhase::Error, "error"),
    ] {
        assert_eq!(serde_json::to_value(phase).unwrap(), json!(wire));
        assert_eq!(
            serde_json::from_value::<UpdatePhase>(json!(wire)).unwrap(),
            phase
        );
    }
}
