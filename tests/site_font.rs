use scterra::site_font::{SiteFont, is_site_font, site_font_of, with_site_font};

const TEXT: &str = "body, p, li, td, th, dd, dt, blockquote, h1, h2, h3, h4, h5, h6, input, textarea, article, section";

#[test]
fn generates_matching_css_for_all_font_choices() {
    let custom = "body { color: #444; }\n.icon { font-family: site-icons; }";
    for (font, marker, family) in [
        (SiteFont::Sans, "sans", "system-ui, sans-serif"),
        (SiteFont::Serif, "serif", "Georgia, serif"),
        (SiteFont::Mono, "mono", "ui-monospace, monospace"),
    ] {
        let css = with_site_font(custom, font);
        assert_eq!(
            css,
            format!(
                "/* scterra-font:{marker} */\n{TEXT} {{ font-family: {family} !important; }}\n/* end scterra-font */\n{custom}"
            )
        );
        assert_eq!(site_font_of(&css), font);
        assert_eq!(with_site_font(&css, font), css);
        assert_eq!(with_site_font(&css, SiteFont::Default), custom);
    }
    assert_eq!(site_font_of(custom), SiteFont::Default);
}

#[test]
fn replaces_the_first_block_without_changing_custom_css() {
    let second = "/* scterra-font:serif */ untouched /* end scterra-font */\n";
    let css = format!(
        "/* 日本語 */\n/* scterra-font:mono */\nunused\n/* end scterra-font */\n\n{second}footer {{ color: blue; }}"
    );
    assert_eq!(site_font_of(&css), SiteFont::Mono);
    let without_first = format!("/* 日本語 */\n\n{second}footer {{ color: blue; }}");
    assert_eq!(with_site_font(&css, SiteFont::Default), without_first);

    let replaced = with_site_font(&css, SiteFont::Sans);
    assert_eq!(site_font_of(&replaced), SiteFont::Sans);
    assert_eq!(with_site_font(&replaced, SiteFont::Default), without_first);
}

#[test]
fn preserves_unsupported_syntax_and_handles_unknown_complete_markers() {
    let malformed = "/* scterra-font:モノ */ a /* end scterra-font */\n";
    let unknown = "/* scterra-font:future_1 */\na\n/* end scterra-font */\r\n";
    let partial = "/* scterra-font:mono */ unfinished";
    let css = format!("{malformed}{unknown}{partial}");
    assert_eq!(site_font_of(&css), SiteFont::Default);
    assert_eq!(
        with_site_font(&css, SiteFont::Default),
        format!("{malformed}\r\n{partial}")
    );
    assert_eq!(with_site_font(partial, SiteFont::Default), partial);
    assert_eq!(site_font_of(partial), SiteFont::Default);
}

#[test]
fn validates_only_exact_site_font_names() {
    for name in ["default", "sans", "serif", "mono"] {
        let font = SiteFont::parse(name).expect("known choice");
        assert!(is_site_font(name));
        assert_eq!(font.as_str(), name);
    }
    for name in [
        "",
        "Sans",
        "MONO",
        " sans",
        "default ",
        "fiction",
        "sans-serif",
    ] {
        assert!(!is_site_font(name));
        assert_eq!(SiteFont::parse(name), None);
    }
}
