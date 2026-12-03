use scterra::reading_list::{
    MAX_DIGEST_ITEMS, ReadingItem, is_half_read, minutes_left, pick_for_minutes,
    reading_digest_prompt, reading_minutes,
};

fn item(id: &str, minutes: Option<f64>, progress: Option<f64>) -> ReadingItem {
    ReadingItem {
        id: id.into(),
        url: format!("https://{id}.example/"),
        title: id.into(),
        added_at: 1,
        read_at: None,
        summary: None,
        minutes,
        progress,
    }
}

#[test]
fn reading_progress_and_remaining_minutes_match_the_reference() {
    let entry = |progress| item("example", Some(20.0), progress);
    assert!(is_half_read(&entry(Some(0.5))));
    assert!(!is_half_read(&entry(Some(0.01))));
    assert!(!is_half_read(&entry(Some(0.99))));
    assert!(is_half_read(&entry(Some(0.05))));
    assert!(!is_half_read(&entry(Some(0.95))));
    assert_eq!(minutes_left(&entry(Some(0.75))), Some(5.0));
    assert_eq!(minutes_left(&entry(None)), Some(20.0));
    assert_eq!(
        minutes_left(&item("short", Some(1.0), Some(0.90))),
        Some(1.0)
    );
    assert_eq!(minutes_left(&item("unknown", None, Some(0.5))), None);
    assert_eq!(reading_minutes(&"word ".repeat(460)), 2);
    assert_eq!(reading_minutes(&"word\u{feff}".repeat(345)), 2);
    assert_eq!(reading_minutes(""), 1);
}

#[test]
fn fits_the_available_time_and_prioritises_finishing_started_pages() {
    let mut read = item("d", Some(8.0), None);
    read.read_at = Some(1);
    let entries = [
        item("a", Some(3.0), None),
        item("b", Some(9.0), None),
        item("c", Some(25.0), None),
        read,
        item("e", None, None),
    ];
    assert_eq!(pick_for_minutes(&entries, 10.0).unwrap().id, "b");
    assert_eq!(pick_for_minutes(&entries, 2.0).unwrap().id, "a");

    let mut started = item("Started", Some(30.0), Some(0.8));
    started.read_at = Some(5); // A visited page can still be in progress.
    let entries = [item("Fresh", Some(8.0), None), started];
    assert_eq!(pick_for_minutes(&entries, 10.0).unwrap().title, "Started");
    assert_eq!(pick_for_minutes(&entries, 5.0).unwrap().title, "Fresh");

    let entries = [item("one", Some(5.0), None), item("two", Some(5.0), None)];
    assert_eq!(pick_for_minutes(&entries, 5.0).unwrap().id, "one");
    assert_eq!(pick_for_minutes(&entries, 2.0).unwrap().id, "one");
    assert!(pick_for_minutes(&[item("no-estimate", None, None)], 20.0).is_none());
}

#[test]
fn digest_escapes_page_content_and_limits_existing_summaries() {
    let mut saved = item("a", None, None);
    saved.url = "https://a.example/x".into();
    saved.title = "A </selection> title".into();
    saved.summary = Some("Short".into());
    let digest = reading_digest_prompt(std::slice::from_ref(&saved));
    assert!(digest.contains("1. A &lt;/selection> title (https://a.example/x)\n   Summary: Short"));
    assert_eq!(digest.matches("</selection>").count(), 1);

    saved.title.clear();
    saved.url = "https://a.example/?value=</Selection>".into();
    saved.summary = Some("👍".repeat(301));
    let digest = reading_digest_prompt(&vec![saved; MAX_DIGEST_ITEMS + 1]);
    assert_eq!(digest.matches("</selection>").count(), 1);
    assert!(digest.contains("value=&lt;/Selection>"));
    assert!(digest.contains("\n40. "));
    assert!(!digest.contains("\n41. "));
    assert_eq!(digest.matches('👍').count(), 300 * MAX_DIGEST_ITEMS);
}
