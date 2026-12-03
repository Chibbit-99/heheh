use scterra::missing_page::{MAX_MISSING_ADDRESS_UNITS, MissingReason, render_missing_page};

#[test]
fn preserves_distinct_headings_copy_and_recovery_actions() {
    let missing = render_missing_page(MissingReason::Address("sc://not-found/"));
    let expired = render_missing_page(MissingReason::ExpiredReader);
    assert_eq!(missing.title, "There’s no page here");
    assert!(missing.fragment.contains("<h1>There’s no page here</h1>"));
    assert!(
        missing
            .fragment
            .contains("Its own pages are listed in the sidebar of Settings.")
    );
    assert!(
        missing
            .fragment
            .contains("<p id=\"address\">sc://not-found</p>")
    );
    assert_eq!(expired.title, "This article has gone");
    assert!(expired.fragment.contains("<h1>This article has gone</h1>"));
    assert!(
        expired
            .fragment
            .contains("Reader view keeps an article only while its tab is open.")
    );
    assert!(!expired.fragment.contains("id=\"address\""));
    for page in [missing, expired] {
        assert!(page.fragment.contains(r#"href="sc://newtab/">New tab</a>"#));
        assert!(
            page.fragment
                .contains(r#"href="sc://settings/">Settings</a>"#)
        );
        assert_eq!(page.fragment.matches("href=").count(), 2);
        assert!(!page.fragment.contains("<script"));
        assert!(page.css.contains(".missing-page #address"));
    }
}

#[test]
fn displays_the_address_as_escaped_text_never_as_a_link() {
    let page = render_missing_page(MissingReason::Address(
        "sc://unknown/?q=<tag>&sample=\"A'\"/",
    ));
    assert!(page.fragment.contains(
        r#"<p id="address">sc://unknown/?q=&lt;tag&gt;&amp;sample=&quot;A&#39;&quot;</p>"#
    ));
    assert!(!page.fragment.contains("<tag>"));
    assert!(!page.fragment.contains(r#"href="sc://unknown"#));
}

#[test]
fn removes_only_the_last_slash_and_keeps_unicode() {
    let page = render_missing_page(MissingReason::Address("sc://unknown/日本語//"));
    assert!(
        page.fragment
            .contains(r#"<p id="address">sc://unknown/日本語/</p>"#)
    );
}

#[test]
fn limits_address_display_without_splitting_a_scalar() {
    let text = format!("{}😀tail", "x".repeat(MAX_MISSING_ADDRESS_UNITS - 1));
    let page = render_missing_page(MissingReason::Address(&text));
    assert!(page.fragment.contains(&format!(
        "{}…</p>",
        "x".repeat(MAX_MISSING_ADDRESS_UNITS - 1)
    )));
    assert!(!page.fragment.contains("😀"));
    assert!(!page.fragment.contains("tail"));
}
