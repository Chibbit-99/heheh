use scterra::{
    preset_gallery_view::{
        GalleryIntent, card_title, chip_label, keyboard_intent, opening_intent, preset_icon,
        remove_chip_label, render_gallery, theme_name,
    },
    reports::presets::{REPORT_PRESETS, ReportPreset},
};

fn custom(id: &str, name: &str, description: &str, icon: &str, theme: &str) -> ReportPreset {
    ReportPreset {
        id: id.to_owned().into(),
        name: name.to_owned().into(),
        description: description.to_owned().into(),
        icon: icon.to_owned().into(),
        theme: theme.to_owned().into(),
        shape: "HIDDEN SHAPE".into(),
    }
}

#[test]
fn built_in_gallery_uses_the_original_order_and_accessible_labels() {
    let gallery = render_gallery(&[], false);
    assert!(gallery.contains(r#"role="dialog" aria-label="Report presets""#));
    assert!(gallery.contains("Make a report"));
    assert!(gallery.contains(r#"aria-label="Close presets""#));
    assert!(gallery.contains("grid-cols-2"));
    assert!(!gallery.contains("Your templates"));
    assert!(!gallery.contains(">Built in<"));
    assert_eq!(
        gallery.matches("data-preset=").count(),
        REPORT_PRESETS.len()
    );
    let mut after = 0;
    for preset in REPORT_PRESETS {
        let needle = format!(r#"data-preset="{}""#, preset.id);
        after += gallery[after..].find(&needle).unwrap() + needle.len();
    }
    assert_eq!(
        card_title(&REPORT_PRESETS[0]),
        "A side-by-side table of the pages you picked. Clean design."
    );
}

#[test]
fn custom_group_precedes_built_ins_and_uses_the_wide_layout() {
    let templates = [
        custom("mine-first", "First", "Details", "Users", "notebook"),
        custom("mine-second", "Second", "Details", "Map", "modern"),
    ];
    let gallery = render_gallery(&templates, true);
    let yours = gallery.find(">Yours<").unwrap();
    let first = gallery.find(r#"data-preset="mine-first""#).unwrap();
    let second = gallery.find(r#"data-preset="mine-second""#).unwrap();
    let built_in = gallery.find(">Built in<").unwrap();
    let compare = gallery.find(r#"data-preset="compare""#).unwrap();
    assert!(yours < first && first < second && second < built_in && built_in < compare);
    assert_eq!(
        gallery
            .matches("grid-cols-[repeat(auto-fill,minmax(200px,1fr))]")
            .count(),
        2,
    );
    assert!(!gallery.contains("HIDDEN SHAPE"));
    assert!(!gallery.contains("Delete the"));
}

#[test]
fn uses_known_icons_theme_names_and_chip_labels() {
    let preset = custom("mine-one", "Weekly", "Some details", "Star", "editorial");
    assert_eq!(preset_icon(&preset), "Star");
    assert_eq!(card_title(&preset), "Some details. Editorial design.");
    assert_eq!(chip_label(&preset), "Weekly report");
    assert_eq!(remove_chip_label(&preset), "Don't make a Weekly report");
    assert_eq!(theme_name("academic"), "Academic");
    assert_eq!(theme_name("unknown-theme"), "unknown-theme");
    for name in ["unknown", "constructor", "FileText", "star"] {
        assert_eq!(preset_icon(&custom("x", "x", "", name, "")), "FileText");
    }
}

#[test]
fn expresses_focus_and_dismissal_intents_without_performing_actions() {
    assert_eq!(
        opening_intent(&[]),
        Some(GalleryIntent::FocusCard("compare"))
    );
    let templates = [custom("mine-focus", "Focus", "", "Star", "clean")];
    assert_eq!(
        opening_intent(&templates),
        Some(GalleryIntent::FocusCard("mine-focus"))
    );
    assert_eq!(keyboard_intent("Escape"), Some(GalleryIntent::Close));
    for key in ["Enter", "ArrowDown", "Tab", "escape"] {
        assert_eq!(keyboard_intent(key), None);
    }
}

#[test]
fn escapes_custom_card_text_and_attribute_values() {
    let templates = [custom(
        "x\" onpointerdown=\"bad",
        "<script>&",
        "It's <odd>",
        "<svg onload=\"bad\">",
        "<theme>",
    )];
    let gallery = render_gallery(&templates, false);
    assert!(gallery.contains(r#"data-preset="x&quot; onpointerdown=&quot;bad""#));
    assert!(gallery.contains("It&#39;s &lt;odd&gt;. &lt;theme&gt; design."));
    assert!(gallery.contains("&lt;script&gt;&amp;"));
    assert!(gallery.contains(r#"data-icon="FileText""#));
    for forbidden in [
        "<script>",
        "<svg",
        r#" onpointerdown="bad""#,
        "onclick=",
        "HIDDEN SHAPE",
    ] {
        assert!(!gallery.contains(forbidden));
    }
}
