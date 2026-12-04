mod bookmarks;
mod bookmarks_html;
mod browser_import;
mod downloads;
mod highlights;
mod history;
mod storage;

use serde::{Deserialize, Serialize};

pub use crate::link_check::{LinkCheck, LinkState};
pub use crate::privacy::permissions::{
    PERMISSION_LABELS, PermissionDecision, PermissionPrompt, QuietMode, SitePermission,
    is_app_link_permission, quiet_notification_request,
};
pub use crate::reading_library::ReadingLibrary;
pub use crate::reading_list::*;
pub use crate::task_snapshot::{BackgroundTask, TaskKind, TaskRow, TaskSnapshot as TaskList};
pub use bookmarks::*;
pub use bookmarks_html::*;
pub use browser_import::*;
pub use downloads::*;
pub use highlights::*;
pub use history::*;
pub use storage::*;

/// Browser-scope internal `sc://` pages (`vpn` is out of scope for the Rust rewrite).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InternalPage {
    Settings,
    Ai,
    Assistant,
    History,
    Bookmarks,
    Passwords,
    Downloads,
    Blocker,
    Tasks,
    Watching,
    Archive,
    Highlights,
    Reading,
    Briefs,
    Focus,
    Flags,
}

impl InternalPage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Ai => "ai",
            Self::Assistant => "assistant",
            Self::History => "history",
            Self::Bookmarks => "bookmarks",
            Self::Passwords => "passwords",
            Self::Downloads => "downloads",
            Self::Blocker => "blocker",
            Self::Tasks => "tasks",
            Self::Watching => "watching",
            Self::Archive => "archive",
            Self::Highlights => "highlights",
            Self::Reading => "reading",
            Self::Briefs => "briefs",
            Self::Focus => "focus",
            Self::Flags => "flags",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        INTERNAL_PAGES
            .into_iter()
            .find(|page| page.as_str() == name)
    }
}

pub const INTERNAL_PAGES: [InternalPage; 16] = [
    InternalPage::Settings,
    InternalPage::Ai,
    InternalPage::Assistant,
    InternalPage::History,
    InternalPage::Bookmarks,
    InternalPage::Passwords,
    InternalPage::Downloads,
    InternalPage::Blocker,
    InternalPage::Tasks,
    InternalPage::Watching,
    InternalPage::Archive,
    InternalPage::Highlights,
    InternalPage::Reading,
    InternalPage::Briefs,
    InternalPage::Focus,
    InternalPage::Flags,
];

pub fn is_internal_page(name: &str) -> bool {
    InternalPage::parse(name).is_some()
}

/// A site installed with its own window and system shortcut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebApp {
    pub id: String,
    pub name: String,
    pub url: String,
}

/// Browser-scope background task kinds (`code` and `cloud` are out of scope).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundTaskKind {
    Brief,
    Download,
}
