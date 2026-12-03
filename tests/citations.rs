use scterra::citations::{
    CitationLink, CitationOptions, CitationSource, CitationTarget, ContextSource, format_timestamp,
    highlight_link, is_citation_source, is_citation_target, link_citations, parse_citation_href,
    parse_timestamp, text_fragment_url, video_time_url,
};

fn options(sources: usize, timestamps: bool) -> CitationOptions {
    CitationOptions {
        sources,
        timestamps,
    }
}

#[test]
fn links_numbered_citations_and_exact_quotes() {
    let actual = link_citations(
        "Cats sleep a lot [1]. They purr [2: \"a low hum\"].",
        options(2, false),
    );
    assert_eq!(
        actual,
        "Cats sleep a lot [1](#sc-cite-1). They purr [2](#sc-cite-2~a%20low%20hum)."
    );
    assert_eq!(
        link_citations("Accents [2: “ 日本語 ”].", options(2, false)),
        "Accents [2](#sc-cite-2~%E6%97%A5%E6%9C%AC%E8%AA%9E)."
    );
}

#[test]
fn splits_valid_lists_and_ignores_invalid_groups() {
    assert_eq!(
        link_citations("Both say so [1, 2].", options(2, false)),
        "Both say so [1](#sc-cite-1)[2](#sc-cite-2)."
    );
    assert_eq!(
        link_citations("[0, 1] [1, 3] [3]", options(2, false)),
        "[0, 1] [1, 3] [3]"
    );
}

#[test]
fn keeps_existing_links_and_code_unmodified() {
    let protected = "See [3] and [a link](https://x.com) and [1](#here) and `[1]`";
    assert_eq!(link_citations(protected, options(2, true)), protected);
    for protected in ["```\nconst a = [1]\n```", "```\n[1]\n[1:23]"] {
        assert_eq!(link_citations(protected, options(2, true)), protected);
    }
}

#[test]
fn links_video_times_only_when_enabled() {
    assert_eq!(
        link_citations("At [1:23] and [1:02:03].", options(1, true)),
        "At [1:23](#sc-time-83) and [1:02:03](#sc-time-3723)."
    );
    let source = "At [1:23].";
    assert_eq!(link_citations(source, options(1, false)), source);
    assert_eq!(
        link_citations("[1:59] [1:60] [1:23](#x)", options(0, true)),
        "[1:59](#sc-time-119) [1:60] [1:23](#x)"
    );
}

#[test]
fn reads_links_and_treats_invalid_encoding_as_missing_quote() {
    let link = |n, quote: Option<&str>, seconds| {
        Some(CitationLink {
            n,
            target: CitationTarget {
                quote: quote.map(str::to_owned),
                seconds,
            },
        })
    };
    assert_eq!(
        parse_citation_href("#sc-cite-2~a%20low%20hum"),
        link(2, Some("a low hum"), None)
    );
    assert_eq!(parse_citation_href("#sc-time-83"), link(0, None, Some(83)));
    assert_eq!(parse_citation_href("#sc-cite-x"), None);
    assert_eq!(
        parse_citation_href("#sc-cite-1~%E0%A4%A"),
        link(1, None, None)
    );
    assert_eq!(parse_citation_href("#sc-cite-1~%XY"), link(1, None, None));
    assert_eq!(parse_citation_href("https://example.com"), None);
}

#[test]
fn reads_and_writes_times_with_bounds() {
    assert_eq!(parse_timestamp("0:59"), Some(59));
    assert_eq!(parse_timestamp("1:60"), None);
    assert_eq!(parse_timestamp("12"), None);
    assert_eq!(parse_timestamp("01:02:03"), Some(3723));
    assert_eq!(parse_timestamp("1:2:3:4"), None);
    assert_eq!(format_timestamp(3723), "1:02:03");
    assert_eq!(format_timestamp(83), "1:23");
}

#[test]
fn checks_typed_targets_and_source_urls() {
    assert!(is_citation_target(&CitationTarget {
        quote: Some("words".into()),
        seconds: None
    }));
    assert!(!is_citation_target(&CitationTarget {
        quote: None,
        seconds: Some(360_000)
    }));
    assert!(!is_citation_target(&CitationTarget {
        quote: Some("😀".repeat(121)),
        seconds: None
    }));
    let mut source = CitationSource {
        n: 1,
        tab_id: None,
        title: "".into(),
        url: "https://a.test".into(),
        kind: ContextSource::Page,
    };
    assert!(is_citation_source(&source));
    source.url = "ftp://a.test/".into();
    assert!(!is_citation_source(&source));
}

#[test]
fn builds_addresses_that_find_the_spot() {
    assert_eq!(
        text_fragment_url("https://example.com/a#old", Some("a low hum")),
        "https://example.com/a#:~:text=a%20low%20hum"
    );
    assert_eq!(
        video_time_url("https://www.youtube.com/watch?v=abc", Some(83)),
        "https://www.youtube.com/watch?v=abc&t=83s"
    );
    assert_eq!(
        video_time_url("https://www.youtube.com/watch?t=1&v=abc&t=2#old", Some(3)),
        "https://www.youtube.com/watch?t=3s&v=abc#old"
    );
    assert_eq!(
        text_fragment_url("not a URL", Some("a low hum")),
        "not a URL"
    );
}

#[test]
fn builds_highlight_links_with_directive_punctuation_escaped() {
    assert_eq!(
        highlight_link("https://example.com/a#old", " a-b, c & d "),
        Some("https://example.com/a#:~:text=a%2Db%2C%20c%20%26%20d".into())
    );
    assert_eq!(
        highlight_link(
            "https://a.test/",
            "first second third fourth fifth middle middle middle middle middle middle sixth seventh eighth ninth tenth"
        ),
        Some("https://a.test/#:~:text=first%20second%20third%20fourth%20fifth,sixth%20seventh%20eighth%20ninth%20tenth".into())
    );
    assert_eq!(highlight_link("file:///tmp/article.html", "words"), None);
}
