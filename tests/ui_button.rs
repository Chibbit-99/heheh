use scterra::ui_button::{Button, ButtonType, CSS, Size, Variant, render};

#[test]
fn default_is_a_32px_secondary_non_submit_button() {
    let html = render(Button {
        label: "Cancel",
        ..Button::default()
    });
    assert_eq!(
        html,
        r#"<button type="button" class="sc-ui-button sc-ui-button--secondary sc-ui-button--medium">Cancel</button>"#
    );
    assert!(CSS.contains("height:32px; gap:8px; padding:0 12px"));
    assert!(CSS.contains("box-shadow:var(--sc-shadow-1)"));
}

#[test]
fn small_primary_submit_and_large_ghost_reset_are_explicit() {
    let submit = render(Button {
        label: "Save",
        kind: ButtonType::Submit,
        size: Size::Small,
        variant: Variant::Primary,
        ..Button::default()
    });
    let reset = render(Button {
        label: "Reset",
        kind: ButtonType::Reset,
        size: Size::Large,
        variant: Variant::Ghost,
        ..Button::default()
    });
    assert!(submit.contains(
        r#"type="submit" class="sc-ui-button sc-ui-button--primary sc-ui-button--small""#
    ));
    assert!(
        reset.contains(
            r#"type="reset" class="sc-ui-button sc-ui-button--ghost sc-ui-button--large""#
        )
    );
    assert!(CSS.contains("height:28px; gap:6px; padding:0 10px"));
    assert!(CSS.contains("height:40px; gap:8px; padding:0 20px"));
    assert!(CSS.contains("opacity:.85"));
    assert!(CSS.contains("color:var(--sc-text-muted)"));
}

#[test]
fn native_disabled_and_focus_reduced_motion_are_preserved() {
    let html = render(Button {
        label: "Save",
        disabled: true,
        ..Button::default()
    });
    assert!(html.contains(r#"--medium" disabled>Save"#));
    assert!(CSS.contains(":disabled { pointer-events:none; opacity:.5; }"));
    assert!(CSS.contains(
        ":focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }"
    ));
    assert!(CSS.contains(":enabled:active { scale:.98; }"));
    assert!(CSS.contains("@media (prefers-reduced-motion: reduce)"));
}

#[test]
fn labels_action_id_and_decorative_path_data_are_escaped() {
    let html = render(Button {
        label: "<Save>&",
        aria_label: Some("Save \"A\""),
        action_id: Some("\"id'"),
        icon_paths: &["\"><tag>"],
        ..Button::default()
    });
    assert!(html.contains(r#"aria-label="Save &quot;A&quot;" data-button="&quot;id&#39;""#));
    assert!(html.contains(r#"aria-hidden="true" focusable="false""#));
    assert!(html.contains(r#"<path d="&quot;&gt;&lt;tag&gt;"/>"#));
    assert!(html.contains("&lt;Save&gt;&amp;"));
    assert!(!html.contains("<tag>"));
}
