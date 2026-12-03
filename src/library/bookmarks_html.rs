use crate::bookmarks_html::{self, ExportBookmark, ExportFolder};

use super::{BookmarkGroup, LibraryBookmark};

pub use crate::bookmarks_html::{ImportedBookmark, MAX_BOOKMARK_FILE_BYTES};

pub fn bookmarks_html(
    bookmarks: &[LibraryBookmark],
    folders: &[BookmarkGroup],
    now: u64,
) -> String {
    let bookmarks: Vec<_> = bookmarks
        .iter()
        .map(|entry| ExportBookmark {
            url: &entry.url,
            title: &entry.title,
            created_at: entry.created_at as i64,
            group_id: entry.group_id.map(|id| id as i64),
            position: entry.position as i64,
        })
        .collect();
    let folders: Vec<_> = folders
        .iter()
        .map(|entry| ExportFolder {
            id: entry.id as i64,
            name: &entry.name,
            parent_id: entry.parent_id.map(|id| id as i64),
            position: entry.position as i64,
        })
        .collect();
    bookmarks_html::bookmarks_html(&bookmarks, &folders, now as i64)
}

pub use crate::bookmarks_html::parse_bookmarks_html;
