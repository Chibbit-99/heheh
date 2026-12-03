use scterra::print::{
    DEFAULT_PRINT, PageRange, PrintChoice, PrinterChoice, is_print_choice, pages_in,
    parse_page_ranges, print_choice_from_value,
};
use serde_json::{Value, json, to_value};

fn range(from: u32, to: u32) -> PageRange {
    PageRange { from, to }
}

fn choice() -> Value {
    json!({
        "destination": "pdf",
        "pages": "",
        "copies": 1,
        "landscape": false,
        "color": true,
        "twoSided": false,
    })
}

#[test]
fn parses_lists_and_ranges_and_deduplicates_pages() {
    assert_eq!(parse_page_ranges("", 4), Some(vec![range(1, 4)]));
    assert_eq!(
        parse_page_ranges("1-2, 4", 4),
        Some(vec![range(1, 2), range(4, 4)])
    );
    let ranges = parse_page_ranges("3, 1-2, 2", 4).unwrap();
    assert_eq!(pages_in(&ranges).collect::<Vec<_>>(), [1, 2, 3]);

    assert_eq!(
        parse_page_ranges("\u{feff}\t01 \u{a0}-\u{2002} 03, 5 ", 7),
        Some(vec![range(1, 3), range(5, 5)])
    );
    assert_eq!(pages_in(&parse_page_ranges("", 0).unwrap()).next(), None);
}

#[test]
fn refuses_invalid_out_of_range_and_reversed_pages() {
    for text in [
        "5",
        "3-1",
        "0",
        "a",
        "+1",
        "1,,2",
        "1-2-3",
        "٤",
        "4294967296",
        "1\u{85}",
    ] {
        assert_eq!(parse_page_ranges(text, 4), None, "{text:?}");
    }
}

#[test]
fn validates_choices_and_preserves_original_wire_names() {
    assert!(is_print_choice(&choice()));
    let mut invalid = choice();
    invalid["copies"] = 0.into();
    assert!(!is_print_choice(&invalid));
    assert_eq!(
        to_value(PrintChoice::default()).unwrap(),
        to_value(DEFAULT_PRINT).unwrap()
    );
    assert_eq!(
        to_value(PrinterChoice {
            name: "example".into(),
            display_name: "Example Printer".into(),
            is_default: true
        })
        .unwrap(),
        json!({"name": "example", "displayName": "Example Printer", "isDefault": true})
    );

    let mut extended = choice();
    extended["copies"] = json!(99.0);
    extended["ignored"] = json!("extra fields were allowed");
    let parsed = print_choice_from_value(&extended).unwrap();
    assert_eq!(parsed.copies, 99);
    assert_eq!(to_value(parsed).unwrap()["twoSided"], false);
    assert!(to_value(DEFAULT_PRINT).unwrap().get("two_sided").is_none());
}

#[test]
fn verifies_option_limits_with_utf16_text_and_strict_json_types() {
    let mut candidate = choice();
    candidate["destination"] = "🖶".repeat(256).into();
    candidate["pages"] = "あ".repeat(200).into();
    assert!(is_print_choice(&candidate));
    candidate["pages"] = "あ".repeat(201).into();
    assert!(!is_print_choice(&candidate));
    candidate["pages"] = "".into();
    candidate["destination"] = "🖶".repeat(257).into();
    assert!(!is_print_choice(&candidate));

    for invalid in [json!(100), json!(1.5), json!("2"), json!(null)] {
        let mut candidate = choice();
        candidate["copies"] = invalid;
        assert!(!is_print_choice(&candidate));
    }
    let mut candidate = choice();
    candidate["twoSided"] = json!("false");
    assert!(!is_print_choice(&candidate));
    assert!(!is_print_choice(&json!(null)));
}

#[test]
fn coverage_is_lazy_and_merges_overlapping_edges_without_overflow() {
    let ranges = [range(2, u32::MAX), range(1, 3), range(u32::MAX, u32::MAX)];
    assert_eq!(pages_in(&ranges).take(4).collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert_eq!(
        pages_in(&[range(u32::MAX - 1, u32::MAX), range(u32::MAX, u32::MAX)]).collect::<Vec<_>>(),
        [u32::MAX - 1, u32::MAX]
    );
}
