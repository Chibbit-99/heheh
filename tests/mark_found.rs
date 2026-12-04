use scterra::mark_found::{
    FoundItem, HIGHLIGHT_NAME, MAX_RANGES, SHOWN_FOR, TextRange, mark_found,
};
use std::time::Duration;

fn range(node_index: usize, start: usize, end: usize) -> TextRange {
    TextRange {
        node_index,
        utf16: start..end,
    }
}

#[test]
fn picks_the_first_item_with_every_word_and_ignores_empty_terms() {
    assert_eq!(
        mark_found(
            &[
                &["Cat alone"],
                &["CAT", " is ", "Swift"],
                &["the cat is swift"]
            ],
            &["swift", "", "cAt"],
        ),
        Some(FoundItem {
            item_index: 1,
            ranges: vec![range(0, 0, 3), range(2, 0, 5)],
        })
    );
    assert_eq!(mark_found(&[&["one two"]], &["one", "absent"]), None);
    assert_eq!(mark_found(&[&["anything"]], &["", ""]), None);
    assert_eq!(mark_found(&[], &["anything"]), None);
}

#[test]
fn can_select_by_a_cross_node_term_without_creating_a_cross_node_range() {
    assert_eq!(
        mark_found(&[&["Sc", "Terra"], &["ScTerra"]], &["scTerra"]),
        Some(FoundItem {
            item_index: 0,
            ranges: Vec::new()
        })
    );
}

#[test]
fn consumes_matches_in_node_and_query_order_and_skips_overlapping_occurrences() {
    let item = mark_found(&[&["anana", "ananas"]], &["ana", "na", "ana"]).unwrap();
    assert_eq!(
        item.ranges,
        [
            range(0, 0, 3),
            range(0, 1, 3),
            range(0, 3, 5),
            range(0, 0, 3),
            range(1, 0, 3),
            range(1, 1, 3),
            range(1, 3, 5),
            range(1, 0, 3),
        ]
    );
}

#[test]
fn maps_unicode_to_the_original_utf16_offsets_after_case_expansion() {
    let item = mark_found(&[&["🚀İ Bob ΟΣ 日本語"]], &["i", "bob", "ος", "日本"]).unwrap();
    assert_eq!(
        item.ranges,
        [
            range(0, 2, 3),
            range(0, 4, 7),
            range(0, 8, 10),
            range(0, 11, 13)
        ]
    );
    assert_eq!(
        mark_found(&[&["İB"]], &["\u{0307}b"]).unwrap().ranges,
        [range(0, 0, 2)]
    );
}

#[test]
fn limits_marks_across_nodes_and_keeps_the_original_name_and_duration() {
    let first = "x".repeat(199);
    let item = mark_found(&[&[&first, "xxxx", "x"]], &["x"]).unwrap();
    assert_eq!(item.ranges.len(), MAX_RANGES);
    assert_eq!(item.ranges.first(), Some(&range(0, 0, 1)));
    assert_eq!(item.ranges.last(), Some(&range(1, 0, 1)));
    assert_eq!(HIGHLIGHT_NAME, "sc-found");
    assert_eq!(SHOWN_FOR, Duration::from_secs(4));
}

#[test]
fn generates_safe_custom_highlight_script_and_css_rule() {
    use scterra::mark_found::{MARK_FOUND_CSS, mark_found_script, split_find_words};

    assert_eq!(
        split_find_words("  cardamom   rhubarb\t"),
        ["cardamom", "rhubarb"]
    );
    assert_eq!(mark_found_script("[data-turn]", &[]), None);
    assert_eq!(mark_found_script("   ", &["word"]), None);
    let script = mark_found_script("[data-turn], [data-search-item]", &["cardamom", ""]).unwrap();
    assert!(script.contains("\"sc-found\""));
    assert!(script.contains("4000"));
    assert!(script.contains("200"));
    assert!(script.contains("url.searchParams.delete('find')"));
    assert!(MARK_FOUND_CSS.contains("::highlight(sc-found)"));
}
