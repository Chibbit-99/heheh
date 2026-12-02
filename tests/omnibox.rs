use scterra::{
    omnibox::{
        Action, Autofill, Kind, MAX_SUGGESTIONS, OpenTab, Options, Scope, Source,
        build_suggestions, complete_domain, inline_autofill, scope_from_input,
    },
    profile::{Bookmark, Visit},
};

fn visit(url: &str, title: &str) -> Visit {
    Visit {
        url: url.into(),
        title: title.into(),
        count: 1,
        last_ms: 0,
    }
}

fn kinds(input: &str, options: Options<'_>) -> Vec<Kind> {
    build_suggestions(input, &options)
        .into_iter()
        .map(|row| row.kind)
        .collect()
}

#[test]
fn default_row_matches_enter() {
    let options = Options::default();
    assert!(build_suggestions("  ", &options).is_empty());
    let search = &build_suggestions("rust borrow checker", &options)[0];
    assert_eq!(search.kind, Kind::Search);
    assert_eq!(search.title, "rust borrow checker");
    assert_eq!(search.detail.as_deref(), Some("Search Google"));
    let navigation = &build_suggestions("example.com", &options)[0];
    assert_eq!(navigation.kind, Kind::Navigate);
    assert_eq!(
        navigation.action,
        Action::Navigate("https://example.com".into())
    );
}

#[test]
fn prefers_open_tabs_and_bookmarks_over_duplicate_history() {
    let tabs = [
        OpenTab {
            id: 1,
            url: "https://github.com/",
            title: "GitHub",
        },
        OpenTab {
            id: 2,
            url: "https://github.com/issues",
            title: "Issues",
        },
    ];
    let options = Options {
        tabs: &tabs,
        active_tab: Some(1),
        ..Options::default()
    };
    let result = build_suggestions("github", &options);
    assert_eq!(
        result
            .iter()
            .filter(|row| row.kind == Kind::Tab)
            .map(|row| &row.action)
            .collect::<Vec<_>>(),
        [&Action::SwitchTab(2)]
    );
    let duplicate = visit("https://github.com/issues", "Issues");
    let different = visit("https://github.com/pulls", "Pulls");
    assert_eq!(
        kinds(
            "github",
            Options {
                history: &[&duplicate, &different],
                ..options
            }
        ),
        [Kind::Search, Kind::Tab, Kind::History]
    );
    let bookmark = Bookmark {
        url: "https://a.dev/".into(),
        title: "Alpha docs".into(),
    };
    let entry = visit("https://a.dev/", "Alpha docs");
    assert_eq!(
        kinds(
            "alpha",
            Options {
                bookmarks: &[bookmark],
                history: &[&entry],
                ..Options::default()
            }
        ),
        [Kind::Search, Kind::Bookmark]
    );
}

#[test]
fn assistant_rows_and_source_settings_follow_the_original_order() {
    let options = Options {
        assistant_ready: true,
        ..Options::default()
    };
    let result = build_suggestions("rust", &options);
    assert_eq!(result[1].detail.as_deref(), Some("Ask scTerra"));
    assert_eq!(result[1].action, Action::Ask("rust".into()));
    assert_eq!(result[2].detail.as_deref(), Some("Ask Assistant"));
    assert_eq!(result[2].action, Action::AskPage("rust".into()));
    assert_eq!(kinds("example.com", options), [Kind::Navigate]);
    assert_eq!(kinds("rust", Options::default()), [Kind::Search]);

    let entry = visit("https://a.dev/history", "match");
    let bookmarks = [Bookmark {
        url: "https://a.dev/bookmark".into(),
        title: "match".into(),
    }];
    let tabs = [OpenTab {
        id: 2,
        url: "https://a.dev/tab",
        title: "match",
    }];
    let options = Options {
        history: &[&entry],
        bookmarks: &bookmarks,
        tabs: &tabs,
        active_tab: Some(1),
        ..options
    };
    assert_eq!(
        kinds(
            "match",
            Options {
                sources: &[],
                ..options
            }
        ),
        [Kind::Search]
    );
    assert_eq!(
        kinds(
            "match",
            Options {
                sources: &[Source::History],
                ..options
            }
        ),
        [Kind::Search, Kind::History]
    );
    assert_eq!(
        kinds(
            "match",
            Options {
                sources: &[Source::Tabs, Source::Bookmarks],
                ..options
            }
        ),
        [Kind::Search, Kind::Tab, Kind::Bookmark]
    );
    assert_eq!(
        kinds(
            "match",
            Options {
                sources: &[Source::Assistant],
                ..options
            }
        ),
        [Kind::Search, Kind::Ask, Kind::AskPage]
    );
}

#[test]
fn caps_the_rows_and_skips_the_identical_search_phrase() {
    let visits = (0..20)
        .map(|index| visit(&format!("https://site{index}.dev/"), ""))
        .collect::<Vec<_>>();
    let history = visits.iter().collect::<Vec<_>>();
    let options = Options {
        history: &history,
        search_suggestions: &["site", "site map"],
        ..Options::default()
    };
    let rows = build_suggestions("site", &options);
    assert_eq!(rows.len(), MAX_SUGGESTIONS);
    assert_eq!(rows.last().unwrap().kind, Kind::SearchSuggestion);
    assert_eq!(rows.last().unwrap().title, "site map");
}

#[test]
fn address_completion_preserves_typed_prefix_and_candidate_order() {
    let urls = [
        "https://www.github.com/sc-simpledev/scBrowser",
        "https://news.ycombinator.com/item?id=1",
        "http://localhost:5173/app",
    ];
    for (input, text, url) in [
        ("git", "github.com/", "https://www.github.com/"),
        ("GIT", "GIThub.com/", "https://www.github.com/"),
        ("www.git", "www.github.com/", "https://www.github.com/"),
        (
            "https://news",
            "https://news.ycombinator.com/",
            "https://news.ycombinator.com/",
        ),
        ("local", "localhost:5173/", "http://localhost:5173/"),
        (
            "github.com/sc",
            "github.com/sc-simpledev/scBrowser",
            urls[0],
        ),
    ] {
        assert_eq!(
            inline_autofill(input, urls),
            Some(Autofill {
                text: text.into(),
                url: url.into()
            })
        );
    }
    assert_eq!(
        inline_autofill("g", ["https://gitlab.com/", "https://github.com/"])
            .unwrap()
            .url,
        "https://gitlab.com/"
    );
    for input in ["git hub", "7*8", "gitx", ""] {
        assert!(inline_autofill(input, urls).is_none());
    }
    assert!(inline_autofill("git", ["sc://newtab", "file:///home/git"]).is_none());
    assert_eq!(
        complete_domain(" Example ").as_deref(),
        Some("https://www.example.com/")
    );
    assert!(complete_domain("example.com").is_none());
}

#[test]
fn calculator_and_autofill_rows_match_the_original() {
    let options = Options::default();
    let rows = build_suggestions("7*8", &options);
    assert_eq!(rows[0].kind, Kind::Search);
    assert_eq!(rows[1].kind, Kind::Calculate);
    assert_eq!(rows[1].title, "7*8 = 56");
    assert_eq!(rows[1].action, Action::Copy("56".into()));
    assert_eq!(
        kinds(
            "7*8",
            Options {
                calculator: false,
                ..options
            }
        ),
        [Kind::Search]
    );
    assert_eq!(kinds("weather today", options), [Kind::Search]);
    let fill = Autofill {
        text: "github.com/".into(),
        url: "https://github.com/".into(),
    };
    let rows = build_suggestions(
        "git",
        &Options {
            autofill: Some(&fill),
            ..options
        },
    );
    assert_eq!(rows[0].kind, Kind::Navigate);
    assert_eq!(rows[0].action, Action::Navigate(fill.url));
}

#[test]
fn supports_scopes_and_site_search_keywords() {
    assert_eq!(
        scope_from_input("@bo rust"),
        Some((Scope::Bookmarks, "rust"))
    );
    assert_eq!(scope_from_input("@unknown rust"), None);
    let scopes = build_suggestions("@", &Options::default());
    assert_eq!(scopes.len(), 3);
    assert_eq!(scopes[0].action, Action::Scope(Scope::Bookmarks));
    let keywords = scterra::navigation::default_search_keywords();
    let options = Options {
        keywords: &keywords,
        ..Options::default()
    };
    assert_eq!(
        build_suggestions("yt", &options)[1].action,
        Action::Fill("yt ".into())
    );
    let rows = build_suggestions("yt rust", &options);
    assert_eq!(rows[0].detail.as_deref(), Some("Search YouTube"));
    assert_eq!(
        rows[0].action,
        Action::Navigate("https://www.youtube.com/results?search_query=rust".into())
    );
    assert_eq!(rows[1].detail.as_deref(), Some("Search Google"));
}
