use FaviconGlyph::*;
use FaviconKind::Glyph;
use scterra::favicon_choice::{
    FaviconChoice, FaviconGlyph, FaviconKind, GlyphTone, favicon_choice,
};

const WEB: &str = "https://example.test/";

#[test]
fn spinner_always_wins_and_is_fourteen_pixels_even_when_compact() {
    for address in ["sc://newtab/", "view-source:https://example.test/", WEB] {
        for small in [false, true] {
            let icon = favicon_choice(address, Some("icon"), Some("icon"), true, small);
            assert_eq!(
                icon,
                FaviconChoice {
                    kind: FaviconKind::Spinner,
                    pixels: 14
                }
            );
            assert_eq!(icon.glyph_tone(), None);
            assert_eq!(icon.glyph_stroke_width(), None);
        }
    }
}

#[test]
fn original_internal_glyphs_override_the_caller_image() {
    for (name, glyph) in [
        ("newtab", House),
        ("briefs", Newspaper),
        ("pdf", FileText),
        ("settings", Settings),
        ("ai", Bot),
        ("assistant", MessageCircle),
        ("flags", FlaskConical),
        ("history", History),
        ("bookmarks", Bookmark),
        ("downloads", Download),
        ("tasks", Activity),
        ("watching", Eye),
        ("reading", BookMarked),
        ("highlights", Highlighter),
        ("archive", Archive),
        ("passwords", KeyRound),
        ("blocker", ShieldBan),
        ("blocked", ShieldBan),
        ("reader", BookOpen),
        ("error", TriangleAlert),
        ("welcome", Sparkles),
    ] {
        let page = format!("sc://{name}/");
        for (small, pixels) in [(false, 14), (true, 12)] {
            let icon = favicon_choice(&page, Some("icon"), Some("icon"), false, small);
            assert_eq!(
                icon,
                FaviconChoice {
                    kind: Glyph(glyph),
                    pixels
                },
                "{page}"
            );
            assert_eq!(icon.glyph_tone(), Some(GlyphTone::Muted));
            assert_eq!(icon.glyph_stroke_width(), Some(1.75));
        }
    }
}

#[test]
fn source_unknown_and_excluded_glyphs_follow_intended_precedence() {
    for page in [
        "sc://other/",
        "sc://vpn/",
        "sc://code/",
        "sc://constructor/",
        "sc://__proto__/",
    ] {
        assert_eq!(
            favicon_choice(page, Some("icon"), None, false, false).kind,
            Glyph(AppWindow)
        );
    }
    assert_eq!(
        favicon_choice("view-source:sc://newtab/", Some("icon"), None, false, true),
        FaviconChoice {
            kind: Glyph(CodeXml),
            pixels: 12
        }
    );
}

#[test]
fn original_host_prefix_is_ascii_case_sensitive_and_only_for_presentation() {
    assert_eq!(
        favicon_choice("sc://newtab-beta/", Some("icon"), None, false, false).kind,
        Glyph(House)
    );
    for page in [
        "sc://",
        "sc://é/",
        "SC://newtab/",
        " VIEW-SOURCE:https://example.test/",
    ] {
        assert_eq!(
            favicon_choice(page, Some("icon"), None, false, false).kind,
            FaviconKind::ProvidedImage
        );
    }
}

#[test]
fn missing_failed_and_changed_image_sizes_match_the_original() {
    for (small, glyph_size, image_size) in [(false, 14, 16), (true, 12, 12)] {
        for (address, failed) in [
            (None, None),
            (Some(""), Some("old")),
            (Some("icon"), Some("icon")),
        ] {
            let icon = favicon_choice(WEB, address, failed, false, small);
            assert_eq!(
                icon,
                FaviconChoice {
                    kind: Glyph(Globe),
                    pixels: glyph_size
                }
            );
            assert_eq!(icon.glyph_tone(), Some(GlyphTone::Faint));
            assert_eq!(icon.glyph_stroke_width(), Some(1.5));
        }
        for address in ["new", " "] {
            let icon = favicon_choice(WEB, Some(address), Some("old"), false, small);
            assert_eq!(
                icon,
                FaviconChoice {
                    kind: FaviconKind::ProvidedImage,
                    pixels: image_size
                }
            );
            assert_eq!(icon.glyph_tone(), None);
            assert_eq!(icon.glyph_stroke_width(), None);
        }
    }
}
