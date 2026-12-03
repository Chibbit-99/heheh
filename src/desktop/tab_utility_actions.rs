use std::fmt::Write;

use cef::*;
use jiff::{Timestamp, Zoned};
use scterra::{
    archive::ArchivedTab,
    profile::{Data, SavedTab, now_ms},
    snooze::{SNOOZE_CHOICES, SnoozeChoice, SnoozedTab, snooze_host, snooze_until_in},
    tab_tools::snooze::{FIRST_TICK_MS, TICK_MS},
};
use url::Url;

use super::{
    APP, BrowserWindow, Command, TabId, WindowId, active_workspace, add_tab,
    close_tab_with_history, enqueue, insert_tab, load_tab, pages, persist_sessions, refresh, state,
};

const ARCHIVE_URL: &str = "sc://archive/";
const ARCHIVE_CHANGE: &str = "sc://archive/change";
const CLOSE: i32 = 26_000;
const ARCHIVE: i32 = 26_001;
const SNOOZE: i32 = 26_002;
const SNOOZE_FIRST: i32 = 26_003;

#[derive(Clone)]
pub(super) enum Action {
    Archive(TabId),
    Snooze(TabId, SnoozeChoice),
    Visited(String),
}

fn page_address(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"))
}

fn eligible(window: &BrowserWindow, id: TabId) -> Option<(SavedTab, i64)> {
    let window = window.borrow();
    if window.private || window.tabs.len() <= 1 {
        return None;
    }
    window
        .tabs
        .iter()
        .find(|tab| tab.id == id && !tab.saved.pinned && page_address(&tab.saved.url))
        .map(|tab| (tab.saved.clone(), tab.last_active_at))
}

pub(super) fn run(window: &BrowserWindow, action: Action) {
    let (id, snooze) = match action {
        Action::Archive(id) => (id, None),
        Action::Snooze(id, choice) => (id, Some(choice)),
        Action::Visited(address) => {
            wake(window, Some(&address));
            return;
        }
    };
    let Some((saved, last_active_at)) = eligible(window, id) else {
        return;
    };
    let now = Zoned::now();
    let time = now.timestamp().as_millisecond();
    let entry_id = format!("{:032x}", rand::random::<u128>());
    let profile = window.borrow().profile.clone();
    {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        let utilities = &mut profile.data.tab_utilities;
        if let Some(choice) = snooze {
            let Some(wake_at) =
                snooze_until_in(choice, now.timestamp().as_millisecond(), now.time_zone())
            else {
                return;
            };
            let host = snooze_host(&saved.url);
            if utilities
                .snoozed
                .add(SnoozedTab {
                    id: entry_id,
                    url: saved.url,
                    title: saved.title,
                    container: None,
                    snoozed_at: time,
                    wake_at,
                    wake_host: (choice == SnoozeChoice::Site && !host.is_empty()).then_some(host),
                    group: None,
                })
                .is_err()
            {
                return;
            }
        } else {
            utilities.archive.add(vec![ArchivedTab {
                id: entry_id,
                url: saved.url,
                title: saved.title,
                container: None,
                archived_at: time,
                last_active_at,
                by_hand: true,
            }]);
        }
        profile.changed();
    }
    close_tab_with_history(window, id, false);
}

fn wake(window: &BrowserWindow, address: Option<&str>) {
    let profile = {
        let window = window.borrow();
        if window.private || window.window.is_none() {
            return;
        }
        window.profile.clone()
    };
    let workspace = active_workspace(window);
    let count = {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        let reopen = |tab: &SnoozedTab| {
            if page_address(&tab.url) {
                insert_tab(
                    window,
                    SavedTab {
                        url: tab.url.clone(),
                        title: tab.title.clone(),
                        workspace,
                        ..SavedTab::default()
                    },
                );
            }
            true
        };
        let snoozed = &mut profile.data.tab_utilities.snoozed;
        let count = match address {
            Some(address) => snoozed.visited(address, reopen),
            None => snoozed.tick(now_ms() as i64, reopen),
        };
        if count > 0 {
            profile.changed();
        }
        count
    };
    if count > 0 {
        refresh(window, false);
        persist_sessions();
    }
}

wrap_task! {
    struct WakeSnoozed;
    impl Task {
        fn execute(&self) {
            let windows = APP.with(|app| {
                let app = app.borrow();
                app.as_ref().filter(|app| !app.quitting)
                    .map(|app| app.windows.values().cloned().collect::<Vec<_>>())
            });
            let Some(windows) = windows else { return };
            if let Some(window) = windows.into_iter().rev().find(|window| {
                let window = window.borrow();
                !window.private && window.window.is_some()
            }) {
                wake(&window, None);
            }
            post_delayed_task(ThreadId::UI, Some(&mut WakeSnoozed::new()), TICK_MS as i64);
        }
    }
}

pub(super) fn start() {
    post_delayed_task(
        ThreadId::UI,
        Some(&mut WakeSnoozed::new()),
        FIRST_TICK_MS as i64,
    );
}

pub(super) fn archive_action(window: &BrowserWindow, origin: TabId, route: &Url) {
    let profile = {
        let window = window.borrow();
        if window.private {
            return;
        }
        window.profile.clone()
    };
    let action = pages::parameter(route, "action");
    let id = pages::parameter(route, "id");
    let (reopen, changed) = {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        let utilities = &mut profile.data.tab_utilities;
        let (reopen, changed) = match action.as_str() {
            "restore" | "remove" => {
                let tab = utilities.archive.take(&id);
                let changed = tab.is_some();
                (
                    tab.filter(|_| action == "restore")
                        .map(|tab| (tab.url, tab.title)),
                    changed,
                )
            }
            "wake" | "forget" => {
                let tab = utilities.snoozed.take(&id);
                let changed = tab.is_some();
                (
                    tab.filter(|_| action == "wake")
                        .map(|tab| (tab.url, tab.title)),
                    changed,
                )
            }
            "clear" if !utilities.archive.list().is_empty() => {
                utilities.archive.clear();
                (None, true)
            }
            _ => (None, false),
        };
        if changed {
            profile.changed();
        }
        (reopen, changed)
    };
    load_tab(window, origin, ARCHIVE_URL);
    if let Some((url, title)) = reopen.filter(|(url, _)| page_address(url)) {
        add_tab(
            window,
            SavedTab {
                url,
                title,
                workspace: active_workspace(window),
                ..SavedTab::default()
            },
            true,
        );
    } else if changed {
        persist_sessions();
    }
}

fn action_link(action: &str, id: &str, label: &str) -> String {
    let route = pages::make_url(ARCHIVE_CHANGE, &[("action", action), ("id", id)]);
    format!("<a href=\"{}\">{label}</a>", pages::escape(&route))
}

fn time_label(time: i64) -> String {
    Timestamp::from_millisecond(time).map_or_else(
        |_| String::new(),
        |time| {
            time.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%e %b, %H:%M")
                .to_string()
        },
    )
}

pub(super) fn archive_page(route: &Url, data: &Data, private: bool) -> String {
    if private {
        return "<p>Archived and snoozed tabs are unavailable in private windows.</p>".into();
    }
    let utilities = &data.tab_utilities;
    let mut body = String::new();
    let snoozed = utilities.snoozed.list();
    if !snoozed.is_empty() {
        body.push_str("<h2>Snoozed tabs</h2><ul>");
        for tab in snoozed {
            let reason = tab.wake_host.as_deref().map_or_else(
                || time_label(tab.wake_at),
                |host| format!("Until you visit {host}"),
            );
            let _ = write!(
                body,
                "<li><div><strong>{}</strong><small>{}</small></div><div>{} {}</div></li>",
                pages::escape(&tab.title),
                pages::escape(&reason),
                action_link("wake", &tab.id, "Wake now"),
                action_link("forget", &tab.id, "Forget")
            );
        }
        body.push_str("</ul>");
    }
    let query = pages::parameter(route, "q");
    let needle = query.trim().to_lowercase();
    let _ = write!(
        body,
        "<form action=\"{ARCHIVE_URL}\" method=\"get\"><input name=\"q\" aria-label=\"Search archived tabs\" placeholder=\"Search archived tabs\" value=\"{}\"><button>Search</button></form>",
        pages::escape(&query)
    );
    if utilities.archive.list().is_empty() {
        body.push_str("<p>Nothing archived yet. Right-click a tab and pick Archive tab.</p>");
        return body;
    }
    if pages::parameter(route, "confirm") == "clear" {
        let _ = write!(
            body,
            "<p>Clear the archive? {} <a href=\"{ARCHIVE_URL}\">Cancel</a></p>",
            action_link("clear", "", "Clear archive")
        );
    } else {
        let _ = write!(
            body,
            "<p><a href=\"{ARCHIVE_URL}?confirm=clear\">Clear archive</a></p>"
        );
    }
    let archived = utilities
        .archive
        .list()
        .iter()
        .filter(|tab| {
            tab.title.to_lowercase().contains(&needle) || tab.url.to_lowercase().contains(&needle)
        })
        .collect::<Vec<_>>();
    if archived.is_empty() {
        body.push_str("<p>No matching archived tabs.</p>");
        return body;
    }
    body.push_str("<ul>");
    for tab in archived {
        let _ = write!(
            body,
            "<li><div><strong>{}</strong><small>{} · {}</small></div><div>{} {}</div></li>",
            pages::escape(&tab.title),
            pages::escape(&tab.url),
            pages::escape(&time_label(tab.archived_at)),
            action_link("restore", &tab.id, "Restore"),
            action_link("remove", &tab.id, "Remove")
        );
    }
    body.push_str("</ul>");
    body
}

fn sidebar_target(params: Option<&ContextMenuParams>, prefix: &str) -> Option<u64> {
    let link = Url::parse(&CefString::from(&params?.link_url()).to_string()).ok()?;
    if link.scheme() != "https" || link.host_str() != Some(super::vertical_tabs::ACTION_HOST) {
        return None;
    }
    link.path().strip_prefix(prefix)?.parse().ok()
}

wrap_context_menu_handler! {
    pub(super) struct SidebarContextMenu { window: WindowId }

    impl ContextMenuHandler {
        fn on_before_context_menu(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, params: Option<&mut ContextMenuParams>, model: Option<&mut MenuModel>) {
            let Some(model) = model else { return };
            model.clear();
            if let Some(id) = sidebar_target(params.as_deref(), "/workspace/") {
                use super::vertical_tabs::WorkspaceEditor;
                enqueue(self.window, Command::EditWorkspace(Some(WorkspaceEditor::Existing(id))));
                return;
            }
            let (Some(id), Some(window)) = (sidebar_target(params.as_deref(), "/activate/"), state(self.window)) else { return };
            model.add_item(CLOSE, Some(&CefString::from("Close tab")));
            model.add_separator();
            if let Some(snooze) = model.add_sub_menu(SNOOZE, Some(&CefString::from("Snooze tab"))) {
                let now = Zoned::now();
                for (index, choice) in SNOOZE_CHOICES.into_iter().enumerate() {
                    if snooze_until_in(choice, now.timestamp().as_millisecond(), now.time_zone()).is_some() {
                        snooze.add_item(SNOOZE_FIRST + index as i32, Some(&CefString::from(choice.label())));
                    }
                }
            }
            model.add_item(ARCHIVE, Some(&CefString::from("Archive tab")));
            let enabled = i32::from(eligible(&window, id).is_some());
            model.set_enabled(SNOOZE, enabled);
            model.set_enabled(ARCHIVE, enabled);
        }

        fn on_context_menu_command(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, params: Option<&mut ContextMenuParams>, command: i32, _flags: EventFlags) -> i32 {
            let Some(id) = sidebar_target(params.as_deref(), "/activate/") else { return 0 };
            let action = match command {
                CLOSE => Command::CloseTab(Some(id)),
                ARCHIVE => Command::TabUtility(Action::Archive(id)),
                _ => {
                    let Some(choice) = command.checked_sub(SNOOZE_FIRST).and_then(|index| SNOOZE_CHOICES.get(index as usize)) else { return 0 };
                    Command::TabUtility(Action::Snooze(id, *choice))
                }
            };
            enqueue(self.window, action);
            1
        }
    }
}
