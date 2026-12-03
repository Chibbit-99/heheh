use scterra::clear_data::{CLEAR_KINDS, CLEAR_RANGES, ClearKind, ClearRange, clear_since};

#[test]
fn cutoff_reaches_back_by_the_selected_elapsed_range() {
    let now = 1_000_000_000_000;
    assert_eq!(clear_since(ClearRange::Hour, now), now - 3_600_000);
    assert_eq!(clear_since(ClearRange::Day, now), now - 86_400_000);
    assert_eq!(clear_since(ClearRange::Week, now), now - 7 * 86_400_000);
    assert_eq!(clear_since(ClearRange::Month, now), now - 28 * 86_400_000);
    assert_eq!(clear_since(ClearRange::All, now), 0);
    assert_eq!(clear_since(ClearRange::Day, 0), -86_400_000);
    assert_eq!(clear_since(ClearRange::Day, i64::MIN), i64::MIN);
}

#[test]
fn clear_range_ids_and_labels_match_the_original_options_in_order() {
    assert_eq!(
        CLEAR_RANGES.map(ClearRange::id),
        ["hour", "day", "week", "month", "all"]
    );
    assert_eq!(
        CLEAR_RANGES.map(ClearRange::label),
        [
            "The last hour",
            "The last 24 hours",
            "The last 7 days",
            "The last 4 weeks",
            "All time"
        ]
    );
    for range in CLEAR_RANGES {
        assert_eq!(ClearRange::parse(range.id()), Some(range));
        assert_eq!(serde_json::to_value(range).unwrap(), range.id());
    }
    assert_eq!(ClearRange::parse("Hour"), None);
    assert_eq!(ClearRange::parse("year"), None);
    assert!(serde_json::from_str::<ClearRange>("null").is_err());
}

#[test]
fn clear_kind_options_keep_the_original_distinctions() {
    assert_eq!(
        CLEAR_KINDS.map(ClearKind::id),
        ["history", "downloads", "cookies", "cache"]
    );
    assert_eq!(
        CLEAR_KINDS.map(ClearKind::label),
        [
            "Browsing history",
            "Download list",
            "Cookies and site data",
            "Cached pictures and files"
        ]
    );
    for kind in CLEAR_KINDS {
        assert_eq!(ClearKind::parse(kind.id()), Some(kind));
        assert_eq!(serde_json::to_value(kind).unwrap(), kind.id());
    }
    assert_eq!(ClearKind::parse("passwords"), None);
    assert!(ClearKind::Downloads.hint().contains("The files stay"));
    assert!(ClearKind::Cookies.hint().contains("Extensions keep theirs"));
    assert!(ClearKind::Cache.hint().contains("All of it"));
    assert!(serde_json::from_str::<ClearKind>("1").is_err());
}
