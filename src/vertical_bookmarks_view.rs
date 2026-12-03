//! Passive projection for the vertical bookmarks sidebar and narrow rail.

use std::collections::{BTreeSet, HashMap, HashSet};

use url::Url;

use crate::library::{BookmarkGroup, LibraryBookmark};

pub const RAIL_BOOKMARK_LIMIT: usize = 8;
pub const BOOKMARK_TILE_COLUMNS: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BookmarkTile<'a> {
    pub id: u64,
    pub label: &'a str,
    pub has_icon: bool,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BookmarkSidebarRow<'a> {
    Folder {
        id: u64,
        label: &'a str,
        depth: usize,
        expanded: bool,
    },
    Bookmark {
        id: u64,
        label: &'a str,
        tooltip: &'a str,
        depth: usize,
        has_icon: bool,
    },
    EmptyFolder {
        folder_id: u64,
        depth: usize,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerticalBookmarksView<'a> {
    pub tiles: Vec<BookmarkTile<'a>>,
    pub rows: Vec<BookmarkSidebarRow<'a>>,
    pub empty_hint: Option<&'static str>,
}

fn label(bookmark: &LibraryBookmark) -> &str {
    if bookmark.title.is_empty() {
        &bookmark.url
    } else {
        &bookmark.title
    }
}

fn has_icon(bookmark: &LibraryBookmark) -> bool {
    bookmark.icon.as_ref().is_some_and(|icon| !icon.is_empty())
}

fn web_url(address: &str) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.has_host()).then_some(url)
}

/// Build the passive view from a point-in-time bookmark state. Rail mode has
/// no folder rows and no view if there are no loose bookmarks. Supplied folder
/// expansion and the current page are read-only inputs.
pub fn vertical_bookmarks_view<'a>(
    bookmarks: &'a [LibraryBookmark],
    groups: &'a [BookmarkGroup],
    expanded: &BTreeSet<u64>,
    active_url: Option<&str>,
    rail: bool,
) -> Option<VerticalBookmarksView<'a>> {
    let mut bookmarks_by_group: HashMap<_, Vec<_>> = HashMap::new();
    for bookmark in bookmarks {
        if !rail || bookmark.group_id.is_none() {
            bookmarks_by_group
                .entry(bookmark.group_id)
                .or_default()
                .push(bookmark);
        }
    }
    for siblings in bookmarks_by_group.values_mut() {
        siblings.sort_by_key(|bookmark| bookmark.position);
    }
    let loose = bookmarks_by_group
        .get(&None)
        .map(Vec::as_slice)
        .unwrap_or_default();
    if rail && loose.is_empty() {
        return None;
    }
    let active_url = if rail {
        None
    } else {
        active_url.and_then(web_url)
    };
    let tiles = loose
        .iter()
        .take(if rail {
            RAIL_BOOKMARK_LIMIT
        } else {
            usize::MAX
        })
        .map(|bookmark| BookmarkTile {
            id: bookmark.id,
            label: label(bookmark),
            has_icon: has_icon(bookmark),
            active: active_url.as_ref().is_some_and(|active| {
                web_url(&bookmark.url).is_some_and(|url| {
                    url.host_str() == active.host_str() && url.port() == active.port()
                })
            }),
        })
        .collect();
    if rail {
        return Some(VerticalBookmarksView {
            tiles,
            rows: Vec::new(),
            empty_hint: None,
        });
    }

    let mut groups_by_parent: HashMap<_, Vec<_>> = HashMap::new();
    for group in groups {
        groups_by_parent
            .entry(group.parent_id)
            .or_default()
            .push(group);
    }
    for siblings in groups_by_parent.values_mut() {
        siblings.sort_by_key(|group| group.position);
    }

    enum Next<'a> {
        Folder(&'a BookmarkGroup, usize),
        Bookmark(&'a LibraryBookmark, usize),
    }
    let mut next: Vec<_> = groups_by_parent
        .get(&None)
        .into_iter()
        .flatten()
        .rev()
        .map(|group| Next::Folder(group, 0))
        .collect();
    let mut seen_groups = HashSet::new();
    let mut rows = Vec::new();
    while let Some(item) = next.pop() {
        match item {
            Next::Bookmark(bookmark, depth) => rows.push(BookmarkSidebarRow::Bookmark {
                id: bookmark.id,
                label: label(bookmark),
                tooltip: &bookmark.url,
                depth,
                has_icon: has_icon(bookmark),
            }),
            Next::Folder(group, depth) => {
                // Do not revisit malformed duplicate IDs or loops.
                if !seen_groups.insert(group.id) {
                    continue;
                }
                let is_expanded = expanded.contains(&group.id);
                rows.push(BookmarkSidebarRow::Folder {
                    id: group.id,
                    label: &group.name,
                    depth,
                    expanded: is_expanded,
                });
                if !is_expanded {
                    continue;
                }

                let child_depth = depth.saturating_add(1);
                let children = groups_by_parent.get(&Some(group.id));
                let inside = bookmarks_by_group.get(&Some(group.id));
                if children.is_none() && inside.is_none() {
                    rows.push(BookmarkSidebarRow::EmptyFolder {
                        folder_id: group.id,
                        depth: child_depth,
                    });
                }
                // The reference displays folders before bookmarks independently
                // of their relative positions; each group is sorted separately.
                next.extend(
                    inside
                        .into_iter()
                        .flatten()
                        .rev()
                        .map(|bookmark| Next::Bookmark(bookmark, child_depth)),
                );
                next.extend(
                    children
                        .into_iter()
                        .flatten()
                        .rev()
                        .map(|child| Next::Folder(child, child_depth)),
                );
            }
        }
    }

    Some(VerticalBookmarksView {
        tiles,
        rows,
        empty_hint: (bookmarks.is_empty() && groups.is_empty())
            .then_some("Press Ctrl D to bookmark a page"),
    })
}
