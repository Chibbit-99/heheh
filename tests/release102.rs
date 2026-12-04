//! Browser-scope fixtures from the original release 1.0.2 suite.
use scterra::{
    privacy::PALETTE_COMMANDS,
    settings::sanitize_site_autoplay,
    tab_tools::{
        overlay::is_site_action,
        shortcuts::{ShortcutOverrides, build_keymap, palette_shortcut},
    },
};

#[test]
fn bookmark_all_tabs_can_be_remapped_and_has_a_palette_shortcut() {
    let overrides = ShortcutOverrides::new();
    let defaults = build_keymap(&overrides);
    assert_eq!(defaults.get("Ctrl+Shift+D"), Some(&"bookmark-all-tabs"));
    assert_eq!(defaults.get("Ctrl+D"), Some(&"bookmark"));
    let mut overrides = ShortcutOverrides::new();
    overrides.insert("bookmark-all-tabs".into(), vec!["Ctrl+Alt+B".into()]);
    let map = build_keymap(&overrides);
    assert_eq!(map.get("Ctrl+Shift+D"), None);
    assert_eq!(map.get("Ctrl+Alt+B"), Some(&"bookmark-all-tabs"));
    assert_eq!(
        palette_shortcut("bookmark-all-tabs"),
        Some("bookmark-all-tabs")
    );
    assert_eq!(
        PALETTE_COMMANDS
            .iter()
            .find(|command| command.id == "bookmark-all-tabs")
            .unwrap()
            .shortcut,
        Some("Ctrl Shift D")
    );
}

#[test]
fn site_autoplay_settings_are_validated_as_a_whole() {
    use scterra::privacy::site_content::SiteAutoplay::{Allow, Block};
    use serde_json::json;

    let valid = json!({"example.com":"allow", "news.test":"block"});
    let rules = sanitize_site_autoplay(&valid).unwrap();
    assert_eq!(rules["example.com"], Allow);
    assert_eq!(rules["news.test"], Block);
    assert!(sanitize_site_autoplay(&json!({})).unwrap().is_empty());
    for invalid in [
        json!({"example.com":"sometimes"}),
        json!({"not a host":"allow"}),
        json!(["example.com"]),
        json!({"example.com":"allow", "news.test":"invalid"}),
        json!(null),
    ] {
        assert!(sanitize_site_autoplay(&invalid).is_none(), "{invalid}");
    }
    let too_many: serde_json::Map<String, serde_json::Value> = (0..501)
        .map(|i| (format!("site{i}.test"), json!("allow")))
        .collect();
    assert!(sanitize_site_autoplay(&too_many.into()).is_none());
}

#[test]
fn original_release_102_has_its_reference_notes() {
    let notes = scterra::release_notes::historical_release_notes()
        .iter()
        .find(|notes| notes.version == "1.0.2")
        .expect("historical release 1.0.2");
    assert!(notes.items.len() > 3);
    assert!(notes.items.iter().any(|item| item.contains("Autoplay")));
    assert!(notes.items.iter().any(|item| item.contains("Ctrl Shift D")));
}

#[test]
fn site_controls_accept_the_autoplay_action() {
    assert!(is_site_action("content:autoplay"));
}
