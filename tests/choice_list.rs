use scterra::choice_list::{CSS, Choice, Mode, render};

fn choice(id: &str) -> Choice<'_> {
    Choice {
        id,
        label: id,
        note: None,
        trailing: None,
        checked: false,
        disabled: false,
    }
}

#[test]
fn uses_original_radio_group_roles_selected_dot_and_row_order() {
    let light = Choice {
        checked: true,
        ..choice("light")
    };
    let dark = choice("dark");
    let html = render("Theme", Mode::Single, &[light, dark]);
    assert!(html.contains(r#"role="radiogroup" aria-label="Theme""#));
    assert!(html.contains(r#"role="radio" aria-checked="true" data-choice="light""#));
    assert!(html.contains(r#"role="radio" aria-checked="false" data-choice="dark""#));
    assert_eq!(html.matches("sc-choice__dot").count(), 1);
    assert!(html.contains(r#"class="sc-choice__mark" aria-hidden="true""#));
    assert!(html.find(">light<").unwrap() < html.find(">dark<").unwrap());
    assert!(!html.contains("<svg"));
}

#[test]
fn multiple_choices_use_checkbox_ticks_and_native_disabled_state() {
    let first = Choice {
        checked: true,
        disabled: true,
        ..choice("first")
    };
    let second = Choice {
        checked: true,
        ..choice("second")
    };
    let html = render(
        "Features",
        Mode::Multiple,
        &[first, second, choice("third")],
    );
    assert!(html.contains(r#"role="group" aria-label="Features""#));
    assert!(html.contains(r#"role="checkbox" aria-checked="true" disabled data-choice="first""#));
    assert!(html.contains(r#"role="checkbox" aria-checked="false" data-choice="third""#));
    assert_eq!(html.matches("<svg").count(), 2);
    assert!(!html.contains("sc-choice__dot"));
    assert!(CSS.contains("var(--sc-surface-active)"));
    assert!(CSS.contains(":focus-visible"));
}

#[test]
fn all_external_text_is_escaped_and_empty_optional_text_is_omitted() {
    let row = Choice {
        id: "\"&'",
        label: "<safe>",
        note: Some("x > y"),
        trailing: Some("<end>"),
        ..choice("unused")
    };
    let blank = Choice {
        note: Some(""),
        trailing: Some(""),
        ..choice("blank")
    };
    let html = render("\"<group>", Mode::Single, &[row, blank]);
    assert!(html.contains(r#"aria-label="&quot;&lt;group&gt;""#));
    assert!(html.contains(r#"data-choice="&quot;&amp;&#39;""#));
    assert!(html.contains("&lt;safe&gt;"));
    assert!(html.contains("x &gt; y"));
    assert!(html.contains("&lt;end&gt;"));
    assert_eq!(html.matches("sc-choice__note").count(), 1);
    assert_eq!(html.matches("sc-choice__trailing").count(), 1);
    assert!(!html.contains("<safe>") && !html.contains("<end>"));
}
