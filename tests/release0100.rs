//! Browser-scope fixtures from the original release 1.0.0 suite.
use scterra::{
    privacy::PALETTE_COMMANDS,
    tab_tools::overlay::{is_site_action, site_controls_height},
};
use std::collections::HashSet;

#[test]
fn site_controls_and_palette_have_original_release_100_entries() {
    assert!(is_site_action("content-toggle"));
    assert!(is_site_action("content:drm"));
    assert!(!is_site_action("content:everything"));
    let folded = site_controls_height(0, None, false, 0, Some((4, false)));
    let open = site_controls_height(0, None, false, 0, Some((4, true)));
    assert!(open > folded + 3 * 30);
    let ids = PALETTE_COMMANDS
        .iter()
        .map(|item| item.id)
        .collect::<Vec<_>>();
    assert!(ids.contains(&"screenshot-markup"));
    assert!(ids.contains(&"notifications"));
    assert_eq!(ids.iter().copied().collect::<HashSet<_>>().len(), ids.len());
}

#[test]
fn original_release_100_notes_include_protected_streaming() {
    let notes = scterra::release_notes::historical_release_notes()
        .iter()
        .find(|notes| notes.version == "1.0.0")
        .expect("historical release 1.0.0");
    assert!(notes.items.iter().any(|item| item.contains("Netflix")));
}
