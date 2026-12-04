use scterra::tab_tools::shortcuts::{
    RecentCycle, ShortcutMatch, ShortcutOverrides, resolve_shortcut,
};

#[test]
fn dispatch_obeys_disabled_overrides_fixed_keys_recording_and_app_filtering() {
    let mut overrides = ShortcutOverrides::new();
    overrides.insert("new-tab".into(), vec!["Ctrl+N".into()]);
    overrides.insert("reload".into(), vec![]);
    assert_eq!(resolve_shortcut("Ctrl+T", &overrides, false, false), None);
    assert_eq!(
        resolve_shortcut("Ctrl+N", &overrides, false, false),
        Some(ShortcutMatch::Action("new-tab"))
    );
    assert_eq!(resolve_shortcut("Ctrl+N", &overrides, true, false), None);
    assert_eq!(resolve_shortcut("Ctrl+N", &overrides, false, true), None);
    assert_eq!(
        resolve_shortcut("Ctrl+W", &overrides, false, true),
        Some(ShortcutMatch::Action("close-tab"))
    );
    assert_eq!(resolve_shortcut("F5", &overrides, false, false), None);
    overrides.insert("new-tab".into(), vec!["Ctrl+1".into()]);
    assert_eq!(
        resolve_shortcut("Ctrl+1", &overrides, false, false),
        Some(ShortcutMatch::Tab(0))
    );
    assert_eq!(
        resolve_shortcut("Ctrl+Alt+9", &overrides, false, false),
        Some(ShortcutMatch::Workspace(8))
    );
    assert_eq!(resolve_shortcut("Ctrl+1", &overrides, true, false), None);
}

#[test]
fn modified_function_keys_use_explicit_bindings_before_bare_key_fallback() {
    let overrides = ShortcutOverrides::new();
    assert_eq!(
        resolve_shortcut("Ctrl+F5", &overrides, false, false),
        Some(ShortcutMatch::Action("hard-reload"))
    );
    assert_eq!(
        resolve_shortcut("Ctrl+Shift+F12", &overrides, false, false),
        Some(ShortcutMatch::Action("devtools"))
    );
    let overrides = ShortcutOverrides::from([("find".into(), vec!["Ctrl+F12".into()])]);
    assert_eq!(
        resolve_shortcut("Ctrl+F12", &overrides, false, false),
        Some(ShortcutMatch::Action("find"))
    );
}

#[test]
fn recent_cycle_stays_frozen_until_release_and_tolerates_closed_tabs() {
    let mut cycle = RecentCycle::default();
    assert_eq!(cycle.step(&[1, 3, 2], 1, 1), Some(3));
    assert_eq!(cycle.step(&[3, 1, 2], 3, 1), Some(2));
    assert_eq!(cycle.step(&[2, 3, 1], 2, -1), Some(3));
    cycle.end();
    assert_eq!(cycle.step(&[3, 2, 1], 3, 1), Some(2));
    assert_eq!(cycle.step(&[2, 1], 2, 1), Some(1));
    assert_eq!(cycle.step(&[], 1, 1), None);
}

#[test]
fn interactive_edits_are_atomic_and_distinguish_disable_from_reset() {
    use scterra::tab_tools::shortcuts::edit_override;
    let mut overrides = ShortcutOverrides::new();
    for (id, keys) in [
        ("unknown", vec!["Ctrl+Y".into()]),
        ("new-tab", vec!["Y".into()]),
        ("new-tab", vec!["Ctrl+1".into()]),
        ("new-tab", vec!["Ctrl+Alt+9".into()]),
        ("new-tab", vec!["Ctrl+W".into()]),
        ("new-tab", vec!["Ctrl+Y".into(); 4]),
    ] {
        assert!(edit_override(&mut overrides, id, Some(keys)).is_err());
        assert!(
            overrides.is_empty(),
            "refused edits do not partly mutate preferences"
        );
    }
    assert!(edit_override(&mut overrides, "new-tab", Some(vec!["Ctrl+Shift+Y".into()])).unwrap());
    assert!(!edit_override(&mut overrides, "new-tab", Some(vec!["Ctrl+Shift+Y".into()])).unwrap());
    assert_eq!(resolve_shortcut("Ctrl+T", &overrides, false, false), None);
    assert!(edit_override(&mut overrides, "new-tab", Some(vec![])).unwrap());
    assert_eq!(
        resolve_shortcut("Ctrl+Shift+Y", &overrides, false, false),
        None
    );
    assert!(edit_override(&mut overrides, "new-tab", None).unwrap());
    assert_eq!(
        resolve_shortcut("Ctrl+T", &overrides, false, false),
        Some(ShortcutMatch::Action("new-tab"))
    );
}

#[test]
fn only_trusted_settings_recording_documents_suppress_native_accelerators() {
    use scterra::tab_tools::shortcuts::recording_address;
    assert!(recording_address("sc://settings/#keyboard/record/new-tab"));
    for address in [
        "https://settings/#keyboard/record/new-tab",
        "sc://reports/#keyboard/record/new-tab",
        "sc://settings/change#keyboard/record/new-tab",
        "sc://settings/#keyboard/record/unknown",
        "sc://settings/#keyboard",
        "sc://settings:8080/#keyboard/record/new-tab",
        "sc://user@settings/#keyboard/record/new-tab",
        "https://example.test/sc://settings/#keyboard/record/new-tab",
    ] {
        assert!(!recording_address(address), "{address}");
    }
}
