use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::native_theme::Theme;
use crate::navigation::{NEW_TAB, SEARCH_ENGINES, is_web, openable, valid_search_template};

const MAX_HISTORY: usize = 10_000;
const MAX_TABS: usize = 200;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub search_template: String,
    pub address_autofill: bool,
    pub theme: Theme,
    pub vertical_tabs: bool,
    pub sidebar_collapsed: bool,
    pub bookmarks_bar: bool,
    pub restore_session: bool,
    pub strip_tracking: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_template: SEARCH_ENGINES[0].1.into(),
            address_autofill: true,
            theme: Theme::System,
            vertical_tabs: true,
            sidebar_collapsed: false,
            bookmarks_bar: true,
            restore_session: true,
            strip_tracking: true,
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
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum DownloadStatus {
    Running,
    Complete,
    Cancelled,
    Interrupted,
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
    pub windows: Vec<Session>,
    pub workspaces: Vec<Workspace>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            bookmarks: Vec::new(),
            history: Vec::new(),
            downloads: Vec::new(),
            windows: Vec::new(),
            workspaces: vec![Workspace::default()],
        }
    }
}

pub struct Profile {
    pub data: Data,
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
        data.validate();
        Ok(Self {
            data,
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
                ..Data::default()
            },
            directory: None,
            _lease: None,
            dirty: false,
        }
    }

    pub fn is_private(&self) -> bool {
        self.directory.is_none()
    }

    pub fn record_visit(&mut self, url: &str, title: &str) {
        if self.is_private() || !is_web(url) {
            return;
        }
        let previous = self
            .data
            .history
            .iter()
            .position(|visit| visit.url == url)
            .map(|index| self.data.history.remove(index));
        self.data.history.insert(
            0,
            Visit {
                url: url.into(),
                title: if title.is_empty() {
                    previous.as_ref().map_or("", |visit| visit.title.as_str())
                } else {
                    title
                }
                .into(),
                count: previous.map_or(1, |visit| visit.count.saturating_add(1)),
                last_ms: now_ms(),
            },
        );
        self.data.history.truncate(MAX_HISTORY);
        self.changed();
    }

    pub fn retitle_visit(&mut self, url: &str, title: &str) {
        if !title.is_empty()
            && let Some(visit) = self.data.history.iter_mut().find(|visit| visit.url == url)
            && visit.title != title
        {
            visit.title = title.into();
            self.changed();
        }
    }

    pub fn toggle_bookmark(&mut self, url: &str, title: &str) {
        if !is_web(url) {
            return;
        }
        if let Some(index) = self
            .data
            .bookmarks
            .iter()
            .position(|bookmark| bookmark.url == url)
        {
            self.data.bookmarks.remove(index);
        } else {
            self.data.bookmarks.push(Bookmark {
                url: url.into(),
                title: title.into(),
            });
        }
        self.changed();
    }

    pub fn create_workspace(&mut self, name: &str) -> Option<u64> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 40
            || name.chars().any(char::is_control)
            || self.data.workspaces.len() >= 40
            || self
                .data
                .workspaces
                .iter()
                .any(|workspace| workspace.name.eq_ignore_ascii_case(name))
        {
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
    fn validate(&mut self) {
        if !valid_search_template(&self.settings.search_template) {
            self.settings.search_template = Settings::default().search_template;
        }
        self.bookmarks.retain(|bookmark| is_web(&bookmark.url));
        self.history.retain(|visit| is_web(&visit.url));
        self.history.truncate(MAX_HISTORY);
        for download in &mut self.downloads {
            if download.status == DownloadStatus::Running {
                download.status = DownloadStatus::Interrupted;
            }
        }
        let mut ids = std::collections::HashSet::new();
        self.workspaces
            .retain(|workspace| !workspace.name.trim().is_empty() && ids.insert(workspace.id));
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
