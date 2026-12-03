use scterra::blocked_page_view::blocked_page_view;

#[test]
fn shows_only_the_host_for_a_parseable_web_address() {
    let view = blocked_page_view(
        "https://WWW.BÜCHER.example:8443/path?query=fixture#fragment",
        Some("Take a minute"),
        "Focus session",
        Some(12),
    );
    assert_eq!(view.title, "Site blocked");
    assert_eq!(view.host_html, "www.xn--bcher-kva.example");
    assert_eq!(view.heading_html, "Take a minute");
    assert_eq!(view.reason_html, "Focus session");
    assert_eq!(view.countdown.as_deref(), Some("Wait 12 s…"));

    let view = blocked_page_view("http://[2001:db8::1]:8080/path", None, "", None);
    assert_eq!(view.host_html, "[2001:db8::1]");
}

#[test]
fn escapes_fallback_labels_without_creating_markup() {
    let view = blocked_page_view(
        "<not a URL> & \"fallback\"",
        Some("A <script> & 'heading'"),
        "Reason & \"explanation\" > note",
        None,
    );
    assert_eq!(
        view.host_html,
        "&lt;not a URL&gt; &amp; &quot;fallback&quot;"
    );
    assert_eq!(
        view.heading_html,
        "A &lt;script&gt; &amp; &#39;heading&#39;"
    );
    assert_eq!(
        view.reason_html,
        "Reason &amp; &quot;explanation&quot; &gt; note"
    );
}

#[test]
fn parseable_hostless_addresses_and_unavailable_headings_are_empty() {
    let view = blocked_page_view("file:///path/example", None, "", None);
    assert!(view.host_html.is_empty());
    assert!(view.heading_html.is_empty());
    assert!(view.reason_html.is_empty());
    assert_eq!(blocked_page_view("", None, "", None), view);
}

#[test]
fn only_positive_supplied_waits_have_a_passive_label() {
    assert_eq!(
        blocked_page_view("https://example.test", None, "", Some(1))
            .countdown
            .as_deref(),
        Some("Wait 1 s…")
    );
    assert_eq!(
        blocked_page_view("https://example.test", None, "", Some(0)).countdown,
        None
    );
    assert_eq!(
        blocked_page_view("https://example.test", None, "", None).countdown,
        None
    );
}
