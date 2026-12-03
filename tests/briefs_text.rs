use scterra::briefs_text::{
    DEFAULT_BRIEF_PREVIEW_UNITS, MAX_BRIEF_FOLLOW, brief_plain_text, brief_preview, brief_query,
    brief_title, clean_follow, speech_text,
};
#[test]
fn strips_original_asking_words() {
    assert_eq!(
        brief_query("Research the latest AI news."),
        "latest AI news"
    );
    assert_eq!(
        brief_title("find me what is new in Rust"),
        "What is new in Rust"
    );
    assert_eq!(brief_title("Latest AI News"), "Latest AI News");
    assert_eq!(
        brief_query(" \u{FEFF}Please could you search for about the   next release?! "),
        "next release"
    );
    assert_eq!(brief_query("  ?!  "), "?!");
    assert_eq!(brief_title("\u{FEFF}\t"), "");
}
#[test]
fn cleans_original_preview_and_unicode_separators() {
    let src = "- Short one about markets [1].\n## Next\n1. **Bold** move [2: \"quote\"]";
    assert_eq!(
        brief_preview(src, DEFAULT_BRIEF_PREVIEW_UNITS),
        "Short one about markets. Next Bold move"
    );
    assert_eq!(
        brief_preview(
            "## Intro\u{2028}- **Next**\u{FEFF}[1]\u{2029}---\u{0085}OK",
            240
        ),
        "Intro Next ---\u{0085}OK"
    );
    assert_eq!(
        brief_preview("actual [note] and [١]", 240),
        "actual [note] and [١]"
    );
}
#[test]
fn keeps_plain_bullets_but_not_speech() {
    assert_eq!(
        brief_plain_text("## Heading\n\n- **Bold** [1]\n+ [A link](https://test.example)\n\n\nEnd"),
        "Heading\n• Bold\n• A link\n\nEnd"
    );
    assert_eq!(
        speech_text("## Heading\n\n1. **Bold** [1]\n+ [A link](https://test.example)\n\n\nEnd"),
        "Heading.\nBold\nA link\n\n\nEnd"
    );
    assert_eq!(
        brief_plain_text(
            "## Heading\r\n* **Bold**  [1]\r\n> [A link](https://test.example)\n\n\nEnd"
        ),
        "Heading\r• Bold\r\n A link\n\nEnd"
    );
    assert_eq!(
        speech_text("## Heading\r\n1. **Bold**  [1]\r\n> [A link](https://test.example)\n\n\nEnd"),
        "Heading.\rBold\r\n A link\n\n\nEnd"
    );
}
#[test]
fn strips_citations_and_js_whitespace() {
    assert_eq!(
        clean_follow("\u{FEFF} One[1]line\t [2: quote]\r\n next\u{0085}part \u{FEFF}"),
        "One line next\u{0085}part"
    );
    assert_eq!(clean_follow(" \t[1]\n[2: quotation]"), "");
}
#[test]
fn limits_utf16_without_splitting_scalars() {
    assert_eq!(
        brief_title(&"a".repeat(61)),
        format!("A{}…", "a".repeat(56))
    );
    assert_eq!(brief_title("𐐨 and friends"), "𐐨 and friends");
    assert_eq!(brief_preview("a😀b", 2), "a");
    assert_eq!(brief_preview("a😀b", 3), "a😀");
    assert_eq!(brief_preview("readable", 0), "");
    assert_eq!(
        clean_follow(&format!("{}😀 tail", "a".repeat(119))),
        "a".repeat(119)
    );
    assert_eq!(
        clean_follow(&"😀".repeat(61)).encode_utf16().count(),
        MAX_BRIEF_FOLLOW
    );
}
#[test]
fn bounds_oversize_text() {
    assert_eq!(brief_query(&"x".repeat(501)).len(), 500);
    assert_eq!(brief_plain_text(&"x".repeat(40_001)).len(), 40_000);
    assert_eq!(speech_text(&"x".repeat(40_001)).len(), 40_000);
    assert_eq!(brief_preview(&"x".repeat(40_001), usize::MAX).len(), 40_000);
    assert_eq!(brief_plain_text(&"\n".repeat(100_000)), "");
}
