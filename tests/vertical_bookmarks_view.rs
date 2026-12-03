use std::collections::BTreeSet;

use scterra::library::{BookmarkGroup, LibraryBookmark};
use scterra::vertical_bookmarks_view::{
    BOOKMARK_TILE_COLUMNS, BookmarkSidebarRow, RAIL_BOOKMARK_LIMIT, vertical_bookmarks_view,
};

fn bookmark(
    id: u64,
    position: usize,
    group_id: Option<u64>,
    title: &str,
    url: &str,
) -> LibraryBookmark {
    LibraryBookmark {
        id,
        url: url.into(),
        title: title.into(),
        created_at: 0,
        group_id,
        position,
        icon: None,
    }
}

fn folder(id: u64, position: usize, parent_id: Option<u64>, name: &str) -> BookmarkGroup {
    BookmarkGroup {
        id,
        name: name.into(),
        position,
        parent_id,
    }
}

#[test]
fn rail_shows_only_the_first_eight_loose_bookmarks_in_position_order() {
    let mut bookmarks: Vec<_> = (1..=10)
        .rev()
        .map(|id| bookmark(id, id as usize, None, "Loose", "https://example.test/"))
        .collect();
    bookmarks.push(bookmark(
        11,
        0,
        Some(12),
        "Nested",
        "https://example.test/nested",
    ));
    let groups = [folder(12, 0, None, "Folder")];
    let rail = vertical_bookmarks_view(
        &bookmarks,
        &groups,
        &BTreeSet::from([12]),
        Some("https://example.test/"),
        true,
    )
    .unwrap();
    assert_eq!(RAIL_BOOKMARK_LIMIT, 8);
    assert_eq!(BOOKMARK_TILE_COLUMNS, 4);
    assert_eq!(
        rail.tiles.iter().map(|tile| tile.id).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert!(rail.tiles.iter().all(|tile| !tile.active));
    assert!(rail.rows.is_empty());
    assert_eq!(rail.empty_hint, None);
    assert!(
        vertical_bookmarks_view(&bookmarks[10..], &groups, &BTreeSet::new(), None, true).is_none()
    );
}

#[test]
fn loose_tiles_keep_equal_positions_stable_and_label_from_title_or_url() {
    let mut bookmarks = [
        bookmark(2, 1, None, "", "https://example.test/fallback"),
        bookmark(1, 1, None, "First title", "https://example.test/title"),
        bookmark(3, 0, None, "Earlier", "https://elsewhere.test/"),
    ];
    bookmarks[1].icon = Some("opaque already available icon".into());
    bookmarks[2].icon = Some(String::new());
    let view = vertical_bookmarks_view(&bookmarks, &[], &BTreeSet::new(), None, false).unwrap();
    assert_eq!(
        view.tiles.iter().map(|tile| tile.id).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    assert_eq!(view.tiles[1].label, "https://example.test/fallback");
    assert_eq!(view.tiles[2].label, "First title");
    assert!(!view.tiles[0].has_icon);
    assert!(view.tiles[2].has_icon);
}

#[test]
fn expansion_projects_nested_folders_before_loose_folder_rows_and_preserves_depth() {
    let bookmarks = [
        bookmark(51, 0, Some(10), "", "https://example.test/top"),
        bookmark(
            52,
            0,
            Some(11),
            "Nested article",
            "https://example.test/nested",
        ),
    ];
    let groups = [
        folder(12, 3, Some(10), "Empty"),
        folder(10, 1, None, "Projects"),
        folder(11, 2, Some(10), "Research"),
        folder(20, 0, None, "First folder"),
    ];
    let view = vertical_bookmarks_view(
        &bookmarks,
        &groups,
        &BTreeSet::from([10, 11, 12]),
        None,
        false,
    )
    .unwrap();
    assert!(view.tiles.is_empty());
    assert_eq!(
        view.rows,
        [
            BookmarkSidebarRow::Folder {
                id: 20,
                label: "First folder",
                depth: 0,
                expanded: false
            },
            BookmarkSidebarRow::Folder {
                id: 10,
                label: "Projects",
                depth: 0,
                expanded: true
            },
            BookmarkSidebarRow::Folder {
                id: 11,
                label: "Research",
                depth: 1,
                expanded: true
            },
            BookmarkSidebarRow::Bookmark {
                id: 52,
                label: "Nested article",
                tooltip: "https://example.test/nested",
                depth: 2,
                has_icon: false
            },
            BookmarkSidebarRow::Folder {
                id: 12,
                label: "Empty",
                depth: 1,
                expanded: true
            },
            BookmarkSidebarRow::EmptyFolder {
                folder_id: 12,
                depth: 2
            },
            BookmarkSidebarRow::Bookmark {
                id: 51,
                label: "https://example.test/top",
                tooltip: "https://example.test/top",
                depth: 1,
                has_icon: false
            },
        ]
    );
}

#[test]
fn collapsed_folders_hide_their_descendants_even_if_individually_expanded() {
    let bookmarks = [bookmark(11, 0, Some(2), "Hidden", "https://example.test/")];
    let groups = [
        folder(1, 0, None, "Closed"),
        folder(2, 0, Some(1), "Nested"),
    ];
    let view =
        vertical_bookmarks_view(&bookmarks, &groups, &BTreeSet::from([2]), None, false).unwrap();
    assert_eq!(
        view.rows,
        [BookmarkSidebarRow::Folder {
            id: 1,
            label: "Closed",
            depth: 0,
            expanded: false
        },]
    );
}

#[test]
fn highlights_the_same_web_host_and_port_without_activating_local_or_internal_urls() {
    let bookmarks = [
        bookmark(1, 0, None, "Same host", "https://EXAMPLE.test:443/a"),
        bookmark(2, 1, None, "Another service", "https://example.test:8443/"),
        bookmark(3, 2, None, "Subdomain", "https://www.example.test/"),
        bookmark(4, 3, None, "File", "file:///synthetic/"),
        bookmark(5, 4, None, "Internal", "sc://bookmarks/"),
    ];
    let expanded = BTreeSet::new();
    let view = vertical_bookmarks_view(
        &bookmarks,
        &[],
        &expanded,
        Some("http://example.test/b"),
        false,
    )
    .unwrap();
    assert_eq!(
        view.tiles
            .iter()
            .filter(|tile| tile.active)
            .map(|tile| tile.id)
            .collect::<Vec<_>>(),
        [1]
    );
    for url in ["file:///synthetic/", "sc://bookmarks/", "not a URL"] {
        let view = vertical_bookmarks_view(&bookmarks, &[], &expanded, Some(url), false).unwrap();
        assert!(view.tiles.iter().all(|tile| !tile.active));
    }
}

#[test]
fn expands_a_reachable_folder_once_and_ignores_unreachable_malformed_data() {
    let groups = [
        folder(1, 0, None, "Only root"),
        folder(2, 0, Some(1), "Child"),
        folder(1, 0, Some(2), "Back edge"),
        folder(4, 0, Some(9), "Orphan"),
        folder(7, 0, Some(7), "Self loop"),
    ];
    let expanded = BTreeSet::from([1, 2, 4, 7]);
    let view = vertical_bookmarks_view(&[], &groups, &expanded, None, false).unwrap();
    assert_eq!(
        view.rows,
        [
            BookmarkSidebarRow::Folder {
                id: 1,
                label: "Only root",
                depth: 0,
                expanded: true
            },
            BookmarkSidebarRow::Folder {
                id: 2,
                label: "Child",
                depth: 1,
                expanded: true
            },
        ]
    );
    assert_eq!(view.empty_hint, None);
}

#[test]
fn empty_full_sidebar_keeps_the_help_text_while_empty_rail_is_absent() {
    let expanded = BTreeSet::new();
    assert!(vertical_bookmarks_view(&[], &[], &expanded, None, true).is_none());
    let view = vertical_bookmarks_view(&[], &[], &expanded, None, false).unwrap();
    assert_eq!(view.empty_hint, Some("Press Ctrl D to bookmark a page"));
    assert!(view.rows.is_empty() && view.tiles.is_empty());
}
