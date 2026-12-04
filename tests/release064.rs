//! Browser-scope fixtures from the original release 0.6.4 suite.
use scterra::{
    omnibox::{
        Action, Kind, OpenTab, Options, Scope, build_suggestions, complete_domain, scope_from_input,
    },
    profile::Bookmark,
    tab_tools::{
        overlay::{Tooltip, tooltip_box, tooltip_size},
        tabs::{PageRect, TabState, tree_folds},
    },
    units::convert_units,
};

#[test]
fn unit_conversion_and_omnibox_result() {
    for (input, expected) in [
        ("5 km in miles", "3.10686 mi"),
        ("5km to mi", "3.10686 mi"),
        ("30 c to f", "86 °F"),
        ("100 fahrenheit in celsius", "37.7778 °C"),
        ("2.5 kg in lb", "5.51156 lb"),
        ("1 GiB to MB", "1073.74 MB"),
        ("100 km/h to mph", "62.1371 mph"),
        ("2 fl oz to ml", "59.1471 ml"),
        ("2*3 ft to m", "1.8288 m"),
    ] {
        assert_eq!(convert_units(input).unwrap().text, expected, "{input}");
    }
    for input in [
        "5 km in kg",
        "time in tokyo",
        "weather in sydney",
        "5 apples to pears",
        "km to mi",
    ] {
        assert!(convert_units(input).is_none(), "{input}");
    }
    assert_eq!(convert_units("5km to mi").unwrap().answer, "3.10686");
    let rows = build_suggestions("5 km in miles", &Options::default());
    assert_eq!(rows[1].kind, Kind::Calculate);
    assert_eq!(rows[1].title, "5 km in miles = 3.10686 mi");
    assert_eq!(rows[1].action, Action::Copy("3.10686".into()));
}

#[test]
fn address_bar_scopes_and_domain_completion() {
    assert_eq!(
        scope_from_input("@bookmarks rust"),
        Some((Scope::Bookmarks, "rust"))
    );
    assert_eq!(scope_from_input("@h "), Some((Scope::History, "")));
    assert_eq!(
        scope_from_input("@ai what is a monad"),
        Some((Scope::Ai, "what is a monad"))
    );
    for input in ["@bookmarks", "@x hi", "rust @tabs "] {
        assert_eq!(scope_from_input(input), None);
    }
    let rows = build_suggestions("@", &Options::default());
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["@bookmarks", "@history", "@tabs"]
    );
    let rows = build_suggestions(
        "@t",
        &Options {
            assistant_ready: true,
            ..Options::default()
        },
    );
    assert_eq!(
        rows.iter().map(|row| &row.action).collect::<Vec<_>>(),
        [&Action::Scope(Scope::Tabs)]
    );
    let bookmarks = [
        Bookmark {
            url: "https://rust-lang.org/".into(),
            title: "Rust".into(),
        },
        Bookmark {
            url: "https://go.dev/".into(),
            title: "Go".into(),
        },
    ];
    let rows = build_suggestions(
        "rust",
        &Options {
            bookmarks: &bookmarks,
            search_suggestions: &["rust book"],
            scope: Some(Scope::Bookmarks),
            ..Options::default()
        },
    );
    assert_eq!(
        rows.iter().map(|row| row.kind).collect::<Vec<_>>(),
        [Kind::Bookmark]
    );
    let tabs = [
        OpenTab {
            id: 1,
            url: "https://site1.test/",
            title: "Site 1",
        },
        OpenTab {
            id: 2,
            url: "https://site2.test/",
            title: "Site 2",
        },
    ];
    let rows = build_suggestions(
        "",
        &Options {
            tabs: &tabs,
            active_tab: Some(1),
            scope: Some(Scope::Tabs),
            ..Options::default()
        },
    );
    assert_eq!(
        rows.iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Site 2"]
    );
    assert_eq!(
        complete_domain("Example").as_deref(),
        Some("https://www.example.com/")
    );
    assert_eq!(complete_domain("example.org"), None);
    assert_eq!(complete_domain("two words"), None);
}

#[test]
fn tab_tree_folding_hides_descendants_only() {
    fn tab(id: u64, depth: u8, collapsed: bool) -> TabState {
        TabState {
            id,
            depth,
            collapsed,
            ..TabState::default()
        }
    }
    let folds = tree_folds(&[
        tab(1, 0, false),
        tab(2, 1, true),
        tab(3, 2, false),
        tab(4, 2, false),
        tab(5, 1, false),
        tab(6, 0, false),
    ]);
    assert_eq!(folds.parents, [1, 2].into_iter().collect());
    assert_eq!(folds.hidden, [3, 4].into_iter().collect());
    assert_eq!(folds.counts.get(&2), Some(&2));
    assert!(
        tree_folds(&[tab(1, 0, true), tab(2, 0, false)])
            .hidden
            .is_empty()
    );
}

#[test]
fn tooltip_is_centred_beside_tab_and_wraps_long_text() {
    let tooltip = Tooltip {
        anchor: PageRect {
            x: 8,
            y: 100,
            width: 200,
            height: 36,
        },
        label: "A page",
        detail: Some("site.test · 80 MB memory"),
        shortcut: None,
        beside_anchor: true,
        wrap: false,
        image: false,
    };
    let rect = tooltip_box(&tooltip);
    assert_eq!(rect.x, 214);
    assert!((f64::from(rect.y) + f64::from(rect.height) / 2.0 - 118.0).abs() < 0.5);
    let short = "x".repeat(40);
    let long = "x".repeat(400);
    assert!(
        tooltip_size(&Tooltip {
            label: &long,
            detail: None,
            wrap: true,
            ..tooltip
        })
        .1 > tooltip_size(&Tooltip {
            label: &short,
            detail: None,
            wrap: true,
            ..tooltip
        })
        .1
    );
}
