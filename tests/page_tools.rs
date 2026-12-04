use scterra::{
    page_tools::{
        newtab,
        print::{PrintPlan, print_plan},
    },
    print, watch,
};
use serde_json::json;

#[test]
fn validates_new_tab_controls_and_raster_types() {
    let config = newtab::NewTabConfig::default();
    assert!(newtab::NewTabConfig::from_settings(serde_json::to_value(&config).unwrap()).is_some());
    assert_eq!(
        newtab::NewTabConfig::from_settings(json!({"dim": 10}))
            .unwrap()
            .dim,
        10
    );
    for invalid in [
        json!({"widgets": [{"id": "nope", "size": "full"}]}),
        json!({"widgets": [{"id": "clock", "size": "full"}, {"id": "clock", "size": "half"}]}),
        json!({"color":"red;background:url(x)"}),
        json!({"dim":99}),
        json!({"links":[{"title":"x","url":"javascript:alert(1)"}]}),
        json!({"unknown":true}),
    ] {
        assert!(newtab::NewTabConfig::from_settings(invalid).is_none());
    }
    for (bytes, mime) in [
        (&b"\x89PNG\r\n"[..], "image/png"),
        (&b"\xff\xd8\xff\xe0"[..], "image/jpeg"),
        (&b"GIF89a"[..], "image/gif"),
        (&b"RIFF\x01\x02\x03\x04WEBP"[..], "image/webp"),
        (&b"\0\0\0 ftypavif"[..], "image/avif"),
    ] {
        assert_eq!(newtab::image_type(bytes), Some(mime));
    }
    for bytes in [&b"<svg onload=alert(1)>"[..], &b"<html>"[..], &[]] {
        assert!(newtab::image_type(bytes).is_none());
    }
    assert!(newtab::is_dark_color("#101010"));
    assert!(!newtab::is_dark_color("#f0f0f0"));

    // Settings rejects an invalid newTab object by falling back to defaults.
    let sanitized: scterra::profile::Settings =
        serde_json::from_value(json!({"newTab": {"widgets": [{"id": "nope", "size": "full"}]}}))
            .unwrap();
    assert_eq!(sanitized.new_tab, newtab::NewTabConfig::default());
    let accepted: scterra::profile::Settings =
        serde_json::from_value(json!({"newTab": {"dim": 15}})).unwrap();
    assert_eq!(accepted.new_tab.dim, 15);

    // Crash report stacks drop message lines, URLs, and personal directory paths.
    let stack = "TypeError: secret https://bank.example/a\n    at run (/home/alex/app/out/main/index.js:10:2)\n    at C:\\Users\\alex\\app\\x.js:1:1";
    assert_eq!(
        scterra::reports::diagnostics::scrub_stack(Some(stack)).as_deref(),
        Some("at run (index.js:10:2)\nat x.js:1:1")
    );
}

#[test]
fn parses_print_ranges_validates_choices_and_prepares_pdf() {
    use print::PageRange;
    assert_eq!(
        print::parse_page_ranges("", 4),
        Some(vec![PageRange { from: 1, to: 4 }])
    );
    assert_eq!(
        print::parse_page_ranges("1-2, 4", 4),
        Some(vec![
            PageRange { from: 1, to: 2 },
            PageRange { from: 4, to: 4 }
        ])
    );
    assert_eq!(
        print::pages_in(&print::parse_page_ranges("3, 1-2, 2", 4).unwrap()).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    for input in ["5", "3-1", "0", "a", "1-, 2"] {
        assert!(print::parse_page_ranges(input, 4).is_none());
    }
    let mut choice = print::PrintChoice {
        destination: "pdf".into(),
        ..Default::default()
    };
    assert_eq!(
        print_plan(Some(&choice), &[], "A/B.pdf", 4),
        Ok(PrintPlan::Pdf {
            file_name: "A B.pdf".into(),
            landscape: false,
            ranges: None
        })
    );
    assert_eq!(
        print_plan(Some(&choice), &[], "A/\tB\nC.pdf", 4),
        Ok(PrintPlan::Pdf {
            file_name: "A B C.pdf".into(),
            landscape: false,
            ranges: None
        })
    );
    choice.copies = 0;
    assert!(print_plan(Some(&choice), &[], "A/B.pdf", 4).is_err());
}

#[test]
fn reads_international_prices_and_notifies_on_target_crossing() {
    use watch::{PageWatch, Reading, TargetDirection, WatchTarget, meets_target};
    for (text, value) in [
        ("Price: $1,299.00", 1299.0),
        ("1.299,50 €", 1299.5),
        ("AU$45", 45.0),
        ("12,5 kg", 12.5),
        ("1,299", 1299.0),
        ("3 left in stock", 3.0),
    ] {
        assert_eq!(watch::watch_number(text), Some(value));
    }
    assert!(watch::watch_number("Sold out").is_none());
    let below = WatchTarget {
        direction: TargetDirection::Below,
        value: 100.0,
    };
    assert!(meets_target(99.0, below));
    assert!(!meets_target(100.0, below));
    assert!(meets_target(
        101.0,
        WatchTarget {
            direction: TargetDirection::Above,
            value: 100.0
        }
    ));
    let mut watch =
        PageWatch::new("one".into(), "https://store.example/item", "Article", None).unwrap();
    watch.set_target(Some(below));
    assert!(watch.due(0));
    assert_eq!(watch.record(Ok(Some("$120")), 0), Reading::Unchanged);
    assert!(!watch.due(3_599_999));
    assert!(watch.due(3_600_000));
    assert_eq!(
        watch.record(Ok(Some("$95")), 1),
        Reading::Changed {
            notification: Some("Now 95, below your 100.".into())
        }
    );
    assert_eq!(
        watch.record(Ok(Some("$90")), 2),
        Reading::Changed { notification: None }
    );
    assert!(watch.unseen);
    assert_eq!(watch.history.as_ref().unwrap().len(), 3);
    assert_eq!(
        serde_json::from_value::<PageWatch>(serde_json::to_value(&watch).unwrap()).unwrap(),
        watch
    );
}

#[test]
fn reader_discards_duplicate_headings_and_active_article_content() {
    use scterra::page_tools::reader::{ReaderArticle, ReaderArticles, ReaderStyle};

    let article = ReaderArticle {
        title: "A & B".into(),
        byline: Some("<Peter>".into()),
        html: r#"<h1>A &amp; B</h1><p onclick="alert(1)"><a href="./more">More</a></p><script>window.stolen = true</script>"#.into(),
        url: "https://www.example.com/articles/topic".into(),
    };
    let rendered = article.render(ReaderStyle::default());
    assert_eq!(rendered.matches("<h1>").count(), 1);
    assert!(rendered.contains("&lt;Peter&gt; · example.com · 1 min read"));
    assert!(rendered.contains("https://www.example.com/articles/more"));
    assert!(!rendered.contains("onclick"));
    assert!(!rendered.contains("window.stolen"));

    let mut articles = ReaderArticles::default();
    let first = articles.store(article.clone()).unwrap();
    let (_, id) = first.query_pairs().find(|(key, _)| key == "id").unwrap();
    assert_eq!(articles.get(&id), Some(&article));
    for _ in 0..20 {
        articles.store(article.clone()).unwrap();
    }
    assert!(articles.get(&id).is_none());
}

#[test]
fn qr_code_retains_byte_mode_capacity_and_finder_layout() {
    use scterra::page_tools::qr::{QrLevel, encode_qr, qr_svg};

    for (address, expected_version) in [
        ("https://a.io".into(), 1),
        ("https://example.com/a/path?query=1&b=two&c=three".into(), 4),
        (
            format!("https://www.example.org/articles/{}", "x".repeat(80)),
            7,
        ),
        (
            format!(
                "https://scterra.example/{}/{}",
                "é".repeat(40),
                "y".repeat(90)
            ),
            10,
        ),
    ] {
        let code = encode_qr(&address, QrLevel::M).unwrap();
        assert_eq!(code.version, expected_version);
        assert_eq!(code.size, usize::from(expected_version) * 4 + 17);
        assert_eq!(code.level, QrLevel::M);
        assert!(code.mask < 8);
        let finder = |x: usize, y: usize| {
            (0..7).all(|index| {
                code.modules[y][x + index]
                    && code.modules[y + 6][x + index]
                    && code.modules[y + index][x]
                    && code.modules[y + index][x + 6]
            })
        };
        assert!(finder(0, 0) && finder(code.size - 7, 0) && finder(0, code.size - 7));
        assert!(code.modules[code.size - 8][8]);
    }
    assert_eq!(
        encode_qr(&"x".repeat(2_400), QrLevel::M).unwrap().level,
        QrLevel::L
    );
    assert!(encode_qr(&"x".repeat(3_000), QrLevel::M).is_none());
    assert!(
        qr_svg(&encode_qr("https://a.io", QrLevel::M).unwrap()).contains("viewBox=\"0 0 29 29\"")
    );
}

#[test]
fn rendering_preview_or_json_escapes_untrusted_text() {
    use scterra::page_tools::{file_preview::FilePreviews, json_viewer::parse_document};
    use url::Url;

    let mut previews = FilePreviews::default();
    let preview_url = previews
        .store("../index.html", "<script>alert(1)</script>")
        .unwrap();
    let preview = previews.get(&preview_url).unwrap();
    assert_eq!(preview.name, "index.html");
    assert!(
        preview
            .source_page()
            .contains("&lt;script&gt;alert(1)&lt;/script&gt;")
    );

    let url = Url::parse("https://www.example.com/response").unwrap();
    let document = parse_document(
        &url,
        "application/problem+json",
        r#"{"x":"</pre><script>","url":"https://www.example.com","items":[1,2]}"#,
    )
    .unwrap();
    let rendered = document.render();
    assert!(rendered.contains("&lt;/pre&gt;&lt;script&gt;"));
    assert!(rendered.contains("href=\"https://www.example.com\""));
    assert!(rendered.contains("[2 items]"));
    assert!(parse_document(&url, "text/html", "{}").is_err());
}

#[test]
fn keyboard_hints_and_page_darkening_follow_visual_state() {
    use scterra::page_tools::{
        force_dark::{Color, DarkUpdate, PaintSample, dark_update},
        link_hints::{HintKey, HintUpdate, LinkHints},
    };
    use url::Url;

    let mut hints = LinkHints::new(15);
    assert_eq!(hints.labels()[0], "ss");
    assert!(matches!(
        hints.key(HintKey::Letter('S'), false),
        HintUpdate::Filter { .. }
    ));
    assert_eq!(
        hints.key(HintKey::Letter('s'), true),
        HintUpdate::Choose {
            index: 0,
            background: true
        }
    );

    let url = Url::parse("https://www.example.com/").unwrap();
    let sample = PaintSample::default();
    assert_eq!(
        dark_update(&url, true, Some(&sample), false),
        DarkUpdate::Apply
    );
    let sample = PaintSample {
        points: vec![
            Some(Color {
                red: 0.0,
                green: 0.0,
                blue: 0.0,
                opacity: 1.0
            });
            9
        ],
        ..PaintSample::default()
    };
    assert_eq!(
        dark_update(&url, true, Some(&sample), true),
        DarkUpdate::Remove
    );
}
