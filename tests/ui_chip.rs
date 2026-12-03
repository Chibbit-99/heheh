use scterra::ui_chip::{CSS, Chip, Size, render};

fn chip<'a>() -> Chip<'a> {
    Chip {
        label: "Tabs",
        id: "tabs",
        on: false,
        disabled: false,
        size: Size::default(),
    }
}

#[test]
fn default_is_medium_and_marks_the_unpressed_state() {
    let html = render(chip());
    assert_eq!(
        html,
        r#"<button type="button" class="sc-chip" aria-pressed="false" data-chip="tabs">Tabs</button>"#
    );
    assert!(CSS.contains("height:28px"));
    assert!(CSS.contains("var(--sc-focus-ring)"));
}

#[test]
fn small_pressed_chip_uses_native_disabled_semantics() {
    let html = render(Chip {
        on: true,
        disabled: true,
        size: Size::Small,
        ..chip()
    });
    assert!(html.contains(r#"class="sc-chip sc-chip--small" aria-pressed="true" disabled"#));
    assert!(CSS.contains("height:24px"));
    assert!(CSS.contains("var(--sc-surface-active)"));
}

#[test]
fn labels_and_opaque_ids_are_escaped() {
    let html = render(Chip {
        label: "<Tabs> & windows",
        id: "\"'&<",
        ..chip()
    });
    assert!(html.contains(r#"data-chip="&quot;&#39;&amp;&lt;">&lt;Tabs&gt; &amp; windows"#));
    assert!(!html.contains("<Tabs>"));
}
