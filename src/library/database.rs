//! Original browser.db schema and a read-only legacy-profile importer.
//! Migrations run transactionally. Import upgrades an in-memory SQLite backup,
//! never the user's source database; profile.json becomes authoritative only
//! after the entire import has been saved atomically.
use std::{path::Path, time::Duration};

use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};

use super::{BookmarkGroup, Bookmarks, DownloadInfo, DownloadState, LibraryBookmark};
use crate::{
    assistant::shared::{ChatSummary, SavedChat, SavedTurn},
    profile::{Data, Download, DownloadStatus, Visit},
};

pub const SCHEMA_VERSION: usize = 6;
const MIGRATIONS: [&str; SCHEMA_VERSION] = [
    r#"CREATE TABLE history (
     url TEXT PRIMARY KEY,
     title TEXT NOT NULL DEFAULT '',
     visit_count INTEGER NOT NULL DEFAULT 0,
     last_visit INTEGER NOT NULL
   );
   CREATE INDEX history_last_visit ON history (last_visit DESC);"#,
    r#"CREATE TABLE kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
   CREATE TABLE bookmarks (
     id INTEGER PRIMARY KEY AUTOINCREMENT,
     url TEXT NOT NULL UNIQUE,
     title TEXT NOT NULL DEFAULT '',
     created_at INTEGER NOT NULL
   );
   CREATE TABLE downloads (
     id TEXT PRIMARY KEY,
     url TEXT NOT NULL,
     filename TEXT NOT NULL,
     path TEXT NOT NULL,
     received_bytes INTEGER NOT NULL,
     total_bytes INTEGER NOT NULL,
     state TEXT NOT NULL,
     started_at INTEGER NOT NULL
   );
   CREATE TABLE permissions (
     origin TEXT NOT NULL,
     permission TEXT NOT NULL,
     allowed INTEGER NOT NULL,
     PRIMARY KEY (origin, permission)
   );"#,
    r#"CREATE TABLE chats (
     id TEXT PRIMARY KEY,
     title TEXT NOT NULL,
     turns TEXT NOT NULL,
     updated_at INTEGER NOT NULL
   );
   CREATE INDEX chats_updated_at ON chats (updated_at DESC);"#,
    r#"CREATE TABLE bookmark_groups (
     id INTEGER PRIMARY KEY AUTOINCREMENT,
     name TEXT NOT NULL,
     position INTEGER NOT NULL
   );
   ALTER TABLE bookmarks ADD COLUMN group_id INTEGER REFERENCES bookmark_groups (id) ON DELETE SET NULL;
   ALTER TABLE bookmarks ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
   UPDATE bookmarks SET position = id;"#,
    r#"CREATE TABLE site_icons (host TEXT PRIMARY KEY, icon TEXT NOT NULL);"#,
    r#"ALTER TABLE bookmark_groups ADD COLUMN parent_id INTEGER REFERENCES bookmark_groups (id) ON DELETE SET NULL;"#,
];

pub fn open_database(path: &Path) -> rusqlite::Result<Connection> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(1))?;
    db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    migrate(&mut db)?;
    Ok(db)
}

pub fn migrate(db: &mut Connection) -> rusqlite::Result<()> {
    let version: usize = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        // Never reinterpret a database written by a newer schema.
        return Err(rusqlite::Error::InvalidQuery);
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let transaction = db.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", index + 1)?;
        transaction.commit()?;
    }
    Ok(())
}

/// Exactly the original key-value behavior: a corrupt JSON row is absent,
/// without hiding valid adjacent rows or replacing the original bytes.
pub fn get_value(db: &Connection, key: &str) -> rusqlite::Result<Option<Value>> {
    use rusqlite::OptionalExtension;
    let raw: Option<String> = db
        .query_row("SELECT value FROM kv WHERE key = ?", [key], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(raw.and_then(|raw| serde_json::from_str(&raw).ok()))
}

pub fn read_legacy(path: &Path) -> rusqlite::Result<Data> {
    let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source.busy_timeout(Duration::from_secs(1))?;
    let mut db = Connection::open_in_memory()?;
    let backup = rusqlite::backup::Backup::new(&source, &mut db)?;
    if !matches!(backup.step(-1)?, rusqlite::backup::StepResult::Done) {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            None,
        ));
    }
    drop(backup);
    migrate(&mut db)?;
    read_data(&db)
}

fn read_data(db: &Connection) -> rusqlite::Result<Data> {
    let mut data = Data::default();
    let mut statement = db.prepare("SELECT key, value FROM kv")?;
    for row in statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (key, raw) = row?;
        if let Ok(value) = serde_json::from_str(&raw) {
            data.library.values.set(&key, value);
        }
    }
    let mut statement = db
        .prepare("SELECT url,title,visit_count,last_visit FROM history ORDER BY last_visit DESC")?;
    data.history = statement
        .query_map([], |row| {
            Ok(Visit {
                url: row.get(0)?,
                title: row.get(1)?,
                count: row.get(2)?,
                last_ms: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut statement = db.prepare(
        "SELECT id,url,title,created_at,group_id,position FROM bookmarks ORDER BY position,id",
    )?;
    let entries = statement
        .query_map([], |row| {
            Ok(LibraryBookmark {
                id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                created_at: row.get(3)?,
                group_id: row.get(4)?,
                position: row.get(5)?,
                icon: None,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut statement =
        db.prepare("SELECT id,name,position,parent_id FROM bookmark_groups ORDER BY position,id")?;
    let groups = statement
        .query_map([], |row| {
            Ok(BookmarkGroup {
                id: row.get(0)?,
                name: row.get(1)?,
                position: row.get(2)?,
                parent_id: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    data.library.bookmarks = Bookmarks::from_records(entries, groups);
    let mut statement = db.prepare("SELECT host,icon FROM site_icons")?;
    for row in statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (host, icon) = row?;
        data.library.bookmarks.set_icon(&host, &icon);
    }
    let mut statement =
        db.prepare("SELECT origin,permission,allowed FROM permissions ORDER BY origin,permission")?;
    for row in statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
        ))
    })? {
        let (origin, permission, allowed) = row?;
        data.library
            .permissions
            .set(&origin, &permission, allowed == 1);
    }
    let mut statement = db.prepare("SELECT id,title,turns,updated_at FROM chats")?;
    for row in statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })? {
        let (id, title, raw, updated_at) = row?;
        // Code sessions have a different representation and remain in the
        // untouched source database (Terra Code is outside this rewrite).
        if let Ok(turns) = serde_json::from_str::<Vec<SavedTurn>>(&raw) {
            data.library.chats.insert_saved(SavedChat {
                summary: ChatSummary {
                    id,
                    title,
                    updated_at,
                    pinned: false,
                    archived: false,
                    name: None,
                    project: None,
                },
                turns,
            });
        }
    }
    let mut statement = db.prepare("SELECT id,url,filename,path,received_bytes,total_bytes,state,started_at FROM downloads ORDER BY started_at,id")?;
    for row in statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, u64>(4)?,
            row.get::<_, u64>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, u64>(7)?,
        ))
    })? {
        let (id, url, filename, path, received_bytes, total_bytes, state, started_at) = row?;
        let state: DownloadState = serde_json::from_value(json!(state)).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
        let native_id =
            u32::try_from(data.downloads.len() + 1).map_err(|_| rusqlite::Error::InvalidQuery)?;
        data.downloads.push(Download {
            id: native_id,
            repository_id: Some(id.clone()),
            url: url.clone(),
            name: filename.clone(),
            path: path.clone(),
            received: received_bytes,
            total: (total_bytes != 0).then_some(total_bytes),
            status: match state {
                DownloadState::Progressing => DownloadStatus::Running,
                DownloadState::Paused => DownloadStatus::Paused,
                DownloadState::Completed => DownloadStatus::Complete,
                DownloadState::Cancelled => DownloadStatus::Cancelled,
                DownloadState::Interrupted => DownloadStatus::Interrupted,
            },
            started_ms: started_at,
            changed_ms: started_at,
            speed: None,
            open_when_done: false,
        });
        data.library.downloads.save(DownloadInfo {
            id,
            url,
            filename,
            path,
            received_bytes,
            total_bytes,
            state,
            started_at,
            speed: None,
            open_when_done: false,
        });
    }
    restore_legacy_state(&mut data);
    Ok(data)
}

/// Map supported browser preferences and window/session state, retaining the
/// complete original objects in key-value storage for not-yet-ported features.
fn restore_legacy_state(data: &mut Data) {
    let raw = data
        .library
        .values
        .get("settings")
        .cloned()
        .unwrap_or(Value::Null);
    let settings = &mut data.settings;
    for (key, field) in [
        ("addressAutofill", &mut settings.address_autofill),
        ("verticalTabsCollapsed", &mut settings.sidebar_collapsed),
        ("crashReports", &mut settings.crash_reports),
        ("usageStats", &mut settings.usage_stats),
        ("cleanLinks", &mut settings.strip_tracking),
        ("httpsOnly", &mut settings.privacy.https_only),
        ("globalPrivacyControl", &mut settings.global_privacy_control),
    ] {
        if let Some(value) = raw.get(key).and_then(Value::as_bool) {
            *field = value;
        }
    }
    for (key, target, min, max) in [
        ("sidebarWidth", &mut settings.sidebar_width, 180, 480),
        (
            "sidebarSiteWidth",
            &mut settings.sidebar_site_width,
            300,
            720,
        ),
    ] {
        if let Some(value) = raw.get(key).and_then(Value::as_i64) {
            *target = value.clamp(min, max) as i32;
        }
    }
    if let Some(quiet @ ("always" | "never")) = raw.get("notificationQuiet").and_then(Value::as_str)
    {
        settings.hold_notifications = quiet == "always";
    }
    // Focus-dependent quiet mode remains in raw settings until the focus
    // service is wired; do not misinterpret it as always-on quiet mode.
    if let Some(theme) = raw
        .get("theme")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
    {
        settings.theme = theme;
    }
    if let Some(overrides) = raw.get("shortcutOverrides")
        && let Ok(overrides) = serde_json::from_value(overrides.clone())
        && crate::tab_tools::shortcuts::valid_overrides(&overrides)
    {
        settings.shortcut_overrides = overrides;
    }
    if let Some(order @ ("strip" | "recent")) = raw.get("tabCycleOrder").and_then(Value::as_str) {
        settings.recent_tab_order = order == "recent";
    }
    // Mirror the original one-time vertical-default migration without
    // overriding a horizontal layout explicitly chosen after it ran.
    if data
        .library
        .values
        .get("settings:vertical-default-applied")
        .and_then(Value::as_bool)
        == Some(true)
    {
        match raw.get("tabLayout").and_then(Value::as_str) {
            Some("horizontal") => settings.vertical_tabs = false,
            Some("vertical") => settings.vertical_tabs = true,
            _ => {}
        }
    }
    data.library
        .values
        .set("settings:vertical-default-applied", json!(true));
    if let Some(mode @ ("restore" | "new-tab" | "pages")) =
        raw.get("startup").and_then(Value::as_str)
    {
        settings.restore_session = mode == "restore";
        settings.open_startup_pages = mode == "pages";
    }
    if let Some(pages) = raw.get("startupPages").and_then(Value::as_array) {
        settings.startup_pages = pages
            .iter()
            .filter_map(Value::as_str)
            .filter(|page| crate::settings::is_web_address(page))
            .take(crate::settings::MAX_STARTUP_PAGES)
            .map(str::to_owned)
            .collect();
    }
    if let Some(page) = raw
        .get("homePage")
        .and_then(Value::as_str)
        .filter(|page| page.is_empty() || crate::settings::is_web_address(page))
    {
        settings.home_page = page.into();
    }
    if let Some(sites) = raw
        .get("sidebarSites")
        .filter(|sites| crate::sidebar_sites::is_sidebar_sites(sites))
        && let Ok(sites) = serde_json::from_value(sites.clone())
    {
        settings.sidebar_sites = sites;
    }
    if let Some(engine) = raw.get("searchEngine").and_then(Value::as_str)
        && let Some((_, template)) = crate::navigation::SEARCH_ENGINES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(engine))
    {
        settings.search_template = (*template).into();
    }
    match raw.get("bookmarksBar").and_then(Value::as_str) {
        Some("always") => settings.bookmarks_bar = true,
        Some("new-tab" | "bookmarks-page") => settings.bookmarks_bar = false,
        _ => {}
    }
    if let Some(css) = raw.get("siteCss").and_then(Value::as_object) {
        for (site, css) in css {
            if let Some(css) = css.as_str() {
                settings.site_appearance.save_css(site, css.into());
            }
        }
    }
    if let Some(hidden) = raw.get("hiddenElements").and_then(Value::as_object) {
        for (site, selectors) in hidden {
            if let Some(selectors) = selectors.as_array() {
                for selector in selectors.iter().filter_map(Value::as_str) {
                    settings.site_appearance.hide_selector(site, selector);
                }
            }
        }
    }
    if let Some(session) = data.library.values.get("session").and_then(legacy_session) {
        data.windows.push(session);
    }
    if let Some(others) = data
        .library
        .values
        .get("session:extra-windows")
        .and_then(Value::as_array)
    {
        data.windows
            .extend(others.iter().filter_map(legacy_session));
    }
    if let Some(window) = data.library.values.get("window") {
        let bounds = window
            .get("bounds")
            .and_then(|value| serde_json::from_value(value.clone()).ok());
        if data.windows.is_empty() && bounds.is_some() {
            data.windows.push(crate::profile::Session::default());
        }
        if let Some(first) = data.windows.first_mut() {
            first.bounds = first.bounds.or(bounds);
            first.maximized = window
                .get("maximized")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        }
    }
}

fn legacy_session(value: &Value) -> Option<crate::profile::Session> {
    use crate::profile::{SavedTab, Session};
    let original = value.get("tabs")?.as_array()?;
    let mut restored_indices = vec![None; original.len()];
    let mut next_index = 0;
    let tabs = original
        .iter()
        .enumerate()
        .filter_map(|(index, tab)| {
            let url = tab.get("url")?.as_str()?;
            let title = tab.get("title")?.as_str()?;
            tab.get("entries")?.as_array()?;
            tab.get("entryIndex")?.as_u64()?;
            if !crate::navigation::openable(url) {
                return None;
            }
            restored_indices[index] = Some(next_index);
            next_index += 1;
            Some(SavedTab {
                url: url.into(),
                title: title.into(),
                pinned: tab.get("pinned").and_then(Value::as_bool).unwrap_or(false),
                ..SavedTab::default()
            })
        })
        .collect::<Vec<_>>();
    if tabs.is_empty() {
        return None;
    }
    let split = value
        .get("split")
        .and_then(|value| serde_json::from_value::<[usize; 2]>(value.clone()).ok())
        .and_then(|[left, right]| {
            Some([
                *restored_indices.get(left)?.as_ref()?,
                *restored_indices.get(right)?.as_ref()?,
            ])
        })
        .filter(|[left, right]| left != right);
    Some(Session {
        active: value
            .get("activeIndex")
            .and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .and_then(|index| restored_indices.get(index).copied().flatten())
            .unwrap_or_default(),
        tabs,
        split,
        split_ratio: value.get("splitRatio").and_then(Value::as_f64),
        bounds: value
            .get("bounds")
            .and_then(|value| serde_json::from_value(value.clone()).ok()),
        ..Session::default()
    })
}
