use scterra::spinner::{CSS, decorative_large, render};

#[test]
fn default_spinner_announces_working_and_respects_reduced_motion() {
    let html = render(None, false);
    assert!(html.contains(r#"class="sc-spinner" role="status" aria-label="Working""#));
    assert!(CSS.contains("width:12px; height:12px"));
    assert!(CSS.contains("border-top-color:var(--sc-accent)"));
    assert!(CSS.contains("@media (prefers-reduced-motion: reduce)"));
    assert!(CSS.contains("animation:none"));
}

#[test]
fn inverse_status_escapes_custom_labels_and_uses_current_color() {
    let html = render(Some("Sync \"A\" & <B>'s"), true);
    assert!(html.contains(r#"class="sc-spinner sc-spinner--inverse""#));
    assert!(html.contains(r#"aria-label="Sync &quot;A&quot; &amp; &lt;B&gt;&#39;s""#));
    assert!(CSS.contains("border-top-color:currentColor"));
    assert!(render(Some(""), false).contains(r#"aria-label="""#));
}

#[test]
fn larger_decoration_does_not_add_its_own_live_status() {
    let html = decorative_large();
    assert!(html.contains(r#"class="sc-spinner sc-spinner--large" aria-hidden="true""#));
    assert!(!html.contains("role="));
    assert!(!html.contains("aria-label="));
    assert!(CSS.contains("width:24px; height:24px"));
}
