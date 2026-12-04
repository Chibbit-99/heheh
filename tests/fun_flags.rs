use scterra::fun_flags::{
    ACCENT_CHROMA, AccentMode, DAY_REFRESH, DISCO_REFRESH, accent_mode, daylight_hue, disco_hue,
    hue_at,
};
use std::time::Duration;

#[test]
fn retains_daylight_anchors_and_literal_interpolation_direction() {
    for (hour, hue) in [
        (0.0, 265),
        (6.0, 320),
        (8.0, 30),
        (12.0, 200),
        (17.0, 60),
        (20.0, 300),
        (3.0, 293),
        (7.0, 175),
        (10.0, 115),
        (14.5, 130),
        (18.5, 180),
        (22.0, 283),
    ] {
        assert_eq!(hue_at(hour), Some(hue));
    }
    assert_eq!(daylight_hue(23, 59), Some(265));
    assert_eq!(daylight_hue(14, 30), Some(130));
    assert_eq!(daylight_hue(24, 0), None);
    assert_eq!(daylight_hue(11, 60), None);
    assert_eq!(hue_at(f64::NAN), None);
    assert_eq!(hue_at(-1.0), None);
}

#[test]
fn disco_turns_from_wall_time_and_preserves_the_original_rounding() {
    for (ms, hue) in [
        (0, 0),
        (30_000, 90),
        (60_000, 180),
        (90_000, 270),
        (119_999, 360),
        (120_000, 0),
        (150_000, 90),
        (240_000, 0),
    ] {
        assert_eq!(disco_hue(ms), hue);
    }
    assert_eq!(DISCO_REFRESH, Duration::from_secs(1));
    assert_eq!(DAY_REFRESH, Duration::from_secs(600));
    assert_eq!(AccentMode::Disco.refresh_interval(), DISCO_REFRESH);
    assert_eq!(AccentMode::Daylight.refresh_interval(), DAY_REFRESH);
    assert_eq!(ACCENT_CHROMA, 0.15);
}

#[test]
fn honors_disco_precedence_and_reduced_motion() {
    assert_eq!(accent_mode(&[], false), None);
    assert_eq!(accent_mode(&["neon-address-bar"], false), None);
    assert_eq!(
        accent_mode(&["day-cycle"], false),
        Some(AccentMode::Daylight)
    );
    assert_eq!(
        accent_mode(&["day-cycle"], true),
        Some(AccentMode::Daylight)
    );
    assert_eq!(
        accent_mode(&["day-cycle", "disco-accent"], false),
        Some(AccentMode::Disco)
    );
    assert_eq!(accent_mode(&["disco-accent"], true), None);
    assert_eq!(accent_mode(&["disco-accent", "day-cycle"], true), None);
}

#[test]
fn sanitizes_flag_ids_and_generates_dom_accent_and_clack_scripts() {
    use scterra::fun_flags::{
        FUN_FLAGS_CSS, apply_fun_flags_script, clack_script, root_flag_attributes, valid_flag_id,
    };

    assert!(valid_flag_id("retro-screen"));
    assert!(!valid_flag_id(""));
    assert!(!valid_flag_id("UPPER"));
    assert!(!valid_flag_id("bad\"onclick"));
    assert_eq!(
        root_flag_attributes(["retro-screen", "bad\"x", "day-cycle", "retro-screen"]),
        ["data-flag-retro-screen", "data-flag-day-cycle"]
    );
    let script = apply_fun_flags_script(&["retro-screen", "bad\"x", "day-cycle"]);
    assert!(script.contains(r#"["retro-screen","day-cycle"]"#));
    assert!(!script.contains("bad"));
    assert!(script.contains("--sc-chroma"));
    assert!(FUN_FLAGS_CSS.contains("html[data-flag-retro-screen]"));
    assert!(clack_script().contains("data-flag-clicky-keys"));
    assert!(clack_script().contains("1800"));
}
