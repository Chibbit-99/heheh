use scterra::ui_segmented::{CSS, Segment, Size, Style, Value, render};

fn option<'a>(id: &'a str, label: &'a str, value: Value<'a>) -> Segment<'a> {
    Segment { id, label, value }
}

#[test]
fn default_radio_group_fills_its_width_and_keeps_source_order() {
    let options = [
        option("normal", "Normal", Value::Text("normal")),
        option("compact", "Compact", Value::Text("compact")),
    ];
    let html = render(
        "Density",
        Value::Text("compact"),
        &options,
        Style::default(),
    );
    assert!(html.contains(
        r#"class="sc-segmented sc-segmented--fill" role="radiogroup" aria-label="Density""#
    ));
    assert!(html.contains(r#"role="radio" aria-checked="false" data-segment="normal">Normal"#));
    assert!(html.contains(r#"role="radio" aria-checked="true" data-segment="compact">Compact"#));
    assert!(html.find(">Normal").unwrap() < html.find(">Compact").unwrap());
    assert!(!html.contains("aria-disabled="));
    assert!(CSS.contains("flex:1"));
    assert!(CSS.contains("height:28px"));
}

#[test]
fn disabled_small_group_uses_native_disabled_buttons_and_content_width() {
    let options = [option("enabled", "Enabled", Value::Bool(true))];
    let style = Style {
        disabled: Some(true),
        fill: false,
        size: Size::Small,
    };
    let html = render("Feature", Value::Bool(true), &options, style);
    assert!(html.contains(r#"class="sc-segmented sc-segmented--small""#));
    assert!(html.contains(r#"aria-disabled="true""#));
    assert!(html.contains(r#"aria-checked="true" disabled data-segment="enabled""#));
    assert!(!html.contains("sc-segmented--fill"));
    assert!(CSS.contains("height:24px"));
    assert!(CSS.contains("var(--sc-focus-ring)"));
}

#[test]
fn selection_uses_strict_types_and_javascript_number_equality() {
    let options = [
        option("text", "2", Value::Text("2")),
        option("num", "Number 2", Value::Number(2.0)),
        option("bool", "True", Value::Bool(true)),
        option("zero", "Zero", Value::Number(-0.0)),
        option("nan", "Not a number", Value::Number(f64::NAN)),
    ];
    let html = render("Value", Value::Number(2.0), &options, Style::default());
    assert!(html.contains(r#"aria-checked="true" data-segment="num""#));
    assert_eq!(html.matches(r#"aria-checked="true""#).count(), 1);
    let zero = render("Value", Value::Number(0.0), &options, Style::default());
    assert!(zero.contains(r#"aria-checked="true" data-segment="zero""#));
    let nan = render("Value", Value::Number(f64::NAN), &options, Style::default());
    assert!(!nan.contains(r#"aria-checked="true""#));
}

#[test]
fn labels_and_opaque_ids_are_escaped_and_false_disablement_is_not_native() {
    let options = [option("\"'&<", "<One> & two", Value::Bool(false))];
    let html = render(
        "A<\"",
        Value::Bool(false),
        &options,
        Style {
            disabled: Some(false),
            ..Style::default()
        },
    );
    assert!(html.contains(r#"aria-label="A&lt;&quot;" aria-disabled="false""#));
    assert!(html.contains(r#"data-segment="&quot;&#39;&amp;&lt;">&lt;One&gt; &amp; two"#));
    assert!(!html.contains(" disabled"));
}
