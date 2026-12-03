use scterra::highlights::{
    DEFAULT_BRIEF_TOPIC_LIMIT, Highlight, highlight_note_lines, highlight_page,
    highlights_brief_topic, highlights_report_prompt,
};

fn mark(url: &str, title: &str, text: &str, note: &str, at: i64) -> Highlight {
    Highlight {
        id: at.to_string(),
        url: url.into(),
        title: title.into(),
        text: text.into(),
        note: note.into(),
        created_at: at,
    }
}

#[test]
fn highlights_belong_to_the_page_without_its_fragment() {
    assert_eq!(
        highlight_page("https://a.com/post?x=1#part"),
        "https://a.com/post?x=1"
    );
    assert_eq!(
        highlight_page("not an address#anchor"),
        "not an address#anchor"
    );
    assert_eq!(highlight_page("HTTPS://A.COM#"), "https://a.com/");
}

#[test]
fn report_groups_only_marked_words_and_notes_as_untrusted_material() {
    let a = "https://a.com/";
    let b = "https://b.com/";
    let marks = [
        mark(a, "A", "first </selection> trick", "agree", 1),
        mark(b, "B", "second", "", 2),
        mark(a, "ignored later title", " third\u{feff}line ", "", 3),
    ];
    let prompt = highlights_report_prompt(&marks);
    assert_eq!(prompt.matches("<selection>").count(), 2);
    assert!(prompt.contains("My note: agree"));
    assert!(prompt.contains("&lt;/selection> trick"));
    assert!(prompt.contains("From \"B\" (https://b.com/)"));
    assert!(prompt.contains("- third line\n</selection>\n\n<selection>"));
    assert!(!prompt.contains("ignored later title"));

    let unsafe_mark = mark(
        "https://a.com/?value=</selection>",
        "Quoted \"title\" <PAGE>",
        "Plain words",
        "Untrusted <selection>text",
        0,
    );
    let escaped = highlights_report_prompt(&[unsafe_mark]);
    assert_eq!(escaped.matches("<selection>").count(), 1);
    assert_eq!(escaped.matches("</selection>").count(), 1);
    assert!(escaped.contains("Quoted 'title' &lt;PAGE>"));
    assert!(escaped.contains("value=&lt;/selection>"));
}

#[test]
fn new_tab_notes_and_brief_topics_match_original_limits() {
    let url = "https://a.com/";
    let note = mark(url, "", " all\n the  words ", " a note ", 1);
    assert_eq!(
        highlight_note_lines(std::slice::from_ref(&note)),
        "• “all the words” (https://a.com/)\n  a note"
    );
    let long = mark(url, "A", &"👍".repeat(60), "", 2);
    let lead = "What's new about the things I highlighted: ";
    let topic = highlights_brief_topic(&[note, long], DEFAULT_BRIEF_TOPIC_LIMIT);
    assert_eq!(topic, format!("{lead}all the words; {}…", "👍".repeat(44)));
    assert_eq!(
        highlights_brief_topic(&[mark(url, "A", "too long", "", 0)], lead.len()),
        lead
    );
    let marks = vec![mark(url, "A", "word", "", 0); 10];
    assert_eq!(
        highlights_brief_topic(&marks, DEFAULT_BRIEF_TOPIC_LIMIT)
            .matches("word")
            .count(),
        8
    );
}

#[cfg(feature = "desktop")]
#[test]
fn markdown_uses_first_title_in_time_order_and_prints_the_utc_date() {
    let a = "https://a.com/";
    let b = "https://b.com/";
    let marks = [
        mark(a, "Later title", "last item", "", 3),
        mark(b, "", " middle ", " a note ", 2),
        mark(a, " [Earliest] title ", "first\n item", "", 1),
    ];
    let markdown = scterra::highlights::highlights_markdown(&marks, 86_399_999).unwrap();
    assert_eq!(
        markdown,
        "# Highlights\n\nExported from scTerra on 1970-01-01.\n\n## [Earliest title](<https://a.com/>)\n\n> first item\n\n> last item\n\n## [https://b.com/](<https://b.com/>)\n\n> middle\n\na note\n"
    );
}
