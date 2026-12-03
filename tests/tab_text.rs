use scterra::tab_text::{MAX_TAB_TEXT_UNITS, find_tab_text};
use scterra::tab_tools::tabs::{MAX_TAB_TEXT_QUERY, TabTextMatch};

#[test]
fn matches_first_phrase_and_counts_case_insensitively() {
    assert_eq!(
        find_tab_text(
            7,
            " Before \n Page terms,  PAGE TERMS, and Page Terms.\n  ",
            "  PAGE \t TERMS  "
        ),
        Some(TabTextMatch {
            id: 7,
            before: "Before ".into(),
            matched: "Page terms".into(),
            after: ", PAGE TERMS, and Page Terms.".into(),
            count: 3,
        })
    );
}

#[test]
fn honors_minimum_and_literal_source_whitespace() {
    assert!(find_tab_text(0, "Test One", "TE").is_none());
    assert!(find_tab_text(0, "anything", "\n\t\u{FEFF}").is_none());
    assert!(find_tab_text(0, "Hello\nworld", "hello world").is_none());
    assert!(find_tab_text(0, "😀x", "😀").is_none());
    assert_eq!(find_tab_text(0, "😀x", "😀x").unwrap().matched, "😀x");
}

#[test]
fn counts_nonoverlapping_matches_up_to_ninety_nine() {
    let hit = find_tab_text(0, "banana banana", "ana").unwrap();
    assert_eq!(
        (&*hit.before, &*hit.matched, &*hit.after, hit.count),
        ("b", "ana", "na banana", 2)
    );
    assert_eq!(
        find_tab_text(0, &"test ".repeat(140), "test")
            .unwrap()
            .count,
        99
    );
}

#[test]
fn limits_snippet_context_without_splitting_unicode() {
    let left = "😀".repeat(30);
    let right = "😀".repeat(37);
    let hit = find_tab_text(0, &format!("{left} Alpha{right}"), "alpha").unwrap();
    assert_eq!(hit.before, format!("…{} ", "😀".repeat(23)));
    assert_eq!(hit.matched, "Alpha");
    assert_eq!(hit.after, format!("{}…", "😀".repeat(36)));
}

#[test]
fn maps_case_expansions_back_to_the_original_text() {
    let hit = find_tab_text(0, "İ: alpha", "ALPHA").unwrap();
    assert_eq!(
        (&*hit.before, &*hit.matched, &*hit.after),
        ("İ: ", "alpha", "")
    );
    let hit = find_tab_text(0, "Read İSTANBUL now", "İstanbul").unwrap();
    assert_eq!(hit.matched, "İSTANBUL");
    assert_eq!(hit.after, " now");
}

#[test]
fn bounds_normalized_query_and_caller_text() {
    let needle = "a".repeat(MAX_TAB_TEXT_QUERY);
    let hit = find_tab_text(0, &needle, &format!("{needle}z")).unwrap();
    assert_eq!(hit.matched, needle);
    assert!(
        find_tab_text(
            0,
            &format!("{} outside", "x".repeat(MAX_TAB_TEXT_UNITS)),
            "outside"
        )
        .is_none()
    );
    let edge = format!("{}end further text", "x".repeat(MAX_TAB_TEXT_UNITS - 3));
    assert_eq!(find_tab_text(0, &edge, "end").unwrap().after, "…");
}
