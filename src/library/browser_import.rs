use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::profile::Visit;

use super::ImportedBookmark;

const MAX_HISTORY: usize = 20_000;
const CHROMIUM_EPOCH_OFFSET_MS: i64 = 11_644_473_600_000;
const MAX_FOLDER_DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserKind {
    Chromium,
    Firefox,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserLocation {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: BrowserKind,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserData {
    pub bookmarks: Vec<ImportedBookmark>,
    pub history: Vec<Visit>,
}

pub fn browser_locations(
    windows: bool,
    home: &Path,
    local: Option<&OsStr>,
    roaming: Option<&OsStr>,
) -> Vec<BrowserLocation> {
    use BrowserKind::{Chromium, Firefox};
    let location = |id, name, kind, path| BrowserLocation {
        id,
        name,
        kind,
        path,
    };
    if windows {
        let local = local
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"));
        let roaming = roaming
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"));
        return vec![
            location(
                "chrome",
                "Google Chrome",
                Chromium,
                local.join("Google/Chrome/User Data/Default"),
            ),
            location(
                "edge",
                "Microsoft Edge",
                Chromium,
                local.join("Microsoft/Edge/User Data/Default"),
            ),
            location(
                "brave",
                "Brave",
                Chromium,
                local.join("BraveSoftware/Brave-Browser/User Data/Default"),
            ),
            location(
                "firefox",
                "Firefox",
                Firefox,
                roaming.join("Mozilla/Firefox"),
            ),
        ];
    }
    let config = home.join(".config");
    vec![
        location(
            "chrome",
            "Google Chrome",
            Chromium,
            config.join("google-chrome/Default"),
        ),
        location(
            "chromium",
            "Chromium",
            Chromium,
            config.join("chromium/Default"),
        ),
        location(
            "edge",
            "Microsoft Edge",
            Chromium,
            config.join("microsoft-edge/Default"),
        ),
        location(
            "brave",
            "Brave",
            Chromium,
            config.join("BraveSoftware/Brave-Browser/Default"),
        ),
        location("firefox", "Firefox", Firefox, home.join(".mozilla/firefox")),
        location(
            "firefox-snap",
            "Firefox (Snap)",
            Firefox,
            home.join("snap/firefox/common/.mozilla/firefox"),
        ),
    ]
}

pub fn firefox_profile(root: &Path) -> io::Result<Option<PathBuf>> {
    let ini = match fs::read_to_string(root.join("profiles.ini")) {
        Ok(ini) => ini,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let install_default = ini
        .lines()
        .filter_map(|line| line.strip_prefix("Default="))
        .find(|path| path.contains('/'));
    Ok(install_default
        .into_iter()
        .chain(ini.lines().filter_map(|line| line.strip_prefix("Path=")))
        .filter(|path| !path.is_empty())
        .map(|path| root.join(path))
        .find(|path| path.join("places.sqlite").is_file()))
}

pub fn available_import_sources(locations: &[BrowserLocation]) -> Vec<&BrowserLocation> {
    locations
        .iter()
        .filter(|location| match location.kind {
            BrowserKind::Chromium => {
                location.path.join("History").is_file() || location.path.join("Bookmarks").is_file()
            }
            BrowserKind::Firefox => firefox_profile(&location.path).ok().flatten().is_some(),
        })
        .collect()
}

fn is_web(address: &str) -> bool {
    address
        .get(..7)
        .is_some_and(|part| part.eq_ignore_ascii_case("http://"))
        || address
            .get(..8)
            .is_some_and(|part| part.eq_ignore_ascii_case("https://"))
}

pub fn parse_chromium_bookmarks(json: &str) -> serde_json::Result<Vec<ImportedBookmark>> {
    fn walk(node: &Value, folder: &[std::sync::Arc<str>], found: &mut Vec<ImportedBookmark>) {
        let kind = node["type"].as_str().unwrap_or_default();
        if kind == "url"
            && let Some(url) = node["url"].as_str().filter(|url| is_web(url))
        {
            found.push(ImportedBookmark {
                url: url.into(),
                title: node["name"].as_str().unwrap_or_default().into(),
                folder: folder.to_vec(),
            });
        }
        if let Some(children) = node["children"].as_array() {
            let mut inside = folder.to_vec();
            if kind == "folder"
                && inside.len() < MAX_FOLDER_DEPTH
                && let Some(name) = node["name"]
                    .as_str()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
            {
                inside.push(name.chars().take(80).collect::<String>().into());
            }
            for child in children {
                walk(child, &inside, found);
            }
        }
    }

    let data: Value = serde_json::from_str(json)?;
    let mut found = Vec::new();
    if let Some(roots) = data["roots"].as_object() {
        for (key, root) in roots {
            let fallback = match key.as_str() {
                "other" => "Other bookmarks",
                "synced" => "Mobile bookmarks",
                key => key,
            };
            let name = root["name"]
                .as_str()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(fallback);
            let top = if key == "bookmark_bar" {
                vec![]
            } else {
                vec![name.into()]
            };
            if let Some(children) = root["children"].as_array() {
                for child in children {
                    walk(child, &top, &mut found);
                }
            }
        }
    }
    Ok(found)
}

fn snapshot(file: &Path) -> rusqlite::Result<Connection> {
    let source = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source.busy_timeout(Duration::from_secs(1))?;
    let mut copy = Connection::open_in_memory()?;
    let backup = rusqlite::backup::Backup::new(&source, &mut copy)?;
    match backup.step(-1)? {
        rusqlite::backup::StepResult::Done => {}
        _ => {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                None,
            ));
        }
    }
    drop(backup);
    Ok(copy)
}

fn read_history(
    db: &Connection,
    query: &str,
    time: impl Fn(i64) -> u64,
) -> rusqlite::Result<Vec<Visit>> {
    let mut statement = db.prepare(query)?;
    let entries = statement.query_map([MAX_HISTORY], |row| {
        let count: i64 = row.get(2)?;
        Ok(Visit {
            url: row.get(0)?,
            title: row.get(1)?,
            count: count.clamp(0, i64::from(u32::MAX)) as u32,
            last_ms: time(row.get(3)?),
        })
    })?;
    let mut history = Vec::new();
    for entry in entries {
        let entry = entry?;
        if is_web(&entry.url) {
            history.push(entry);
        }
    }
    Ok(history)
}

pub fn read_chromium_history(file: &Path) -> rusqlite::Result<Vec<Visit>> {
    read_history(
        &snapshot(file)?,
        "SELECT url, COALESCE(title, ''), COALESCE(visit_count, 0), last_visit_time / 1000 FROM urls ORDER BY last_visit_time DESC LIMIT ?",
        |timestamp| timestamp.saturating_sub(CHROMIUM_EPOCH_OFFSET_MS).max(0) as u64,
    )
}

pub fn read_firefox_places(file: &Path) -> rusqlite::Result<BrowserData> {
    let db = snapshot(file)?;
    struct Folder {
        parent: i64,
        title: String,
        guid: String,
    }
    let mut folders = db.prepare("SELECT id, COALESCE(parent, 0), COALESCE(title, ''), COALESCE(guid, '') FROM moz_bookmarks WHERE type = 2")?;
    let folders = folders
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                Folder {
                    parent: row.get(1)?,
                    title: row.get(2)?,
                    guid: row.get(3)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    let folder_path = |mut parent| {
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        while let Some(folder) = folders.get(&parent).filter(|_| seen.insert(parent)) {
            let root = match folder.guid.as_str() {
                "toolbar_____" | "root________" => break,
                "menu________" => Some("Bookmarks menu"),
                "unfiled_____" => Some("Other bookmarks"),
                "mobile______" => Some("Mobile bookmarks"),
                _ => None,
            };
            let name = root.unwrap_or_else(|| folder.title.trim());
            if !name.is_empty() {
                names.push(name.chars().take(80).collect::<String>().into());
            }
            if root.is_some() {
                break;
            }
            parent = folder.parent;
        }
        names.reverse();
        names.truncate(MAX_FOLDER_DEPTH);
        names
    };

    let mut statement = db.prepare("SELECT p.url, COALESCE(b.title, p.title, ''), COALESCE(b.parent, 0) FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk WHERE b.type = 1")?;
    let mut bookmarks = Vec::new();
    for result in statement.query_map([], |row| {
        Ok(ImportedBookmark {
            url: row.get(0)?,
            title: row.get(1)?,
            folder: folder_path(row.get(2)?),
        })
    })? {
        let bookmark = result?;
        if is_web(&bookmark.url) {
            bookmarks.push(bookmark);
        }
    }
    let history = read_history(
        &db,
        "SELECT url, COALESCE(title, ''), COALESCE(visit_count, 0), last_visit_date FROM moz_places WHERE last_visit_date IS NOT NULL ORDER BY last_visit_date DESC LIMIT ?",
        |timestamp| (timestamp.saturating_add(500) / 1000).max(0) as u64,
    )?;
    Ok(BrowserData { bookmarks, history })
}

pub fn read_import_source(id: &str, locations: &[BrowserLocation]) -> io::Result<BrowserData> {
    let location = locations
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown browser"))?;
    let path = &location.path;
    match location.kind {
        BrowserKind::Firefox => {
            let profile = firefox_profile(path)?.ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "No Firefox profile found")
            })?;
            read_firefox_places(&profile.join("places.sqlite")).map_err(io::Error::other)
        }
        BrowserKind::Chromium => {
            let bookmarks = match fs::read_to_string(path.join("Bookmarks")) {
                Ok(contents) => parse_chromium_bookmarks(&contents)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
                Err(error) => return Err(error),
            };
            let history = path.join("History");
            let history = if history.is_file() {
                read_chromium_history(&history).map_err(io::Error::other)?
            } else {
                Vec::new()
            };
            Ok(BrowserData { bookmarks, history })
        }
    }
}
