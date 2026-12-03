use scterra::ui_field::{
    FieldState, InputKind, SelectOption, render_checkbox, render_input, render_select,
    render_switch, render_textarea,
};

fn field(label: &str, disabled: bool) -> FieldState<'_> {
    FieldState { label, disabled }
}

#[test]
fn input_uses_typed_attributes_original_classes_and_spellcheck_default() {
    let input = render_input(
        field("Find \"word\"", true),
        InputKind::Search,
        "<&\"'",
        Some("<example>"),
        None,
    );
    assert!(input.starts_with(r#"<input type="search" spellcheck="false" class="h-8"#));
    assert!(input.contains("focus-visible:outline-focus-ring"));
    assert!(
        input.contains(
            r#"aria-label="Find &quot;word&quot;" disabled value="&lt;&amp;&quot;&#39;""#
        )
    );
    assert!(input.contains(r#"placeholder="&lt;example&gt;""#));
    let custom = render_input(
        field("Address", false),
        InputKind::Url,
        "",
        None,
        Some(true),
    );
    assert!(custom.contains(r#"type="url" spellcheck="true""#));
    assert!(!custom.contains(" disabled"));
    assert!(!custom.contains(" placeholder="));
}

#[test]
fn textarea_preserves_initial_newlines_and_cannot_break_out_of_its_tag() {
    let area = render_textarea(
        field("Notes", false),
        "\n</textarea><tag>&",
        Some("\"note\""),
    );
    assert!(area.contains("min-h-16 resize-y"));
    assert!(area.contains(r#"aria-label="Notes" placeholder="&quot;note&quot;""#));
    assert!(area.contains(">\n\n&lt;/textarea&gt;&lt;tag&gt;&amp;</textarea>"));
    assert_eq!(area.matches("</textarea>").count(), 1);
    assert!(!area.contains("<tag>"));
}

#[test]
fn select_keeps_order_and_only_the_first_matching_option_selected() {
    let options = [
        SelectOption {
            label: "<first>",
            value: "a&\"",
            disabled: false,
        },
        SelectOption {
            label: "duplicate",
            value: "a&\"",
            disabled: true,
        },
        SelectOption {
            label: "last",
            value: "z",
            disabled: false,
        },
    ];
    let select = render_select(field("Pick one", false), &options, Some("a&\""));
    assert!(select.starts_with("<select"));
    assert!(select.contains("sc-select"));
    assert!(select.contains(r#"<option value="a&amp;&quot;" selected>&lt;first&gt;</option><option value="a&amp;&quot;" disabled>duplicate</option><option value="z">last</option>"#));
    assert_eq!(select.matches(" selected").count(), 1);
    let unknown = render_select(field("Pick one", true), &options, Some("absent"));
    assert!(unknown.contains(r#"aria-label="Pick one" disabled>"#));
    assert!(!unknown.contains(" selected"));
}

#[test]
fn switch_emits_role_initial_state_and_an_inert_button() {
    let on = render_switch(field("Night \"mode\"", true), true);
    assert!(on.starts_with(r#"<button type="button" role="switch" aria-checked="true""#));
    assert!(on.contains(r#"aria-label="Night &quot;mode&quot;" disabled>"#));
    assert!(on.contains("bg-accent"));
    assert!(on.contains("translate-x-4"));
    let off = render_switch(field("Night mode", false), false);
    assert!(off.contains(r#"aria-checked="false""#));
    assert!(off.contains("bg-border-strong"));
    assert!(!off.contains("translate-x-4"));
    for html in [on, off] {
        assert!(!html.contains("onclick="));
        assert!(!html.contains("<script"));
    }
}

#[test]
fn checkbox_uses_native_input_wrapping_label_checkmark_and_optional_hint() {
    let html = render_checkbox(field("Pin <tab>", true), true, Some("Keep it & <tag>"));
    assert!(html.starts_with("<label"));
    assert!(html.contains(r#"<input type="checkbox""#));
    assert!(html.contains(" checked disabled>"));
    assert!(html.contains("opacity-50"));
    assert!(html.contains("peer-checked:block"));
    assert!(html.contains("M3.5 8.5l3 3 6-7"));
    assert!(html.contains("<span>Pin &lt;tab&gt;</span>"));
    assert!(html.contains("Keep it &amp; &lt;tag&gt;"));
    assert!(html.ends_with("</label>"));
    let unchecked = render_checkbox(field("Pin", false), false, Some(""));
    assert!(!unchecked.contains(" checked>"));
    assert!(!unchecked.contains(" disabled>"));
    assert!(!unchecked.contains("text-2xs text-text-faint"));
}
