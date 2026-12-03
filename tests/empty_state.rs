use scterra::empty_state::{Action, CSS, EmptyState, no_matches, render};
#[test]
fn original_search_copy_and_status() {
    let h = render(no_matches(None));
    assert!(h.contains(r#"role="status""#));
    assert!(h.contains(r#"<svg aria-hidden="true" focusable="false" width="18" height="18""#));
    assert!(h.contains("Nothing matches that search"));
    assert!(h.contains("Try fewer or different words."));
    assert!(!h.contains("<button"));
    assert!(render(no_matches(Some("Change search"))).contains("Change search"));
    assert!(!render(no_matches(Some(""))).contains("sc-empty-state__help"));
}
#[test]
fn compact_action_without_empty_help() {
    let h = render(EmptyState {
        icon_paths: &["M 1 1 L 2 2"],
        title: "No entries yet",
        help: None,
        actions: &[Action {
            id: "create",
            label: "Add one",
        }],
        compact: true,
    });
    assert!(h.contains(r#"class="sc-empty-state sc-empty-state--compact""#));
    assert!(h.contains(r#"<button type="button" data-action="create">Add one</button>"#));
    assert!(!h.contains("sc-empty-state__help"));
    assert!(CSS.contains("dashed var(--sc-border)"));
}
#[test]
fn markup_escapes_all_values() {
    let h = render(EmptyState {
        icon_paths: &["\"><tag>"],
        title: "<title>&",
        help: Some("Use a<b"),
        actions: &[Action {
            id: "\"a&'b",
            label: "<Go>",
        }],
        compact: false,
    });
    assert!(h.contains(r#"d="&quot;&gt;&lt;tag&gt;""#));
    assert!(h.contains("&lt;title&gt;&amp;"));
    assert!(h.contains("Use a&lt;b"));
    assert!(h.contains(r#"data-action="&quot;a&amp;&#39;b">&lt;Go&gt;"#));
    assert!(!h.contains("<tag>"));
}
