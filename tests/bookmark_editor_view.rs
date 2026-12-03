use scterra::bookmark_editor_view::{BookmarkEditorView, render_bookmark_editor};
use scterra::library::BookmarkGroup;

fn group(id: u64, name: &str, position: usize, parent_id: Option<u64>) -> BookmarkGroup {
    BookmarkGroup {
        id,
        name: name.into(),
        position,
        parent_id,
    }
}

fn view(groups: &[BookmarkGroup]) -> BookmarkEditorView<'_> {
    BookmarkEditorView {
        title: "Example bookmark",
        editable_address: None,
        group_id: None,
        groups,
        problem: None,
    }
}

#[test]
fn renders_name_and_optionally_address_in_original_label_order() {
    let hidden = render_bookmark_editor(view(&[]));
    assert!(hidden.starts_with(r#"<section role="dialog" aria-label="Edit bookmark""#));
    assert!(hidden.contains(r#"aria-label="Bookmark name" value="Example bookmark""#));
    assert!(!hidden.contains("Bookmark address"));
    let shown = render_bookmark_editor(BookmarkEditorView {
        editable_address: Some("https://example.test/?a=1&b=2"),
        ..view(&[])
    });
    assert!(shown.find("Bookmark name").unwrap() < shown.find("Bookmark address").unwrap());
    assert!(shown.find("Bookmark address").unwrap() < shown.find("Bookmark folder").unwrap());
    assert!(
        shown
            .contains(r#"aria-label="Bookmark address" value="https://example.test/?a=1&amp;b=2""#)
    );
}

#[test]
fn shows_none_and_nested_folder_paths_in_original_input_order() {
    let groups = [
        group(20, "Trips", 10, None),
        group(30, "Japan & <maps>", 7, Some(20)),
        group(10, "Work", 0, None),
    ];
    let html = render_bookmark_editor(BookmarkEditorView {
        group_id: Some(30),
        ..view(&groups)
    });
    assert!(html.contains(concat!(
        r#"<option value="">None</option><option value="20">Trips</option>"#,
        r#"<option value="30" selected>Trips / Japan &amp; &lt;maps&gt;</option><option value="10">Work</option>"#
    )));
    assert_eq!(html.matches(" selected").count(), 1);
}

#[test]
fn defaults_to_none_for_missing_or_unreachable_folder() {
    let groups = [group(1, "Root", 0, None), group(2, "Orphan", 1, Some(99))];
    for group_id in [None, Some(2), Some(999)] {
        let html = render_bookmark_editor(BookmarkEditorView {
            group_id,
            ..view(&groups)
        });
        assert!(html.contains(r#"<option value="" selected>None</option>"#));
        assert!(!html.contains("Orphan"));
        assert_eq!(html.matches(" selected").count(), 1);
    }
}

#[test]
fn escapes_values_and_optional_problem_without_executable_markup() {
    let html = render_bookmark_editor(BookmarkEditorView {
        title: "A \"name\" <&'",
        editable_address: Some("https://example.test/\" <script>"),
        problem: Some("Cannot save <problem> & \"details\""),
        ..view(&[])
    });
    assert!(html.contains(r#"value="A &quot;name&quot; &lt;&amp;&#39;""#));
    assert!(html.contains(r#"value="https://example.test/&quot; &lt;script&gt;""#));
    assert!(html.contains(r#"<p role="alert" class="text-xs text-danger">Cannot save &lt;problem&gt; &amp; &quot;details&quot;</p>"#));
    assert!(!html.contains("<script>"));
    let empty = render_bookmark_editor(BookmarkEditorView {
        problem: Some(""),
        ..view(&[])
    });
    assert!(!empty.contains("role=\"alert\""));
}

#[test]
fn retains_inert_button_labels_but_never_emits_actions_or_focus() {
    let html = render_bookmark_editor(view(&[]));
    for label in ["Remove", "Cancel", "Save"] {
        assert!(html.contains(&format!(
            "<button type=\"button\" disabled>{label}</button>"
        )));
    }
    for forbidden in [
        "<form",
        " action=",
        "href=",
        "onclick=",
        "autofocus",
        "type=\"submit\"",
    ] {
        assert!(!html.contains(forbidden), "{forbidden}");
    }
}
