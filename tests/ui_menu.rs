use scterra::ui_menu::{
    Align, FocusRow, Item, MenuAction, MenuKey, MenuOptions, MenuState, PanelRole, Placement, Row,
    next_focus, render_menu, render_panel,
};

const ROWS: [FocusRow<'_>; 5] = [
    FocusRow {
        role: "menuitem",
        disabled: true,
        aria_disabled: false,
    },
    FocusRow {
        role: "menuitemradio",
        disabled: false,
        aria_disabled: false,
    },
    FocusRow {
        role: "option",
        disabled: false,
        aria_disabled: true,
    },
    FocusRow {
        role: "separator",
        disabled: false,
        aria_disabled: false,
    },
    FocusRow {
        role: "option",
        disabled: false,
        aria_disabled: false,
    },
];

#[test]
fn navigation_filters_by_role_and_wraps_source_indexes() {
    use MenuKey::*;
    assert_eq!(next_focus(&ROWS, None, ArrowDown), Some(1));
    assert_eq!(next_focus(&ROWS, None, ArrowUp), Some(4));
    assert_eq!(next_focus(&ROWS, Some(4), ArrowDown), Some(1));
    assert_eq!(next_focus(&ROWS, Some(1), ArrowUp), Some(4));
    assert_eq!(next_focus(&ROWS, Some(1), ArrowDown), Some(4));
    assert_eq!(next_focus(&ROWS, Some(4), ArrowUp), Some(1));
    assert_eq!(next_focus(&ROWS, Some(0), Home), Some(1));
    assert_eq!(next_focus(&ROWS, Some(1), End), Some(4));
    assert_eq!(next_focus(&ROWS, Some(2), ArrowDown), Some(1));
    assert_eq!(next_focus(&ROWS, Some(3), ArrowUp), Some(4));
    assert_eq!(next_focus(&ROWS[..1], None, ArrowDown), None);
    assert_eq!(next_focus(&ROWS[1..2], Some(0), ArrowDown), Some(0));
}

#[test]
fn controlled_menu_reports_changes_without_overriding_shown() {
    use MenuAction::*;
    let mut state = MenuState::default();
    assert_eq!(state.apply(Escape), None);
    assert_eq!(state.apply(Toggle), Some(true));
    assert!(state.is_open());
    assert_eq!(state.apply(OutsidePointer), Some(false));
    assert!(!state.is_open());

    state.set_controlled(Some(true));
    assert_eq!(state.apply(Toggle), Some(false));
    assert!(state.is_open());
    assert_eq!(state.apply(Escape), Some(false));
    state.set_controlled(None);
    assert!(!state.is_open());
    assert_eq!(state.apply(Close), Some(false));
}

#[test]
fn honors_role_alignment_placement_and_trigger_semantics() {
    let opts = MenuOptions {
        align: Align::End,
        placement: Placement::Above,
        width_class: "w-32",
        outer_class: "wrapper",
    };
    let menu = render_menu("Choices", "Open", true, &opts, &[]);
    assert!(menu.contains(r#"class="relative wrapper""#));
    assert!(menu.contains(r#"aria-haspopup="menu" aria-expanded="true">Open</button>"#));
    assert!(menu.contains(r#"class="absolute z-30 bottom-full mb-1.5 right-0""#));
    assert!(menu.contains(r#"role="menu" aria-label="Choices" tabindex="-1""#));
    assert!(menu.contains("w-32 max-h-[min(28rem,70vh)] overflow-y-auto"));
    assert!(
        render_menu("Choices", "Open", true, &MenuOptions::default(), &[])
            .contains("top-full mt-1 left-0")
    );
    assert!(
        render_panel("Options", PanelRole::Listbox, "", &[]).starts_with(r#"<div role="listbox""#)
    );
    assert!(
        render_panel("Options", PanelRole::Dialog, "", &[]).starts_with(r#"<div role="dialog""#)
    );

    let closed = render_menu("Choices", "Open", false, &opts, &[Row::Label("hidden")]);
    assert!(closed.contains(r#"aria-expanded="false""#));
    assert!(!closed.contains("tabindex"));
    assert!(!closed.contains("hidden"));
}

#[test]
fn escapes_all_text_and_only_ticks_checked_rows() {
    let rows = [
        Row::Label("<Group>"),
        Row::Separator,
        Row::Item(Item {
            label: "<script>& go",
            hint: Some("a < b"),
            icon_text: Some("<icon>"),
            trailing_text: Some("& end"),
            title: Some("x\" autofocus"),
            disabled: true,
            danger: true,
            checked: Some(true),
        }),
        Row::Item(Item {
            label: "Not selected",
            checked: Some(false),
            ..Item::default()
        }),
        Row::Item(Item {
            label: "Open",
            ..Item::default()
        }),
    ];
    let panel = render_panel("A\"<B>", PanelRole::Menu, "wide\" onclick=\"bad", &rows);
    for fragment in [
        r#"aria-label="A&quot;&lt;B&gt;""#,
        r#"wide&quot; onclick=&quot;bad""#,
        "&lt;Group&gt;",
        r#"role="separator""#,
        r#"role="menuitemradio" aria-checked="true" disabled title="x&quot; autofocus""#,
        r#"role="menuitemradio" aria-checked="false""#,
        r#"role="menuitem" class="#,
        "text-danger",
        "&lt;script&gt;&amp; go",
        "a &lt; b",
        "&lt;icon&gt;",
        "&amp; end",
    ] {
        assert!(panel.contains(fragment), "{fragment}\n{panel}");
    }
    assert_eq!(panel.matches("<svg").count(), 1);
    assert!(!panel.contains("<script>"));
    assert!(!panel.contains(r#"onclick="bad""#));
}
