#[path = "../src/desktop/reading_page.rs"]
mod reading_page;
use jiff::tz::TimeZone;
use reading_page::{
    ReadingActionKind, ReadingFilter, detail_line, parse_action, quick_minutes, view_url,
};
use scterra::reading_list::ReadingItem;
use url::Url;

fn render(items: &[ReadingItem], filter: ReadingFilter) -> String {
    reading_page::render(items, filter, 10, &TimeZone::UTC)
}

fn item(id: &str, url: &str, title: &str, read_at: Option<i64>) -> ReadingItem {
    ReadingItem {
        id: id.into(),
        url: url.into(),
        title: title.into(),
        added_at: 1,
        read_at,
        summary: None,
        minutes: None,
        progress: None,
    }
}
#[test]
fn empty_list_and_filters() {
    assert!(render(&[], ReadingFilter::Unread).contains("Nothing saved yet"));
    let rows = [
        item("a", "https://example.com", "First", None),
        item("b", "https://example.net", "Second", Some(1)),
    ];
    let unread = render(&rows, ReadingFilter::Unread);
    assert!(unread.contains("Unread 1"));
    assert!(!unread.contains("Second"));
    let all = render(&rows, ReadingFilter::All);
    assert!(all.contains("All 2"));
    assert!(all.find("First").unwrap() < all.find("Second").unwrap());
    assert!(all.contains("mark-unread&amp;id=b&amp;show=all"));
    assert!(render(&rows[1..], ReadingFilter::Unread).contains("All read"));
    for f in [ReadingFilter::Unread, ReadingFilter::All] {
        assert_eq!(
            ReadingFilter::from_view(&Url::parse(view_url(f)).unwrap()),
            Some(f)
        );
    }
}
#[test]
fn shows_plain_text_and_only_id_bound_controls() {
    let rows = [
        item(
            "a-1",
            "https://www.example.com/?x=y&z=2",
            "A & \"B\" <C> 'D'",
            None,
        ),
        item("b", "https://person:secret@example.net/", "", None),
        item("b&show=all", "https://example.net/", "Invalid ID", None),
        item("c", "file:///home/demo/private", "Local file", None),
    ];
    let html = render(&rows, ReadingFilter::Unread);
    assert!(html.contains(">A &amp; &quot;B&quot; &lt;C&gt; &#39;D&#39;</button>"));
    assert!(html.contains("action=open&amp;id=a-1&amp;show=unread"));
    assert!(html.contains("action=remove&amp;id=c"));
    assert!(html.contains(">Unavailable page</span>"));
    assert!(html.contains(">Invalid ID</span>"));
    assert!(
        !html.contains("file://") && !html.contains("secret") && !html.contains("href=\"https://")
    );
    assert_eq!(html.matches("action=open").count(), 1);
}
#[test]
fn strict_routes_only() {
    for (label, kind) in [
        ("open", ReadingActionKind::Open),
        ("mark-read", ReadingActionKind::MarkRead),
        ("mark-unread", ReadingActionKind::MarkUnread),
        ("remove", ReadingActionKind::Remove),
    ] {
        let url = Url::parse(&format!(
            "sc://reading/change?action={label}&id=a-1&show=all"
        ))
        .unwrap();
        let action = parse_action(&url).unwrap();
        assert_eq!(action.kind, kind);
        assert_eq!(action.id, "a-1");
        assert_eq!(action.filter, ReadingFilter::All);
    }
    for s in [
        "https://reading/change?action=open&id=a&show=all",
        "sc://bookmarks/change?action=open&id=a&show=all",
        "sc://reading/change?action=save&id=a&show=all",
        "sc://reading/change?action=open&id=a",
        "sc://reading/change?action=open&id=a&show=all&url=https://example.com",
        "sc://reading/change?action=open&id=a&id=b&show=all",
        "sc://reading/change?action=open&id=a%0A&show=all",
        "sc://reading/change?action=open&id=a&show=all#fragment",
    ] {
        assert!(parse_action(&Url::parse(s).unwrap()).is_none(), "{s}");
    }
    assert!(
        ReadingFilter::from_view(&Url::parse("sc://reading/?show=all&show=unread").unwrap())
            .is_none()
    );
}
#[test]
fn rows_say_how_far_and_how_long_as_the_original() {
    let mut started = item("a", "https://www.example.com/long", "Long read", None);
    started.added_at = 1_796_256_000_000; // 2026-12-03
    started.minutes = Some(12.0);
    started.progress = Some(0.5);
    assert_eq!(
        detail_line(&started, &TimeZone::UTC),
        "example.com · 50% read, about 6 min left · Saved Dec 3"
    );
    let mut fresh = started.clone();
    fresh.progress = None;
    assert_eq!(
        detail_line(&fresh, &TimeZone::UTC),
        "example.com · 12 min read · Saved Dec 3"
    );
    let html = render(&[started.clone()], ReadingFilter::Unread);
    assert!(html.contains(r#"role="progressbar" aria-label="Read so far" aria-valuenow="50""#));
    assert!(html.contains("Read something in"));
    assert!(html.contains(r#"<option value="10" selected>10 min</option>"#));
    assert!(html.contains("Long read, 6 min left"));
    // No reading times, no quick pick; no summary, no Summary button.
    let plain = render(
        &[item("b", "https://example.net", "Plain", None)],
        ReadingFilter::Unread,
    );
    assert!(!plain.contains("Read something in") && !plain.contains("Summary"));
    let mut summarised = item("c", "https://example.org", "Summed", None);
    summarised.summary = Some("First point.\n\nSecond <b>point</b>.".into());
    let html = render(&[summarised], ReadingFilter::Unread);
    assert!(html.contains(r#"data-open-label="Hide summary""#));
    assert!(html.contains("<p class=\"whitespace-pre-line\">Second &lt;b&gt;point&lt;/b&gt;.</p>"));
    assert!(
        html.contains(r#"aria-pressed="false""#) && html.contains(r#"aria-label="Mark as read""#)
    );
}
#[test]
fn minutes_come_only_from_the_choices() {
    for (address, minutes) in [
        ("sc://reading/?minutes=30", 30),
        ("sc://reading/?show=all&minutes=5", 5),
        ("sc://reading/?minutes=7", 10),
        ("sc://reading/", 10),
    ] {
        assert_eq!(
            quick_minutes(&Url::parse(address).unwrap()),
            minutes,
            "{address}"
        );
    }
    assert_eq!(
        ReadingFilter::from_view(&Url::parse("sc://reading/?show=all&minutes=15").unwrap()),
        Some(ReadingFilter::All)
    );
    assert!(ReadingFilter::from_view(&Url::parse("sc://reading/?minutes=7").unwrap()).is_none());
}
