use scterra::assistant::web_search::{
    decode_entities, html_to_text, parse_results, result_address,
};

#[test]
fn takes_redirect_target_and_skips_adverts() {
    assert_eq!(
        result_address("//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1&amp;rut=x")
            .as_deref(),
        Some("https://example.com/a?b=1")
    );
    assert!(result_address("https://duckduckgo.com/y.js?ad_domain=x").is_none());
    assert!(result_address("javascript:alert(1)").is_none());
}

#[test]
fn reads_full_and_lite_search_results() {
    let html = r#"<div class="result"><h2><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fone.test%2F">One &amp; only</a></h2>
      <a class="result__snippet" href="x">First <b>snippet</b></a></div>
      <div class="result"><h2><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftwo.test%2Fpage">Two</a></h2>
      <a class="result__snippet" href="x">Second</a></div>"#;
    let found = parse_results(html);
    assert_eq!(found.len(), 2);
    assert_eq!(
        (&*found[0].url, &*found[0].title, &*found[0].snippet),
        ("https://one.test/", "One & only", "First snippet")
    );
    assert_eq!(
        (&*found[1].url, &*found[1].title, &*found[1].snippet),
        ("https://two.test/page", "Two", "Second")
    );
    let lite = r#"<tr><td><a rel="nofollow" href="https://lite.test/x" class='result-link'>Lite result</a></td></tr><tr><td class='result-snippet'>Lite snippet</td></tr>"#;
    let found = parse_results(lite);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (&*found[0].url, &*found[0].title, &*found[0].snippet),
        ("https://lite.test/x", "Lite result", "Lite snippet")
    );
}

#[test]
fn reads_page_text_and_removes_furniture() {
    let (title, text) = html_to_text(
        "<html><head><title>T &#8211; x</title><script>evil()</script></head><body><nav>Menu</nav><p>Hello&nbsp;there</p><ul><li>One</li></ul><footer>Foot</footer></body></html>",
    );
    assert_eq!(title, "T – x");
    assert!(text.contains("Hello there"));
    assert!(text.contains("• One"));
    for omitted in ["evil", "Menu", "Foot"] {
        assert!(!text.contains(omitted));
    }
    let (_, cards) = html_to_text(
        "<body><article><p>First teaser</p></article><article><p>Second teaser</p></article></body>",
    );
    assert!(cards.contains("First teaser") && cards.contains("Second teaser"));
    let (_, story) = html_to_text(
        "<body><header><a>Site</a></header><article><header><h1>The headline</h1></header><p>The story</p></article></body>",
    );
    assert!(story.contains("The headline"));
    assert!(!story.contains("Site"));
    let (_, unicode) = html_to_text("<body><p>\u{feff}hello\u{feff}</p></body>");
    assert_eq!(unicode, "hello");
}

#[test]
fn decodes_original_entities() {
    assert_eq!(
        decode_entities("&lt;a&gt; &#x27;b&#39; &unknown;"),
        "<a> 'b' &unknown;"
    );
}

#[tokio::test]
async fn searches_reads_and_filters_with_local_fixtures() {
    use axum::{
        Router,
        extract::{Form, State},
        http::{HeaderMap, StatusCode},
        routing::{get, post},
    };
    use scterra::assistant::web_search::{Recency, WebSearch};
    use serde::Deserialize;
    use std::sync::{Arc, Mutex};

    #[derive(Deserialize)]
    struct Search {
        q: String,
        df: Option<String>,
    }
    type Queries = Arc<Mutex<Vec<(String, Option<String>)>>>;
    #[derive(Clone)]
    struct Fixture {
        base: String,
        queries: Queries,
    }
    async fn search(
        State(fixture): State<Fixture>,
        headers: HeaderMap,
        Form(form): Form<Search>,
    ) -> (StatusCode, String) {
        assert_eq!(headers.get("accept").unwrap(), "text/html");
        assert!(!headers.contains_key("cookie"));
        fixture
            .queries
            .lock()
            .unwrap()
            .push((form.q.clone(), form.df.clone()));
        if form.df.is_some() {
            return (StatusCode::OK, String::new());
        }
        let link = |path: &str, title: &str| {
            format!(
                "<a class=\"result__a\" href=\"{}{path}\">{title}</a><a class=\"result__snippet\">Snippet</a>",
                fixture.base
            )
        };
        let html = if form.q.contains("site:") {
            link("/one", "Pinned")
        } else {
            format!("{}{}", link("/one", "Duplicate"), link("/two", "Disabled"))
        };
        (StatusCode::OK, html)
    }
    async fn page() -> ([(axum::http::HeaderName, &'static str); 1], String) {
        (
            [(axum::http::header::CONTENT_TYPE, "text/html")],
            format!(
                "<title>Article title</title><main><p>{}</p></main>",
                "Meaningful article text. ".repeat(15)
            ),
        )
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let queries = Arc::new(Mutex::new(Vec::new()));
    let fixture = Fixture {
        base: base.clone(),
        queries: queries.clone(),
    };
    let app = Router::new()
        .route("/search", post(search))
        .route("/one", get(page))
        .route("/two", get(page))
        .with_state(fixture);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let search = WebSearch::new(reqwest::Client::new(), Some(format!("{base}/search")));
    let pages = search
        .web_context(
            "test question",
            |url| url.ends_with("/two"),
            Some(Recency::Week),
            4,
            &["pinned.test".into()],
        )
        .await
        .unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].title, "Article title");
    assert_eq!(pages[0].url, format!("{base}/one"));
    assert!(pages[0].text.contains("Meaningful article text"));
    assert_eq!(pages[1].title, "Web search: test question");
    assert_eq!(pages[1].url, "https://duckduckgo.com/?q=test%20question");
    assert!(pages[1].text.contains("Pinned"));
    assert!(!pages[1].text.contains("Disabled"));
    let recorded = queries.lock().unwrap().clone();
    assert_eq!(
        recorded,
        vec![
            ("test question site:pinned.test".into(), Some("w".into())),
            ("test question".into(), Some("w".into())),
            ("test question site:pinned.test".into(), None),
            ("test question".into(), None)
        ]
    );
    let punctuated = search
        .web_context("a !~*'() +", |_| false, None, 0, &[])
        .await
        .unwrap();
    assert_eq!(
        punctuated[0].url,
        "https://duckduckgo.com/?q=a%20!~*'()%20%2B"
    );
    let title_boundary = format!("{}🦀tail", "q".repeat(79));
    let title_pages = search
        .web_context(&title_boundary, |_| false, None, 0, &[])
        .await
        .unwrap();
    assert_eq!(
        title_pages[0].title,
        format!("Web search: {}�", "q".repeat(79))
    );
    assert!(title_pages[0].url.contains("%F0%9F%A6%80"));
    search
        .search("\u{feff}a\u{feff}b\u{85}c", None)
        .await
        .unwrap();
    assert_eq!(queries.lock().unwrap().last().unwrap().0, "a b\u{85}c");
    search
        .search(&format!("{}🦀", "a".repeat(299)), None)
        .await
        .unwrap();
    assert_eq!(
        queries.lock().unwrap().last().unwrap().0,
        format!("{}\u{fffd}", "a".repeat(299))
    );
    for (before, expected) in [(298, "🦀"), (299, "�"), (300, "a")] {
        search
            .search(&format!("{}🦀tail", "a".repeat(before)), None)
            .await
            .unwrap();
        let query = queries.lock().unwrap().last().unwrap().0.clone();
        assert_eq!(query.encode_utf16().count(), 300);
        assert!(query.ends_with(expected));
    }
    let split = format!("{}🦀", "a".repeat(299));
    let error = search
        .web_context(&split, |_| false, None, 0, &[])
        .await
        .unwrap_err();
    assert_eq!(error.to_string(), "URI malformed");
    server.abort();
}

#[tokio::test]
async fn utf16_page_boundaries_keep_complete_pairs_and_represent_split_pairs() {
    use axum::{
        Router,
        body::Body,
        extract::Path,
        http::{Response, header},
        routing::get,
    };
    use scterra::assistant::web_search::{SearchResult, WebSearch};

    async fn page(Path(kind): Path<String>) -> Response<Body> {
        let html = if kind == "body-cap" {
            let front = "<body><script>";
            let tail = "</script><p>";
            let readable = "b".repeat(210);
            let filler = "x".repeat(1_499_999 - front.len() - tail.len() - readable.len());
            format!("{front}{filler}{tail}{readable}🦀after</p></body>")
        } else {
            let count: usize = kind.parse().unwrap();
            format!("<body><p>{}🦀tail</p></body>", "a".repeat(count))
        };
        // Match a chunked page without Content-Length so the source's body cap is exercised.
        let stream = futures_util::stream::once(async move { Ok::<_, std::io::Error>(html) });
        Response::builder()
            .header(header::CONTENT_TYPE, "text/html")
            .body(Body::from_stream(stream))
            .unwrap()
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        axum::serve(listener, Router::new().route("/{kind}", get(page)))
            .await
            .unwrap()
    });
    let client = WebSearch::new(reqwest::Client::new(), None);
    for (kind, expected_end) in [("8998", "🦀"), ("8999", "�"), ("9000", "a")] {
        let page = client
            .read_result(&SearchResult {
                title: "fallback".into(),
                url: format!("{base}/{kind}"),
                snippet: String::new(),
            })
            .await
            .unwrap();
        assert_eq!(page.text.encode_utf16().count(), 9000);
        assert!(
            page.text.ends_with(expected_end),
            "{kind}: {:?}",
            &page.text[page.text.len() - 12..]
        );
    }
    let page = client
        .read_result(&SearchResult {
            title: "fallback".into(),
            url: format!("{base}/body-cap"),
            snippet: String::new(),
        })
        .await
        .unwrap();
    assert_eq!(page.text, format!("{}�", "b".repeat(210)));
    server.abort();
}
