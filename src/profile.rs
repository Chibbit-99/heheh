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

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Settings {
    pub search_template: String,
    pub address_autofill: bool,
    pub theme: Theme,
    pub vertical_tabs: bool,
    pub sidebar_collapsed: bool,
    pub sidebar_sites: Vec<SidebarSite>,
    pub bookmarks_bar: bool,
    pub restore_session: bool,
    pub crash_reports: bool,
    pub usage_stats: bool,
    pub hold_notifications: bool,
    pub strip_tracking: bool,
    pub privacy: crate::privacy::PrivacySettings,
    pub global_privacy_control: bool,
    pub site_appearance: crate::site_tweaks::SiteAppearance,
    /// "Open these pages" when scTerra starts, as the original's `startup: 'pages'`.
    pub open_startup_pages: bool,
    pub startup_pages: Vec<String>,
    /// Where Home and Alt Home go; empty for the new tab page.
    pub home_page: String,
    pub shortcut_overrides: crate::tab_tools::shortcuts::ShortcutOverrides,
    pub recent_tab_order: bool,
    pub sidebar_width: i32,
    pub sidebar_site_width: i32,
}

// Preferences are untrusted persisted input, not a reason to discard an entire
// profile. As sanitizeSettings did, retain independently valid keys and use
// the browser's actual default (not T::default()) for malformed values.
impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(deserializer)?;
        let mut settings = Self::default();
        macro_rules! read {
            ($($field:ident),* $(,)?) => { $(
                if let Some(value) = raw.get(stringify!($field))
                    && let Ok(value) = serde_json::from_value(value.clone())
                { settings.$field = value; }
            )* };
        }
        read!(
            search_template,
            address_autofill,
            theme,
            vertical_tabs,
            sidebar_collapsed,
            bookmarks_bar,
            restore_session,
            crash_reports,
            usage_stats,
            hold_notifications,
            strip_tracking,
            global_privacy_control,
            site_appearance,
            open_startup_pages,
            home_page,
            shortcut_overrides,
            recent_tab_order,
            sidebar_width,
            sidebar_site_width
        );
        if let Some(privacy) = raw.get("privacy").filter(|value| value.is_object()) {
            // Nested defaults must come from Settings too: PrivacySettings's
            // generic default has https_only=false, unlike the browser default.
            read_preference(privacy, "https_only", &mut settings.privacy.https_only);
            read_preference(
                privacy,
                "tracking_protection",
                &mut settings.privacy.tracking_protection,
            );
            read_preference(privacy, "off_hosts", &mut settings.privacy.off_hosts);
            read_preference(privacy, "site_content", &mut settings.privacy.site_content);
            if let Some(blocker) = privacy.get("blocker").filter(|value| value.is_object()) {
                let target = &mut settings.privacy.blocker;
                read_preference(blocker, "enabled", &mut target.enabled);
                read_preference(blocker, "rules", &mut target.rules);
                read_preference(blocker, "messages", &mut target.messages);
                read_preference(blocker, "categories", &mut target.categories);
                read_preference(blocker, "categoryMode", &mut target.category_mode);
                read_preference(blocker, "allowlist", &mut target.allowlist);
            }
        }
        if let Some(pages) = raw
            .get("startup_pages")
            .and_then(serde_json::Value::as_array)
        {
            settings.startup_pages = pages
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(sites) = raw
            .get("sidebar_sites")
            .and_then(serde_json::Value::as_array)
        {
            settings.sidebar_sites = sites
                .iter()
                .filter_map(|value| serde_json::from_value(value.clone()).ok())
                .collect();
        }
        Ok(settings)
    }
}

fn read_preference<T: serde::de::DeserializeOwned>(
    raw: &serde_json::Value,
    key: &str,
    target: &mut T,
) {
    if let Some(value) = raw.get(key)
        && let Ok(value) = serde_json::from_value(value.clone())
    {
        *target = value;
    }
}

impl Settings {
    fn tracked_values(&self) -> std::collections::BTreeMap<String, serde_json::Value> {
        use serde_json::json;
        let appearance = json!(self.site_appearance);
        let values = json!({
            "searchEngine": self.search_template, "addressAutofill": self.address_autofill,
            "theme": self.theme, "tabLayout": if self.vertical_tabs { "vertical" } else { "horizontal" },
            "sidebarWidth": self.sidebar_width, "sidebarSiteWidth": self.sidebar_site_width,
            "verticalTabsCollapsed": self.sidebar_collapsed, "sidebarSites": self.sidebar_sites,
            "bookmarksBar": self.bookmarks_bar,
            "startup": if self.restore_session { "restore" } else if self.open_startup_pages { "pages" } else { "new-tab" },
            "startupPages": self.startup_pages, "homePage": self.home_page,
            "crashReports": self.crash_reports, "usageStats": self.usage_stats,
            "notificationQuiet": if self.hold_notifications { "always" } else { "never" },
            "cleanLinks": self.strip_tracking, "httpsOnly": self.privacy.https_only,
            "globalPrivacyControl": self.global_privacy_control,
            "shortcutOverrides": self.shortcut_overrides,
            "tabCycleOrder": if self.recent_tab_order { "recent" } else { "strip" },
            "siteCss": appearance["css"], "hiddenElements": appearance["hidden"],
        });
        values
            .as_object()
            .expect("settings object")
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_template: SEARCH_ENGINES[0].1.into(),
            address_autofill: true,
            theme: Theme::System,
            vertical_tabs: true,
            sidebar_collapsed: false,
            sidebar_sites: Vec::new(),
            bookmarks_bar: true,
            restore_session: true,
            crash_reports: false,
            usage_stats: false,
            hold_notifications: false,
            strip_tracking: true,
            privacy: crate::privacy::PrivacySettings {
                https_only: true,
                ..Default::default()
            },
            global_privacy_control: true,
            site_appearance: Default::default(),
            open_startup_pages: false,
            startup_pages: Vec::new(),
            home_page: String::new(),
            shortcut_overrides: Default::default(),
            recent_tab_order: false,
            sidebar_width: 240,
            sidebar_site_width: 400,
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
    /// Preserve a legacy repository's string ID through native actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_id: Option<String>,
    pub url: String,
    pub name: String,
    pub path: String,
    pub received: u64,
    pub total: Option<u64>,
    pub status: DownloadStatus,
    #[serde(default)]
    pub changed_ms: u64,
    /// Stable first-observed start time. Older profiles fall back to changed_ms.
    #[serde(default)]
    pub started_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<u64>,
    /// Opens the file once it finishes, as asked from sc://downloads.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_when_done: bool,
}

impl Download {
    /// CEF base::Time counts microseconds since 1601, unlike our Unix milliseconds.
    /// An unset/invalid engine value falls back to the first observed update.
    pub fn start_from_chromium(microseconds: i64, observed_ms: u64) -> u64 {
        microseconds
            .checked_sub(11_644_473_600_000_000)
            .and_then(|time| u64::try_from(time / 1_000).ok())
            .filter(|time| *time > 0)
            .unwrap_or(observed_ms)
    }

    pub fn repository_record(&self) -> crate::library::DownloadInfo {
        use crate::library::{DownloadInfo, DownloadState};
        DownloadInfo {
            id: self
                .repository_id
                .clone()
                .unwrap_or_else(|| format!("native:{}", self.id)),
            url: self.url.clone(),
            filename: self.name.clone(),
            path: self.path.clone(),
            received_bytes: self.received,
            total_bytes: self.total.unwrap_or_default(),
            state: match self.status {
                DownloadStatus::Running => DownloadState::Progressing,
                DownloadStatus::Paused => DownloadState::Paused,
                DownloadStatus::Complete => DownloadState::Completed,
                DownloadStatus::Cancelled => DownloadState::Cancelled,
                DownloadStatus::Interrupted => DownloadState::Interrupted,
            },
            started_at: self.started_at(),
            speed: self.speed,
            open_when_done: self.open_when_done,
        }
    }

    pub fn started_at(&self) -> u64 {
        if self.started_ms == 0 {
            self.changed_ms
        } else {
            self.started_ms
        }
    }

    /// Apply a CEF progress event without moving the start time or losing the
    /// user's open-on-completion choice. Returns whether to open the file now.
    pub fn update(&mut self, mut next: Self) -> bool {
        let open_now = self.status != next.status
            && self.open_when_done
            && next.status == DownloadStatus::Complete;
        next.repository_id.clone_from(&self.repository_id);
        next.started_ms = self.started_at();
        next.open_when_done = self.open_when_done && next.status.active();
        *self = next;
        open_now
    }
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

/// Normal (unmaximized) window geometry in device-independent screen pixels.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowBounds {
    /// Keep restored windows on a connected monitor, including monitors with
    /// negative origins. Use wide arithmetic for untrusted saved coordinates.
    pub fn fit_to(self, area: Self) -> Self {
        let width = self
            .width
            .clamp(540.min(area.width.max(1)), area.width.max(1));
        let height = self
            .height
            .clamp(360.min(area.height.max(1)), area.height.max(1));
        let x = i64::from(self.x).clamp(
            i64::from(area.x),
            i64::from(area.x) + i64::from(area.width.max(1) - width),
        );
        let y = i64::from(self.y).clamp(
            i64::from(area.y),
            i64::from(area.y) + i64::from(area.height.max(1) - height),
        );
        Self {
            x: x.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            y: y.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            width,
            height,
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
    pub bounds: Option<WindowBounds>,
    pub maximized: bool,
    pub split_ratio: Option<f64>,
}

impl Session {
    /// Window placement is independent of whether open tabs are restored.
    pub fn window_only(&self) -> Self {
        Self {
            size: self.size,
            bounds: self.bounds,
            maximized: self.maximized,
            split_ratio: self.split_ratio,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Workspace {
    pub id: u64,
    pub name: String,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Personal".into(),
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
    pub reporter: crate::reports::diagnostics::Reporter,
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
            reporter: Default::default(),
        }
    }
}

pub struct Profile {
    pub data: Data,
    pub reader_articles: crate::page_tools::reader::ReaderArticles,
    directory: Option<PathBuf>,
    _lease: Option<File>,
    dirty: bool,
    settings_snapshot: Settings,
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
        let mut imported = false;
        let mut data: Data = match File::open(directory.join("profile.json")) {
            Ok(file) => serde_json::from_reader(BufReader::new(file))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if directory.join("browser.db").try_exists()? {
                    let legacy =
                        crate::library::database::read_legacy(&directory.join("browser.db"))
                            .map_err(io::Error::other)?;
                    imported = true;
                    legacy
                } else {
                    Data::default()
                }
            }
            Err(error) => return Err(error),
        };
        data.validate();
        if imported {
            write_atomic(&directory, &data)?;
        }
        Ok(Self {
            settings_snapshot: data.settings.clone(),
            data,
            reader_articles: Default::default(),
            directory: Some(directory),
            _lease: Some(lease),
            dirty: false,
        })
    }

    pub fn private(seed: &Data) -> Self {
        let settings = Settings {
            theme: Theme::Dark,
            crash_reports: false,
            usage_stats: false,
            ..seed.settings.clone()
        };
        Self {
            settings_snapshot: settings.clone(),
            data: Data {
                settings,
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

    pub fn directory(&self) -> Option<&Path> {
        self.directory.as_deref()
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
        let name = name.trim();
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
        });
        self.changed();
        Some(id)
    }

    pub fn rename_workspace(&mut self, id: u64, name: &str) -> bool {
        let name = name.trim();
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
        if workspace.name != name {
            workspace.name = name.into();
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
        self.record_settings_changes_at(now_ms());
        self.dirty = true;
    }

    /// Original settings:changed-at semantics: accepted changes only, including
    /// resets, with one timestamp for all keys in a patch. Startup validation
    /// and unrelated history/session writes must not appear as user changes.
    pub fn record_settings_changes_at(&mut self, now: u64) {
        if self.settings_snapshot == self.data.settings {
            return;
        }
        let before = self.settings_snapshot.tracked_values();
        let after = self.data.settings.tracked_values();
        let mut saved = self.settings_changed_at();
        for (key, value) in after {
            if before.get(&key) != Some(&value) {
                saved.insert(key, now as f64);
            }
        }
        self.data
            .library
            .values
            .set("settings:changed-at", serde_json::json!(saved));
        self.settings_snapshot = self.data.settings.clone();
        self.dirty = true;
    }

    pub fn settings_changed_at(&self) -> std::collections::BTreeMap<String, f64> {
        self.data
            .library
            .values
            .get("settings:changed-at")
            .and_then(serde_json::Value::as_object)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|(key, value)| {
                        value
                            .as_f64()
                            .filter(|at| at.is_finite())
                            .map(|at| (key.clone(), at))
                    })
                    .collect()
            })
            .unwrap_or_default()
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
    /// All CEF updates go through this path so the portable repository and the
    /// native downloads page describe the same transfer, also after a restart.
    /// Returns (status changed/new, open the completed file now).
    pub fn update_download(&mut self, record: Download) -> (bool, bool) {
        let (fresh, open_now, entry) =
            if let Some(previous) = self.downloads.iter_mut().find(|item| item.id == record.id) {
                let fresh = previous.status != record.status;
                let open_now = previous.update(record);
                (fresh, open_now, previous.repository_record())
            } else {
                let entry = record.repository_record();
                self.downloads.push(record);
                (true, false, entry)
            };
        self.library.downloads.save(entry);
        (fresh, open_now)
    }

    pub fn sync_download(&mut self, id: u32) {
        if let Some(record) = self.downloads.iter().find(|item| item.id == id) {
            self.library.downloads.save(record.repository_record());
        }
    }

    pub fn remove_download(&mut self, id: u32) -> bool {
        let Some(index) = self
            .downloads
            .iter()
            .position(|item| item.id == id && !item.status.active())
        else {
            return false;
        };
        let record = self.downloads.remove(index);
        self.library
            .downloads
            .remove(&record.repository_record().id);
        true
    }

    fn hydrate_download_repository(&mut self) {
        // Hydrate first, including profiles written before repository mirroring.
        for item in &self.downloads {
            self.library.downloads.save(item.repository_record());
        }
    }

    /// Forget all finished records, including rows outside the visible 500.
    /// Never removes the downloaded files.
    pub fn clear_finished_downloads(&mut self) -> usize {
        self.hydrate_download_repository();
        self.downloads.retain(|item| item.status.active());
        self.library.downloads.clear_finished()
    }

    /// Original date-range semantics operate on the newest 500 records.
    pub fn clear_finished_downloads_since(&mut self, since: u64) -> usize {
        self.hydrate_download_repository();
        let ids = self.library.downloads.finished_ids_since(since);
        self.downloads
            .retain(|item| !ids.contains(&item.repository_record().id));
        // Repository-only records count too, so callers persist their removal.
        self.library.downloads.clear_finished_since(since)
    }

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
        self.settings.sidebar_width = self.settings.sidebar_width.clamp(180, 480);
        self.settings.sidebar_site_width = self.settings.sidebar_site_width.clamp(300, 720);
        if !crate::tab_tools::shortcuts::valid_overrides(&self.settings.shortcut_overrides) {
            self.settings.shortcut_overrides.clear();
        }
        let mut seen_sites = std::collections::HashSet::new();
        self.settings
            .sidebar_sites
            .retain(|site| site.is_valid() && seen_sites.insert(site.url.clone()));
        self.settings.sidebar_sites.truncate(MAX_SIDEBAR_SITES);
        if !valid_search_template(&self.settings.search_template) {
            self.settings.search_template = Settings::default().search_template;
        }
        self.settings.site_appearance.validate();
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
            // Preserve the best available start estimate when migrating profiles
            // written before the stable timestamp existed.
            download.started_ms = download.started_at();
            download.speed = None;
            download.open_when_done = false;
            if download.status.active() {
                download.status = DownloadStatus::Interrupted;
            }
        }
        for item in &self.downloads {
            self.library.downloads.save(item.repository_record());
        }
        self.library.downloads.mark_interrupted();
        let mut ids = std::collections::HashSet::new();
        self.workspaces
            .retain(|workspace| !workspace.name.trim().is_empty() && ids.insert(workspace.id));
        if ids.insert(0) {
            self.workspaces.insert(0, Workspace::default());
        }
        for session in &mut self.windows {
            session.bounds = session
                .bounds
                .filter(|bounds| bounds.width > 0 && bounds.height > 0);
            session.size = session
                .size
                .filter(|[width, height]| *width > 0 && *height > 0);
            session.split_ratio = session
                .split_ratio
                .filter(|ratio| ratio.is_finite())
                .map(|ratio| ratio.clamp(0.2, 0.8));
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
