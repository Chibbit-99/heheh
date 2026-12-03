use scterra::settings::{
    ZOOM_CHOICES, is_web_address, reply_style_prompt, sidebar_background, sleep_minutes,
};

#[test]
fn performance_mode_never_extends_sleep_time() {
    assert_eq!(sleep_minutes(false, 30), 30);
    assert_eq!(sleep_minutes(false, 0), 0);
    assert_eq!(sleep_minutes(true, 30), 5);
    assert_eq!(sleep_minutes(true, 0), 5);
    assert_eq!(sleep_minutes(true, 2), 2);
}

#[test]
fn original_shared_settings_helpers() {
    assert_eq!(
        ZOOM_CHOICES,
        [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200]
    );
    for address in [
        "https://example.com/path",
        "HTTP://example.com",
        "https://example.com/🚀",
    ] {
        assert!(is_web_address(address));
    }
    for address in [
        "example.com",
        "ftp://example.com",
        "https://",
        "https://example.com/has space",
        "https://example.com/\u{feff}",
        "https://[bad]",
    ] {
        assert!(!is_web_address(address));
    }
    assert!(!is_web_address(&format!(
        "https://example.com/{}",
        "🚀".repeat(1015)
    )));
    assert_eq!(reply_style_prompt("normal"), "");
    assert_eq!(reply_style_prompt("unknown"), "");
    assert_eq!(
        reply_style_prompt("concise"),
        "\n\nReply style: Keep replies short: lead with the answer, skip preamble and recaps, and use a few bullets at most unless asked for more."
    );
    assert_eq!(sidebar_background("default"), None);
    assert_eq!(
        sidebar_background("#c9a27a").as_deref(),
        Some("color-mix(in oklab, #c9a27a 18%, var(--color-bg))")
    );
}
