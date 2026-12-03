#[path = "../src/desktop/reading_page.rs"]
mod reading_page;
use reading_page::{ReadingActionKind, ReadingFilter, parse_action, render, view_url};
use scterra::reading_list::ReadingItem;
use url::Url;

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
    assert!(html.contains("Open A &amp; &quot;B&quot; &lt;C&gt; &#39;D&#39;"));
    assert!(html.contains("action=open&amp;id=a-1&amp;show=unread"));
    assert!(html.contains("action=remove&amp;id=c"));
    assert!(html.contains("<span>Unavailable page</span>"));
    assert!(html.contains("<span>Invalid ID</span>"));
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
