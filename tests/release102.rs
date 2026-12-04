//! Browser-scope fixtures from the original release 1.0.2 suite.
use scterra::{
    privacy::PALETTE_COMMANDS,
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
fn site_controls_accept_the_autoplay_action() {
    assert!(is_site_action("content:autoplay"));
}
