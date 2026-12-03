use scterra::color_picker::{Arrow, ColorPicker, Hsv, PRESETS, Rect, hex_to_hsv, hsv_to_hex};

#[test]
fn primary_colors_wrap_and_achromatic_values_use_zero_hue() {
    for (color, expected) in [
        ("#ff0000", (0.0, 1.0, 1.0)),
        ("#00FF00", (120.0, 1.0, 1.0)),
        ("#0000ff", (240.0, 1.0, 1.0)),
        ("#ffffff", (0.0, 0.0, 1.0)),
        ("#000000", (0.0, 0.0, 0.0)),
    ] {
        let hsv = hex_to_hsv(color).unwrap();
        assert_eq!((hsv.hue(), hsv.saturation(), hsv.brightness()), expected);
        assert_eq!(hsv_to_hex(hsv), color.to_ascii_lowercase());
    }
    assert_eq!(hsv_to_hex(Hsv::new(360.0, 1.0, 1.0).unwrap()), "#ff0000");
    assert_eq!(hsv_to_hex(Hsv::new(15.0, 0.0, 0.5).unwrap()), "#808080");
}

#[test]
fn presets_keep_the_original_order_and_roundtrip() {
    assert_eq!(
        PRESETS,
        [
            "#111827", "#1f2937", "#334155", "#0f3d3e", "#3b1f47", "#7c2d12", "#e5e7eb", "#f5efe6"
        ]
    );
    let mut picker = ColorPicker::new("#000000").unwrap();
    for (index, color) in PRESETS.into_iter().enumerate() {
        assert_eq!(hsv_to_hex(hex_to_hsv(color).unwrap()), color);
        picker.type_hex("#12");
        assert_eq!(picker.choose_preset(index), Some(color));
        assert_eq!(picker.text(), color);
    }
    assert!(picker.choose_preset(PRESETS.len()).is_none());
}

#[test]
fn partial_hex_is_only_a_draft_and_blur_restores_the_committed_value() {
    let mut picker = ColorPicker::new("#111827").unwrap();
    assert_eq!(picker.type_hex(" #B123EF "), Some("#b123ef"));
    assert_eq!(picker.text(), "#B123EF");
    assert_eq!(picker.type_hex("#B12"), None);
    assert_eq!(picker.color(), "#b123ef");
    assert_eq!(picker.text(), "#B12");
    picker.blur();
    assert_eq!(picker.text(), "#b123ef");
    assert_eq!(picker.type_hex("\u{feff} #0000FF \u{a0}"), Some("#0000ff"));
}

#[test]
fn square_and_keyboard_clamp_values_without_losing_hue() {
    let mut picker = ColorPicker::new("#000000").unwrap();
    assert_eq!(picker.set_hue(240.0), Some("#000000"));
    let rect = Rect {
        left: 10.0,
        top: 20.0,
        width: 20.0,
        height: 40.0,
    };
    assert_eq!(picker.pick_point(0.0, 0.0, rect), Some("#ffffff"));
    assert_eq!(picker.pick_point(40.0, 0.0, rect), Some("#0000ff"));
    assert_eq!(picker.step(Arrow::Up), "#0000ff");
    assert_eq!(picker.step(Arrow::Right), "#0000ff");
    assert_eq!(picker.step(Arrow::Down), "#0000fa");
    assert_eq!(picker.step(Arrow::Left), "#0505fa");
    assert_eq!(picker.pick_point(40.0, 100.0, rect), Some("#000000"));
    assert_eq!(picker.hsv().hue(), 240.0);
    assert_eq!(picker.step(Arrow::Up), "#000005");
}

#[test]
fn rejects_invalid_values_and_non_finite_controls() {
    for hex in [
        "#fff",
        "abc123",
        "#f_1200",
        "#é1234",
        "#12345678",
        " #123456",
    ] {
        assert!(hex_to_hsv(hex).is_none(), "{hex}");
    }
    assert!(Hsv::new(361.0, 0.0, 0.0).is_none());
    assert!(Hsv::new(0.0, f64::NAN, 0.0).is_none());
    assert!(Hsv::new(0.0, 0.0, -0.01).is_none());
    let mut picker = ColorPicker::new("#123456").unwrap();
    let original = picker.clone();
    assert!(picker.set_hue(f64::INFINITY).is_none());
    let rect = Rect {
        left: 0.0,
        top: 0.0,
        width: 0.0,
        height: 1.0,
    };
    assert!(picker.pick_point(10.0, 10.0, rect).is_none());
    assert_eq!(picker, original);
}
