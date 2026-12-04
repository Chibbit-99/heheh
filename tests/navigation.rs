use scterra::navigation::{
    NEW_TAB, SEARCH_ENGINES, app_scheme, describe_load_error, display_address, error_page,
    is_javascript_address, is_new_tab, is_typed_app_address, javascript_code, resolve,
    urls_from_args,
};

#[test]
fn resolves_the_original_omnibox_cases() {
    for (input, target) in [
        ("https://example.com", "https://example.com"),
        ("example.com", "https://example.com"),
        (
            "docs.example.co.uk/path?q=1",
            "https://docs.example.co.uk/path?q=1",
        ),
        ("localhost:5173", "http://localhost:5173"),
        ("127.0.0.1:8080/api", "http://127.0.0.1:8080/api"),
        ("192.168.1.10", "http://192.168.1.10"),
        ("sc://settings", "sc://settings"),
        ("  example.com  ", "https://example.com"),
        ("   ", NEW_TAB),
        (
            "how do browsers work",
            "https://www.google.com/search?q=how%20do%20browsers%20work",
        ),
        ("electron", "https://www.google.com/search?q=electron"),
        (
            "example.com is down",
            "https://www.google.com/search?q=example.com%20is%20down",
        ),
        (
            "javascript: the good parts",
            "https://www.google.com/search?q=javascript%3A%20the%20good%20parts",
        ),
        ("claude://chat", "claude://chat"),
        ("javascript:alert(1)", "javascript:alert(1)"),
    ] {
        assert_eq!(resolve(input, SEARCH_ENGINES[0].1), target, "{input}");
    }
}

#[test]
fn classifies_app_links_and_explicit_javascript() {
    for address in [
        "claude://chat",
        "karing://install?url=x",
        "mailto:a@b.example",
        "steam:run",
    ] {
        assert!(app_scheme(address).is_some(), "{address}");
    }
    for address in [
        "http://a.example",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "data:text/html,x",
        "sc://settings",
        "ms-msdt:x",
        "search-ms:x",
        "ssh://a",
        "has space://x",
    ] {
        assert!(app_scheme(address).is_none(), "{address}");
    }
    assert!(is_typed_app_address("claude://chat"));
    assert!(is_typed_app_address("mailto:a@b.example"));
    assert!(!is_typed_app_address("localhost:3000"));
    assert!(!is_typed_app_address("note:milk"));
    assert!(is_javascript_address("javascript:alert(1)"));
    assert!(is_javascript_address("  JavaScript:void(0)"));
    assert!(!is_javascript_address("javascript: the good parts"));
    assert_eq!(
        javascript_code("javascript:alert(%22hi%22)"),
        "alert(\"hi\")"
    );
    assert_eq!(javascript_code("javascript:a%zz"), "a%zz");
}

#[test]
fn displays_the_effective_address() {
    assert_eq!(display_address(NEW_TAB), "");
    assert_eq!(display_address("sc://newtab/"), "");
    assert!(is_new_tab("sc://newtab/"));
    let address = error_page("https://down.example/a?b=1", "Timed out", None);
    assert_eq!(display_address(&address), "https://down.example/a?b=1");
    assert_eq!(
        display_address("https://example.com/"),
        "https://example.com/"
    );
}

#[test]
fn maps_chromium_load_error_codes_to_original_words() {
    assert_eq!(
        describe_load_error("  net::ERR_NAME_NOT_RESOLVED "),
        (
            "The site's address couldn't be found. Check it for a typo, or try again later.",
            Some("ERR_NAME_NOT_RESOLVED")
        )
    );
    assert_eq!(
        describe_load_error("ERR_TIMED_OUT"),
        ("The site took too long to answer.", Some("ERR_TIMED_OUT"))
    );
    assert_eq!(
        describe_load_error("net::ERR_CERT_AUTHORITY_INVALID"),
        (
            "The site's security certificate can't be trusted, so scTerra didn't open it.",
            Some("ERR_CERT_AUTHORITY_INVALID")
        )
    );
    assert_eq!(
        describe_load_error("ERR_UNKNOWN_THING"),
        ("ERR_UNKNOWN_THING", None)
    );
    assert_eq!(
        describe_load_error("The page process stopped. Reload the page to try again."),
        (
            "The page process stopped. Reload the page to try again.",
            None
        )
    );
    assert_eq!(
        describe_load_error("ERR_lowercase"),
        ("ERR_lowercase", None)
    );
}

#[test]
fn parses_startup_urls_and_local_documents_like_original_argv() {
    let dir = tempfile::tempdir().expect("tempdir");
    let html = dir.path().join("guide.html");
    let pdf = dir.path().join("paper.PDF");
    let txt = dir.path().join("notes.txt");
    std::fs::write(&html, "<!doctype html><title>Guide</title>").expect("write html");
    std::fs::write(&pdf, "%PDF-1.4").expect("write pdf");
    std::fs::write(&txt, "ignored").expect("write txt");

    let args = [
        "--disable-gpu",
        "-v",
        "https://example.com/a",
        "HTTP://127.0.0.1:8080/",
        "file:///tmp/any.html",
        "sc://settings/",
        "view-source:https://example.com/",
        "javascript:alert(1)",
        "./guide.html",
        pdf.to_str().expect("utf8 path"),
        "missing.svg",
        "notes.txt",
    ];
    let resolved = urls_from_args(args, dir.path());
    assert_eq!(
        resolved,
        vec![
            "https://example.com/a".to_owned(),
            "HTTP://127.0.0.1:8080/".to_owned(),
            "file:///tmp/any.html".to_owned(),
            url::Url::from_file_path(&html).unwrap().to_string(),
            url::Url::from_file_path(&pdf).unwrap().to_string(),
        ]
    );
}
