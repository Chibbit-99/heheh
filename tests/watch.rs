use scterra::watch::{
    MAX_WATCH_HISTORY, MAX_WATCH_TEXT, TargetDirection, WATCH_INTERVALS, WatchDiff, WatchInterval,
    WatchPoint, WatchTarget, WordChange, WordChangeKind, add_watch_point, diff_watch_text,
    interval_label, is_watch_interval, is_watch_target, meets_target, normalise_watch_text,
    watch_number, watch_summary_message, word_changes,
};

#[test]
fn ignores_spacing_and_blank_lines() {
    assert_eq!(
        normalise_watch_text("  Price:   $10 \n\n\t In stock  \r\n"),
        "Price: $10\nIn stock"
    );
    assert_eq!(
        normalise_watch_text(" a\u{feff}b \n \u{85}   c \n"),
        "a b\n\u{85} c"
    );
    assert_eq!(
        normalise_watch_text(&format!("{}😀", "x".repeat(MAX_WATCH_TEXT - 1))),
        "x".repeat(MAX_WATCH_TEXT - 1)
    );
    assert_eq!(
        normalise_watch_text(&"😀".repeat(MAX_WATCH_TEXT))
            .encode_utf16()
            .count(),
        MAX_WATCH_TEXT
    );
}

#[test]
fn reports_lines_that_came_and_went() {
    assert_eq!(
        diff_watch_text("Price: $10\nIn stock", "Price: $8\nIn stock"),
        WatchDiff {
            added: vec!["Price: $8".into()],
            removed: vec!["Price: $10".into()]
        }
    );
}

#[test]
fn ignores_reordering_and_counts_repeated_lines() {
    assert_eq!(diff_watch_text("a\nb\nc", "c\na\nb"), WatchDiff::default());
    assert_eq!(
        diff_watch_text("Sold out\nSold out", "Sold out"),
        WatchDiff {
            added: vec![],
            removed: vec!["Sold out".into()]
        }
    );
}

#[test]
fn handles_empty_text_and_caps_line_output() {
    assert_eq!(diff_watch_text("", "New").added, ["New"]);
    assert_eq!(diff_watch_text("Old", "").removed, ["Old"]);
    let many = "New\n".repeat(45);
    assert_eq!(diff_watch_text("", &many).added, vec!["New"; 40]);
}

#[test]
fn names_only_supported_intervals() {
    assert_eq!(
        WATCH_INTERVALS.map(interval_label),
        [
            "Every 15 minutes",
            "Every hour",
            "Every 6 hours",
            "Every day"
        ]
    );
    assert_eq!(WatchInterval::from_minutes(60), Some(WatchInterval::Hourly));
    assert!(!is_watch_interval(120));
}

#[test]
fn reads_prices_in_reference_and_edge_formats() {
    for (text, expected) in [
        ("Price: $1,299.00", Some(1299.0)),
        ("1.299,50 €", Some(1299.5)),
        ("AU$45", Some(45.0)),
        ("12,5 kg", Some(12.5)),
        ("1,299", Some(1299.0)),
        ("3 left in stock", Some(3.0)),
        ("Sold out", None),
        ("€ -1\u{a0}299,50", Some(-1299.5)),
        ("1.299.000", Some(1_299_000.0)),
        ("--2.50. replacement 5", Some(-2.5)),
        ("🪙7...", Some(7.0)),
        ("٥７", None),
    ] {
        assert_eq!(watch_number(text), expected, "{text}");
    }
    assert_eq!(watch_number(&"9".repeat(500)), None);
}

#[test]
fn compares_strict_thresholds_and_checks_target_value() {
    let below = WatchTarget {
        direction: TargetDirection::Below,
        value: 100.0,
    };
    let above = WatchTarget {
        direction: TargetDirection::Above,
        value: 100.0,
    };
    assert!(meets_target(99.0, below));
    assert!(!meets_target(100.0, below));
    assert!(meets_target(101.0, above));
    assert!(!meets_target(100.0, above));
    assert!(is_watch_target(above));
    assert!(!is_watch_target(WatchTarget {
        value: f64::INFINITY,
        ..above
    }));
    assert!(!is_watch_target(WatchTarget {
        value: -1e12,
        ..above
    }));
}

#[test]
fn keeps_bounded_history_on_change_or_day_boundary() {
    assert_eq!(add_watch_point(None, None, 0), None);
    let first = WatchPoint { at: 0, value: 8.0 };
    let history = add_watch_point(None, Some(8.0), 0);
    assert_eq!(history.as_deref(), Some(&[first][..]));
    let history = add_watch_point(history, Some(8.0), 86_399_999);
    assert_eq!(history.as_deref(), Some(&[first][..]));
    let mut history = add_watch_point(history, Some(8.0), 86_400_000);
    assert_eq!(history.as_ref().unwrap().len(), 2);
    for i in 0..100 {
        history = add_watch_point(history, Some(i as f64), 86_400_001 + i);
    }
    let history = history.unwrap();
    assert_eq!(history.len(), MAX_WATCH_HISTORY);
    assert_eq!(history.first().unwrap().value, 10.0);
    assert_eq!(history.last().unwrap().value, 99.0);
}

#[test]
fn preserves_word_order_and_spacing_with_bounded_lcs() {
    use WordChangeKind::{Added, Removed, Same};
    let change = |text: &str, kind| WordChange {
        text: text.into(),
        kind,
    };
    assert_eq!(
        word_changes("   List price is 95 today", "List price is 80  today"),
        Some(vec![
            change("List price is ", Same),
            change("95 ", Removed),
            change("80  ", Added),
            change("today", Same)
        ])
    );
    assert_eq!(
        word_changes("shared unrelated words", "shared other words now different"),
        Some(vec![
            change("shared ", Same),
            change("unrelated ", Removed),
            change("other ", Added),
            change("words ", Same),
            change("now different", Added),
        ])
    );
    assert_eq!(word_changes("apples and pears", "oranges"), None);
    assert_eq!(word_changes("    ", "new"), None);
    assert_eq!(word_changes(&"x ".repeat(301), "x"), None);
}

#[test]
fn formats_summary_material_with_limits() {
    assert_eq!(
        watch_summary_message("Example", &["New".into()], &[]),
        "Page: Example\n\nRemoved:\n(none)\n\nAdded:\n- New"
    );
    let long = "a".repeat(330);
    let result = watch_summary_message(&"t".repeat(201), &vec![long; 31], &[]);
    assert!(result.starts_with(&format!("Page: {}\n", "t".repeat(200))));
    assert_eq!(
        result.lines().filter(|line| line.starts_with("- ")).count(),
        30
    );
    assert_eq!(result.lines().last().unwrap().len(), 302);
}
