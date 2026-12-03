use scterra::onboarding::{
    DONE_KEY, GETTING_STARTED, GettingStartedId, OnboardingState, OnboardingWrite, SHOW_KEY,
    begin_onboarding, mark_onboarding_done, onboarding_state, set_onboarding_shown,
};
use serde_json::{Value, json};

#[test]
fn preserves_the_original_checklist_order_labels_and_shortcuts() {
    assert_eq!(
        GETTING_STARTED.map(|item| (item.id.as_str(), item.title, item.action, item.shortcut)),
        [
            (
                "assistant",
                "Ask about any page",
                "Open the assistant",
                Some("Ctrl Shift A")
            ),
            ("brief", "Get a brief every morning", "Set one up", None),
            ("split", "Two tabs side by side", "Try split view", None),
            (
                "palette",
                "Do anything from the keyboard",
                "Open the palette",
                Some("Ctrl K")
            ),
            ("customise", "Make this page yours", "Customise", None),
        ],
    );
    assert_eq!(
        GETTING_STARTED[4].detail,
        "Add widgets like notes, a calendar or your reading list, and a picture."
    );
    for item in GETTING_STARTED {
        assert_eq!(GettingStartedId::parse(item.id.as_str()), Some(item.id));
    }
    assert_eq!(GettingStartedId::parse("customize"), None);
    assert_eq!(GettingStartedId::parse("Assistant"), None);
}

#[test]
fn shows_only_after_first_run_and_preserves_an_existing_choice() {
    assert_eq!(begin_onboarding(None), Some(OnboardingWrite::Shown(true)));
    for choice in [
        Value::Null,
        json!(true),
        json!(false),
        json!("true"),
        json!(1),
    ] {
        assert_eq!(begin_onboarding(Some(&choice)), None);
        assert_eq!(
            onboarding_state(Some(&choice), None).show,
            choice == json!(true)
        );
    }
    assert_eq!(
        set_onboarding_shown(false).into_key_value(),
        (SHOW_KEY, json!(false))
    );
    assert_eq!(
        set_onboarding_shown(true).into_key_value(),
        (SHOW_KEY, json!(true))
    );
}

#[test]
fn filters_progress_without_changing_the_order_or_deduplicating_existing_entries() {
    for invalid in [Value::Null, json!("split"), json!({"id":"split"})] {
        assert!(onboarding_state(None, Some(&invalid)).done.is_empty());
    }
    let state = onboarding_state(
        Some(&json!(true)),
        Some(&json!([
            "palette",
            "foreign",
            null,
            "assistant",
            "palette",
            false
        ])),
    );
    assert_eq!(
        state,
        OnboardingState {
            show: true,
            done: vec![
                GettingStartedId::Palette,
                GettingStartedId::Assistant,
                GettingStartedId::Palette
            ],
        }
    );
    assert_eq!(
        serde_json::to_value(state).unwrap(),
        json!({"show":true,"done":["palette","assistant","palette"]}),
    );
}

#[test]
fn marks_once_and_keeps_the_saved_payload_independent_from_visibility() {
    let saved = json!(["assistant", "retired-step", "split"]);
    assert_eq!(
        mark_onboarding_done(Some(&saved), GettingStartedId::Assistant),
        None
    );
    assert_eq!(
        mark_onboarding_done(Some(&saved), GettingStartedId::Brief)
            .unwrap()
            .into_key_value(),
        (DONE_KEY, json!(["assistant", "split", "brief"])),
    );
    assert_eq!(
        mark_onboarding_done(None, GettingStartedId::Customise)
            .unwrap()
            .into_key_value(),
        (DONE_KEY, json!(["customise"])),
    );
}
