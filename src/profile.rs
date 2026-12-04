use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::native_theme::Theme;
use crate::navigation::{NEW_TAB, SEARCH_ENGINES, is_web, openable, valid_search_template};
use crate::sidebar_sites::{MAX_SIDEBAR_SITES, SidebarSite};

const MAX_HISTORY: usize = 10_000;
const MAX_TABS: usize = 200;

pub const DEFAULT_SIDEBAR_WIDTH: i32 = 240;
pub const MIN_SIDEBAR_WIDTH: i32 = 180;
pub const MAX_SIDEBAR_WIDTH: i32 = 400;

pub const DEFAULT_SIDEBAR_SITE_WIDTH: i32 = 400;
pub const MIN_SIDEBAR_SITE_WIDTH: i32 = 280;
pub const MAX_SIDEBAR_SITE_WIDTH: i32 = 720;

fn default_sidebar_width() -> i32 {
    DEFAULT_SIDEBAR_WIDTH
}

fn is_default_sidebar_width(width: &i32) -> bool {
    *width == DEFAULT_SIDEBAR_WIDTH
}

fn default_sidebar_site_width() -> i32 {
    DEFAULT_SIDEBAR_SITE_WIDTH
}

fn is_default_sidebar_site_width(width: &i32) -> bool {
    *width == DEFAULT_SIDEBAR_SITE_WIDTH
}

fn is_default_new_tab(config: &crate::page_tools::newtab::NewTabConfig) -> bool {
    *config == crate::page_tools::newtab::NewTabConfig::default()
}

fn deserialize_new_tab<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<crate::page_tools::newtab::NewTabConfig, D::Error> {
    let raw = serde_json::Value::deserialize(deserializer)?;
    Ok(crate::page_tools::newtab::NewTabConfig::from_settings(raw).unwrap_or_default())
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub search_template: String,
    pub address_autofill: bool,
    pub theme: Theme,
    pub vertical_tabs: bool,
    pub sidebar_collapsed: bool,
    #[serde(
        default = "default_sidebar_width",
        skip_serializing_if = "is_default_sidebar_width"
    )]
    pub sidebar_width: i32,
    pub sidebar_sites: Vec<SidebarSite>,
    #[serde(
        default = "default_sidebar_site_width",
        skip_serializing_if = "is_default_sidebar_site_width"
    )]
    pub sidebar_site_width: i32,
    pub bookmarks_bar: bool,
    pub restore_session: bool,
    pub strip_tracking: bool,
    pub privacy: crate::privacy::PrivacySettings,
    pub global_privacy_control: bool,
    pub site_appearance: crate::site_tweaks::SiteAppearance,
    #[serde(
        default,
        alias = "newTab",
        deserialize_with = "deserialize_new_tab",
        skip_serializing_if = "is_default_new_tab"
    )]
    pub new_tab: crate::page_tools::newtab::NewTabConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<String>,
    /// "Open these pages" when scTerra starts, as the original's `startup: 'pages'`.
    pub open_startup_pages: bool,
    pub startup_pages: Vec<String>,
    /// Where Home and Alt Home go; empty for the new tab page.
    pub home_page: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_template: SEARCH_ENGINES[0].1.into(),
            address_autofill: true,
            theme: Theme::System,
            vertical_tabs: true,
            sidebar_collapsed: false,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            sidebar_sites: Vec::new(),
            sidebar_site_width: DEFAULT_SIDEBAR_SITE_WIDTH,
            bookmarks_bar: true,
            restore_session: true,
            strip_tracking: true,
            privacy: crate::privacy::PrivacySettings {
                https_only: true,
                ..Default::default()
            },
            global_privacy_control: true,
            site_appearance: Default::default(),
            new_tab: Default::default(),
            flags: Vec::new(),
            open_startup_pages: false,
            startup_pages: Vec::new(),
            home_page: String::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub count: u32,
    pub last_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Download {
    pub id: u32,
    pub url: String,
    pub name: String,
    pub path: String,
    pub received: u64,
    pub total: Option<u64>,
    pub status: DownloadStatus,
    #[serde(default)]
    pub changed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<u64>,
    /// Opens the file once it finishes, as asked from sc://downloads.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_when_done: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum DownloadStatus {
    Running,
    Paused,
    Complete,
    Cancelled,
    Interrupted,
}

impl DownloadStatus {
    pub fn active(self) -> bool {
        matches!(self, Self::Running | Self::Paused)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub workspace: u64,
    pub zoom: f64,
}

impl Default for SavedTab {
    fn default() -> Self {
        Self {
            url: NEW_TAB.into(),
            title: "New tab".into(),
            pinned: false,
            workspace: 0,
            zoom: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<SavedTab>,
    pub active: usize,
    pub split: Option<[usize; 2]>,
    pub size: Option<[i32; 2]>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Workspace {
    pub id: u64,
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub focus: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<crate::tab_tools::schedule::WorkspaceSchedule>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Personal".into(),
            focus: false,
            schedule: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Data {
    pub settings: Settings,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<Visit>,
    pub downloads: Vec<Download>,
    pub library: crate::library::LibraryData,
    pub windows: Vec<Session>,
    pub workspaces: Vec<Workspace>,
    pub tab_utilities: crate::tab_tools::state::TabUtilities,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            bookmarks: Vec::new(),
            history: Vec::new(),
            downloads: Vec::new(),
            library: crate::library::LibraryData::default(),
            windows: Vec::new(),
            workspaces: vec![Workspace::default()],
            tab_utilities: Default::default(),
        }
    }
}

pub struct Profile {
    pub data: Data,
    pub reader_articles: crate::page_tools::reader::ReaderArticles,
    directory: Option<PathBuf>,
    _lease: Option<File>,
    dirty: bool,
}

impl Profile {
    pub fn open(directory: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&directory)?;
        let lease = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(directory.join(".lock"))?;
        lease.try_lock()?;
        let mut data: Data = match File::open(directory.join("profile.json")) {
            Ok(file) => serde_json::from_reader(BufReader::new(file))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Data::default(),
            Err(error) => return Err(error),
        };
        if data.settings.flags.is_empty()
            && let Ok(file) = File::open(directory.join("flags.json"))
            && let Ok(flags) = serde_json::from_reader::<_, Vec<String>>(BufReader::new(file))
        {
            data.settings.flags = flags;
        }
        data.validate();
        Ok(Self {
            data,
            reader_articles: Default::default(),
            directory: Some(directory),
            _lease: Some(lease),
            dirty: false,
        })
    }

    pub fn private(seed: &Data) -> Self {
        Self {
            data: Data {
                settings: Settings {
                    theme: Theme::Dark,
                    ..seed.settings.clone()
                },
                bookmarks: seed.bookmarks.clone(),
                library: crate::library::LibraryData {
                    bookmarks: seed.library.bookmarks.clone(),
                    ..Default::default()
                },
                ..Data::default()
            },
            reader_articles: Default::default(),
            directory: None,
            _lease: None,
            dirty: false,
        }
    }

    pub fn is_private(&self) -> bool {
        self.directory.is_none()
    }

    pub fn record_visit(&mut self, url: &str, title: &str) {
        let now = now_ms();
        if !self.is_private()
            && is_web(url)
            && crate::library::record_visit(&mut self.data.history, url, title, now)
        {
            self.data
                .library
                .reading
                .mark_visited(url, now as i64, false);
            self.data.history.truncate(MAX_HISTORY);
            self.changed();
        }
    }

    pub fn retitle_visit(&mut self, url: &str, title: &str) {
        if crate::library::update_visit_title(&mut self.data.history, url, title) {
            self.changed();
        }
    }

    pub fn toggle_bookmark(&mut self, url: &str, title: &str) {
        if !is_web(url) {
            return;
        }
        self.update_bookmarks(|bookmarks| bookmarks.toggle(url, title, now_ms()));
    }

    pub fn update_bookmarks(&mut self, update: impl FnOnce(&mut crate::library::Bookmarks)) {
        self.data.hydrate_bookmarks();
        update(&mut self.data.library.bookmarks);
        self.data.sync_bookmarks();
        self.changed();
    }

    pub fn import_bookmarks(&mut self, entries: Vec<crate::library::ImportedBookmark>) -> usize {
        let now = now_ms();
        let mut added = 0;
        self.update_bookmarks(|bookmarks| {
            let saved: std::collections::HashSet<_> = bookmarks
                .list()
                .into_iter()
                .map(|bookmark| bookmark.url)
                .collect();
            let mut seen = std::collections::HashSet::new();
            let fresh: Vec<_> = entries
                .into_iter()
                .filter(|entry| {
                    is_web(&entry.url)
                        && !saved.contains(&entry.url)
                        && seen.insert(entry.url.clone())
                })
                .collect();
            added = bookmarks.import_many(
                fresh
                    .iter()
                    .map(|entry| (entry.url.as_str(), entry.title.as_str())),
                now,
            );
            bookmarks.place_imported(&fresh, &seen);
        });
        added
    }

    pub fn import_visits(&mut self, entries: Vec<Visit>) -> usize {
        if self.is_private() {
            return 0;
        }
        let count = crate::library::import_history(
            &mut self.data.history,
            entries.into_iter().filter(|entry| is_web(&entry.url)),
        );
        // The import limit matches the history store's prior-browser limit.
        self.data.history.truncate(MAX_HISTORY);
        if count > 0 {
            self.changed();
        }
        count
    }

    pub fn create_workspace(&mut self, name: &str) -> Option<u64> {
        self.create_workspace_with_options(name, false, None)
    }

    pub fn create_workspace_with_options(
        &mut self,
        name: &str,
        focus: bool,
        schedule: Option<crate::tab_tools::schedule::WorkspaceSchedule>,
    ) -> Option<u64> {
        let name = name.trim();
        let schedule = schedule.filter(crate::tab_tools::schedule::WorkspaceSchedule::is_valid);
        if self.data.workspaces.len() >= 40 || !self.valid_workspace_name(name, None) {
            return None;
        }
        let id = self
            .data
            .workspaces
            .iter()
            .map(|workspace| workspace.id)
            .max()
            .unwrap_or_default()
            .checked_add(1)?;
        self.data.workspaces.push(Workspace {
            id,
            name: name.into(),
            focus,
            schedule,
        });
        self.changed();
        Some(id)
    }

    pub fn rename_workspace(&mut self, id: u64, name: &str) -> bool {
        let existing = self
            .data
            .workspaces
            .iter()
            .find(|workspace| workspace.id == id)
            .map(|workspace| (workspace.focus, workspace.schedule.clone()));
        let Some((focus, schedule)) = existing else {
            return false;
        };
        self.update_workspace(id, name, focus, schedule)
    }

    pub fn update_workspace(
        &mut self,
        id: u64,
        name: &str,
        focus: bool,
        schedule: Option<crate::tab_tools::schedule::WorkspaceSchedule>,
    ) -> bool {
        let name = name.trim();
        let schedule = schedule.filter(crate::tab_tools::schedule::WorkspaceSchedule::is_valid);
        if !self.valid_workspace_name(name, Some(id)) {
            return false;
        }
        let Some(workspace) = self
            .data
            .workspaces
            .iter_mut()
            .find(|workspace| workspace.id == id)
        else {
            return false;
        };
        if workspace.name != name || workspace.focus != focus || workspace.schedule != schedule {
            workspace.name = name.into();
            workspace.focus = focus;
            workspace.schedule = schedule;
            self.changed();
        }
        true
    }

    pub fn remove_workspace(&mut self, id: u64) -> bool {
        if id == 0 {
            return false;
        }
        let Some(index) = self
            .data
            .workspaces
            .iter()
            .position(|workspace| workspace.id == id)
        else {
            return false;
        };
        self.data.workspaces.remove(index);
        for tab in self
            .data
            .windows
            .iter_mut()
            .flat_map(|session| &mut session.tabs)
        {
            if tab.workspace == id {
                tab.workspace = 0;
            }
        }
        self.changed();
        true
    }

    fn valid_workspace_name(&self, name: &str, editing: Option<u64>) -> bool {
        !name.is_empty()
            && name.chars().count() <= 40
            && !name.chars().any(char::is_control)
            && !self.data.workspaces.iter().any(|workspace| {
                Some(workspace.id) != editing && workspace.name.eq_ignore_ascii_case(name)
            })
    }

    pub fn changed(&mut self) {
        self.dirty = true;
    }

    pub fn flush(&mut self) -> io::Result<()> {
        if self.dirty
            && let Some(directory) = self.directory.as_deref()
        {
            write_atomic(directory, &self.data)?;
            self.dirty = false;
        }
        Ok(())
    }
}

impl Data {
    fn hydrate_bookmarks(&mut self) {
        self.library.bookmarks.import_many(
            self.bookmarks
                .iter()
                .map(|bookmark| (bookmark.url.as_str(), bookmark.title.as_str())),
            0,
        );
    }

    fn sync_bookmarks(&mut self) {
        self.bookmarks = self
            .library
            .bookmarks
            .list()
            .into_iter()
            .map(|bookmark| Bookmark {
                title: bookmark.title,
                url: bookmark.url,
            })
            .collect();
    }

    fn validate(&mut self) {
        let mut seen_sites = std::collections::HashSet::new();
        self.settings
            .sidebar_sites
            .retain(|site| site.is_valid() && seen_sites.insert(site.url.clone()));
        self.settings.sidebar_sites.truncate(MAX_SIDEBAR_SITES);
        self.settings.sidebar_width = self
            .settings
            .sidebar_width
            .clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH);
        self.settings.sidebar_site_width = self
            .settings
            .sidebar_site_width
            .clamp(MIN_SIDEBAR_SITE_WIDTH, MAX_SIDEBAR_SITE_WIDTH);
        if !valid_search_template(&self.settings.search_template) {
            self.settings.search_template = Settings::default().search_template;
        }
        self.settings.site_appearance.validate();
        if !self.settings.new_tab.valid() {
            self.settings.new_tab = Default::default();
        }
        let mut seen_flags = std::collections::HashSet::new();
        self.settings.flags.retain(|flag| {
            crate::privacy::containers::BROWSER_FLAGS
                .iter()
                .any(|known| known.id == flag)
                && seen_flags.insert(flag.clone())
        });
        // As the original's checks: web addresses only, at most MAX_STARTUP_PAGES, no repeats.
        let mut seen_pages = std::collections::HashSet::new();
        self.settings.startup_pages.retain(|page| {
            crate::settings::is_web_address(page) && seen_pages.insert(page.clone())
        });
        self.settings
            .startup_pages
            .truncate(crate::settings::MAX_STARTUP_PAGES);
        if !self.settings.home_page.is_empty()
            && !crate::settings::is_web_address(&self.settings.home_page)
        {
            self.settings.home_page.clear();
        }
        self.bookmarks.retain(|bookmark| is_web(&bookmark.url));
        self.hydrate_bookmarks();
        self.sync_bookmarks();
        self.history.retain(|visit| is_web(&visit.url));
        self.history.truncate(MAX_HISTORY);
        for download in &mut self.downloads {
            if download.status.active() {
                download.status = DownloadStatus::Interrupted;
            }
        }
        self.library.downloads.mark_interrupted();
        let mut ids = std::collections::HashSet::new();
        self.workspaces
            .retain(|workspace| !workspace.name.trim().is_empty() && ids.insert(workspace.id));
        for workspace in &mut self.workspaces {
            workspace.schedule = workspace
                .schedule
                .take()
                .filter(crate::tab_tools::schedule::WorkspaceSchedule::is_valid);
        }
        if ids.insert(0) {
            self.workspaces.insert(0, Workspace::default());
        }
        for session in &mut self.windows {
            session.tabs.truncate(MAX_TABS);
            for tab in &mut session.tabs {
                if !openable(&tab.url) {
                    *tab = SavedTab::default();
                }
                if !ids.contains(&tab.workspace) {
                    tab.workspace = 0;
                }
                if !(-5.0..=5.0).contains(&tab.zoom) {
                    tab.zoom = 0.0;
                }
            }
            session.active = session.active.min(session.tabs.len().saturating_sub(1));
            session.split = session.split.filter(|[left, right]| {
                left != right && *left < session.tabs.len() && *right < session.tabs.len()
            });
        }
    }
}

fn write_atomic(directory: &Path, data: &Data) -> io::Result<()> {
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(temporary.as_file_mut(), data)?;
    temporary.as_file().sync_all()?;
    temporary.persist(directory.join("profile.json"))?;
    Ok(())
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads_with_a_single_writer() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().to_owned();
        let mut profile = Profile::open(path.clone()).unwrap();
        assert!(Profile::open(path.clone()).is_err());
        profile.record_visit("https://example.org/", "Example");
        profile.record_visit("sc://newtab/", "New tab");
        profile.record_visit("https://example.org/", "");
        profile.toggle_bookmark("https://example.org/", "Example");
        profile.flush().unwrap();
        let expected = profile.data.clone();
        drop(profile);
        let loaded = Profile::open(path).unwrap();
        assert_eq!(loaded.data, expected);
        assert_eq!(loaded.data.history[0].count, 2);
        assert_eq!(loaded.data.history[0].title, "Example");
    }

    #[test]
    fn private_profile_has_readable_bookmarks_and_no_persistent_history() {
        let directory = tempfile::tempdir().unwrap();
        let mut normal = Profile::open(directory.path().to_owned()).unwrap();
        normal.toggle_bookmark("https://example.com/", "Example");
        normal.record_visit("https://example.com/", "Example");
        normal.flush().unwrap();
        let mut private = Profile::private(&normal.data);
        assert!(private.is_private());
        assert_eq!(private.data.bookmarks.len(), 1);
        private.toggle_bookmark("https://example.org/", "Private bookmark");
        private.record_visit("https://example.org/", "Private visit");
        private.flush().unwrap();
        assert!(private.data.history.is_empty());
        assert_eq!(normal.data.bookmarks.len(), 1);
        assert_eq!(normal.data.history.len(), 1);
    }
}
