use scterra::ui_icon_button::{CSS, IconButton, Size, render};

fn icon_button() -> IconButton<'static> {
    IconButton {
        label: "Go back",
        action_id: None,
        shortcut: None,
        icon_paths: &["M15 18l-6-6 6-6"],
        size: Size::default(),
        disabled: false,
    }
}

#[test]
fn default_is_named_native_and_medium_with_a_decorative_icon() {
    let html = render(icon_button()).unwrap();
    assert!(
        html.starts_with(
            r#"<button type="button" class="sc-ui-icon-button" aria-label="Go back">"#
        )
    );
    assert!(html.contains(r#"<svg width="16" height="16""#));
    assert!(html.contains(r#"aria-hidden="true" focusable="false""#));
    assert!(html.contains(r#"<path d="M15 18l-6-6 6-6"/>"#));
    assert!(!html.contains(" disabled"));
    assert!(CSS.contains("width:32px; height:32px"));
}

#[test]
fn disabled_small_controls_keep_native_inertness_and_focus_styling() {
    let html = render(IconButton {
        size: Size::Small,
        disabled: true,
        ..icon_button()
    })
    .unwrap();
    assert!(html.contains(r#"sc-ui-icon-button--small" aria-label="Go back" disabled>"#));
    assert!(CSS.contains("width:24px; height:24px"));
    assert!(
        CSS.contains(":disabled { pointer-events:none; color:var(--sc-text-faint); opacity:.6; }")
    );
    assert!(CSS.contains(
        ":focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }"
    ));
    assert!(CSS.contains(":enabled:hover"));
    assert!(CSS.contains(":enabled:active"));
}

#[test]
fn caller_metadata_and_path_data_are_escaped_without_adding_a_tooltip() {
    let html = render(IconButton {
        label: "Open <thing>",
        action_id: Some("\"act'"),
        shortcut: Some("Ctrl & G"),
        icon_paths: &["\"><box>"],
        ..icon_button()
    })
    .unwrap();
    assert!(html.contains(r#"aria-label="Open &lt;thing&gt;""#));
    assert!(html.contains(r#"data-icon-action="&quot;act&#39;""#));
    assert!(html.contains(r#"data-icon-shortcut="Ctrl &amp; G""#));
    assert!(html.contains(r#"<path d="&quot;&gt;&lt;box&gt;"/>"#));
    assert!(!html.contains("<box>") && !html.contains("title="));
    assert!(!html.contains("aria-keyshortcuts"));
}

#[test]
fn unnamed_icon_buttons_are_not_emitted() {
    for label in ["", " \t", "\u{feff}"] {
        assert!(
            render(IconButton {
                label,
                ..icon_button()
            })
            .is_none()
        );
    }
}
