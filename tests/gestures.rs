use scterra::gestures::{
    GESTURE_ACTIONS, GestureAction, PagePrefs, gesture_arrows, gesture_from, is_gesture_action,
};
use serde_json::{from_value, json, to_value};

#[test]
fn preserves_original_gesture_order_paths_and_labels() {
    let rows = [
        ("back", "Back", "L", GestureAction::Back),
        ("forward", "Forward", "R", GestureAction::Forward),
        ("top", "Scroll to the top", "U", GestureAction::Top),
        ("bottom", "Scroll to the bottom", "D", GestureAction::Bottom),
        ("reload", "Reload", "UD", GestureAction::Reload),
        ("close", "Close tab", "DR", GestureAction::Close),
        ("new-tab", "New tab", "DU", GestureAction::NewTab),
        ("reopen", "Reopen closed tab", "UL", GestureAction::Reopen),
    ];
    assert_eq!(GESTURE_ACTIONS.len(), rows.len());
    for ((id, label, path, action), entry) in rows.into_iter().zip(GESTURE_ACTIONS) {
        assert_eq!(
            (entry.action.id(), entry.label, entry.path),
            (id, label, path)
        );
        assert_eq!(gesture_from(path), Some(action));
        assert!(is_gesture_action(id));
        assert_eq!(to_value(action).unwrap(), json!(id));
        assert_eq!(from_value::<GestureAction>(json!(id)).unwrap(), action);
    }
}

#[test]
fn rejects_inexact_paths_and_action_ids_but_renders_unknown_directions_as_written() {
    for path in ["", "l", " U", "LU", "UDD", "→"] {
        assert_eq!(gesture_from(path), None);
    }
    for id in ["", "Back", "back ", "newTab", "return"] {
        assert!(!is_gesture_action(id));
    }
    assert_eq!(gesture_arrows("LRUD"), "← → ↑ ↓");
    assert_eq!(gesture_arrows("Dx🚀R"), "↓ x 🚀 →");
    assert_eq!(gesture_arrows(""), "");
}

#[test]
fn page_preferences_retain_the_original_boolean_wire_names() {
    let wire = json!({
        "globalPrivacyControl": true,
        "mouseGestures": false,
        "middleClickScroll": true,
        "protectedContent": false,
        "blockAutoplay": true,
    });
    let prefs: PagePrefs = from_value(wire.clone()).unwrap();
    assert!(prefs.global_privacy_control && prefs.middle_click_scroll && prefs.block_autoplay);
    assert!(!prefs.mouse_gestures && !prefs.protected_content);
    assert_eq!(to_value(prefs).unwrap(), wire);
    assert!(from_value::<PagePrefs>(json!({"mouseGestures": "false"})).is_err());
}
