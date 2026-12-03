use axum::{
    Router,
    extract::RawQuery,
    http::{Method, StatusCode},
    routing::any,
};
use scterra::{
    assistant::google_translate::{ENDPOINT, endpoint, translate_with_google},
    google_sign_in::{
        clean_runtime_user_agent, is_google_sign_in, is_google_sign_in_with_test_host,
        request_headers,
    },
    link_check::{LinkState, apply_offline_safeguard, check_links, classify},
};

#[test]
fn sign_in_hosts_and_store_headers_match_the_reference() {
    assert!(is_google_sign_in("https://accounts.google.com/signin"));
    assert!(is_google_sign_in_with_test_host(
        "http://signin.test/",
        true,
        Some("signin.test")
    ));
    assert!(!is_google_sign_in_with_test_host(
        "https://accounts.google.com/",
        true,
        Some("signin.test")
    ));
    assert!(!is_google_sign_in_with_test_host(
        "http://signin.test/",
        false,
        Some("signin.test")
    ));
    assert!(is_google_sign_in(
        "https://accounts.youtube.com/accounts/CheckConnection"
    ));
    for url in [
        "https://google.com/",
        "https://mail.google.com/",
        "https://accounts.google.com.evil.test/",
        "not a url",
    ] {
        assert!(!is_google_sign_in(url));
    }
    assert_eq!(
        clean_runtime_user_agent("Chrome/140 scTerra/1.0 Electron/35 @scbrowser/desktop/1.0"),
        "Chrome/140 Electron/35"
    );
    let headers = request_headers(
        vec![
            ("Sec-CH-UA".into(), "old".into()),
            ("Accept".into(), "*/*".into()),
        ],
        "https://chromewebstore.google.com/",
        "",
        true,
        false,
        "",
        "140",
    );
    assert!(!headers.iter().any(|(key, _)| key == "Sec-CH-UA"));
    assert!(
        headers
            .iter()
            .any(|(key, value)| key == "sec-ch-ua" && value.contains("\"Google Chrome\""))
    );
    assert!(headers.contains(&("Accept".into(), "*/*".into())));
    let headers = request_headers(
        vec![],
        "https://cdn.example/",
        "https://accounts.google.com/",
        false,
        true,
        "Electron/35 scTerra/1",
        "140",
    );
    assert!(headers.contains(&("User-Agent".into(), "Electron/35".into())));
    assert!(headers.contains(&("Sec-GPC".into(), "1".into())));
    let headers = request_headers(
        vec![],
        "https://cdn.example/",
        "https://accounts.google.com/",
        true,
        false,
        "Electron/35",
        "140",
    );
    assert!(headers.is_empty());
}

#[test]
fn translation_endpoint_is_isolated_in_test_mode() {
    assert_eq!(endpoint(false, Some("http://example.test")), ENDPOINT);
    assert_eq!(endpoint(true, None), "http://127.0.0.1:9/translate?x=1");
    assert_eq!(
        endpoint(true, Some("http://localhost:5555")),
        "http://localhost:5555/translate?x=1"
    );
}

#[test]
fn link_check_keeps_unreachable_sites_when_offline() {
    let gone = classify("gone".into(), None, true);
    assert_eq!(gone.state, LinkState::Dead);
    let mut offline = vec![gone.clone(), classify("other".into(), None, true)];
    apply_offline_safeguard(&mut offline);
    assert!(offline.iter().all(|item| item.state == LinkState::Unknown));
    let mut online = vec![gone, classify("answer".into(), Some(200), false)];
    apply_offline_safeguard(&mut online);
    assert_eq!(online[0].state, LinkState::Dead);
    assert_eq!(
        classify("refused".into(), None, false).state,
        LinkState::Unknown
    );
    assert_eq!(
        classify("removed".into(), Some(410), false).state,
        LinkState::Dead
    );
}

#[tokio::test]
async fn link_check_and_translation_use_reference_http_behavior() {
    async fn handler(
        method: Method,
        uri: axum::http::Uri,
        RawQuery(query): RawQuery,
        body: String,
    ) -> (StatusCode, String) {
        match uri.path() {
            "/fallback" if method == Method::HEAD => {
                (StatusCode::METHOD_NOT_ALLOWED, String::new())
            }
            "/fallback" => (StatusCode::OK, String::new()),
            "/missing" => (StatusCode::NOT_FOUND, String::new()),
            "/server-error" => (StatusCode::INTERNAL_SERVER_ERROR, String::new()),
            "/bad-translation" => (StatusCode::OK, r#"["one"]"#.into()),
            "/translate" => {
                assert_eq!(method, Method::POST);
                assert!(query.unwrap().contains("tl=es"));
                assert_eq!(body, "q=hello+world&q=cat%26dog");
                (StatusCode::OK, r#"["hola mundo",["gato"]]"#.into())
            }
            _ => (StatusCode::OK, String::new()),
        }
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, Router::new().fallback(any(handler)))
            .await
            .unwrap()
    });
    let base = format!("http://{address}");
    let urls = vec![
        format!("{base}/fallback"),
        format!("{base}/missing"),
        format!("{base}/server-error"),
        format!("{base}/fallback"),
        "javascript:alert(1)".into(),
    ];
    let results = check_links(&urls).await.unwrap();
    assert_eq!(results.len(), 3);
    for (path, expected, status) in [
        ("/fallback", LinkState::Ok, 200),
        ("/missing", LinkState::Dead, 404),
        ("/server-error", LinkState::Unknown, 500),
    ] {
        let result = results
            .iter()
            .find(|item| item.url.ends_with(path))
            .unwrap();
        assert_eq!((result.state, result.status), (expected, Some(status)));
    }
    let texts = vec!["hello world".into(), "cat&dog".into()];
    let translated = translate_with_google(
        &reqwest::Client::new(),
        &format!("{base}/translate?x=1"),
        &texts,
        "Spanish",
    )
    .await
    .unwrap();
    assert_eq!(translated, Some(vec!["hola mundo".into(), "gato".into()]));
    let client = reqwest::Client::new();
    assert_eq!(
        translate_with_google(
            &client,
            &format!("{base}/bad-translation"),
            &texts,
            "Spanish"
        )
        .await
        .unwrap(),
        None
    );
    assert_eq!(
        translate_with_google(&client, &format!("{base}/server-error"), &texts, "Spanish")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        translate_with_google(
            &client,
            &format!("{base}/translate"),
            &texts,
            "Not a language"
        )
        .await
        .unwrap(),
        None
    );
    server.abort();
}
