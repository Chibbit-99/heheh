use cef::*;
use jiff::Zoned;
use scterra::{
    archive::{ARCHIVE_CHOICES, ArchivedTab, ClosedGroup, ClosedGroupTab},
    internal_pages::archive::{
        self, ArchiveView, IdleCandidate, MAX_SET_NAME, idle_tabs, routine_from,
    },
    profile::{Data, SavedTab, now_ms},
    snooze::{SNOOZE_CHOICES, SnoozeChoice, SnoozedTab, snooze_host, snooze_until_in},
    tab_tools::schedule::MAX_ROUTINES,
    tab_tools::snooze::{FIRST_TICK_MS, TICK_MS},
    web_ui::empty_state,
};
use url::Url;

use super::{
    APP, BrowserWindow, Command, TabId, WindowId, activate, active_workspace,
    close_tab_with_history, enqueue, insert_tab, load_tab, pages, persist_sessions, refresh, state,
    switch_workspace,
};

const ARCHIVE_URL: &str = "sc://archive/";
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
            for window in &windows {
                archive_idle(window);
            }
            if let Some(window) = windows.into_iter().rev().find(|window| {
                let window = window.borrow();
                !window.private && window.window.is_some()
            }) {
                wake(&window, None);
                run_routines(&window);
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

/// Pages to open, by address and title.
type PageList = Vec<(String, String)>;

fn open_here(
    window: &BrowserWindow,
    tabs: Vec<(String, String)>,
    foreground: bool,
) -> Option<TabId> {
    let workspace = active_workspace(window);
    let mut first = None;
    for (url, title) in tabs.into_iter().filter(|(url, _)| page_address(url)) {
        let id = insert_tab(
            window,
            SavedTab {
                url,
                title,
                workspace,
                ..SavedTab::default()
            },
        );
        first.get_or_insert(id);
    }
    if let Some(first) = first.filter(|_| foreground) {
        activate(window, first);
    } else if first.is_some() {
        refresh(window, false);
        persist_sessions();
    }
    first
}

fn group_tabs(group: &ClosedGroup) -> Vec<(String, String)> {
    group
        .tabs
        .iter()
        .map(|tab| (tab.url.clone(), tab.title.clone()))
        .collect()
}

/// The web and file pages open in the window's workspace, as the original's `openTabList`.
fn open_tab_list(window: &BrowserWindow) -> Vec<ClosedGroupTab> {
    let workspace = active_workspace(window);
    window
        .borrow()
        .tabs
        .iter()
        .filter(|tab| tab.saved.workspace == workspace && page_address(&tab.saved.url))
        .map(|tab| ClosedGroupTab {
            url: tab.saved.url.clone(),
            title: tab.saved.title.clone(),
            container: None,
        })
        .collect()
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
    let mut back = ARCHIVE_URL.to_owned();
    let open_tabs = (action == "save-set").then(|| open_tab_list(window));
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
                        .map(|tab| vec![(tab.url, tab.title)]),
                    changed,
                )
            }
            "wake" | "forget" => {
                let tab = utilities.snoozed.take(&id);
                let changed = tab.is_some();
                (
                    tab.filter(|_| action == "wake")
                        .map(|tab| vec![(tab.url, tab.title)]),
                    changed,
                )
            }
            "clear" if !utilities.archive.list().is_empty() => {
                utilities.archive.clear();
                (None, true)
            }
            "group-reopen" | "group-forget" => {
                let group = utilities.closed_groups.take(&id);
                let changed = group.is_some();
                (
                    group
                        .filter(|_| action == "group-reopen")
                        .map(|group| group_tabs(&group)),
                    changed,
                )
            }
            "save-set" => {
                let name: String = pages::parameter(route, "name")
                    .trim()
                    .chars()
                    .take(MAX_SET_NAME)
                    .collect();
                let name = if name.trim().is_empty() {
                    "Saved tabs".to_owned()
                } else {
                    name.trim().to_owned()
                };
                let added = utilities.tab_sets.add(ClosedGroup {
                    id: format!("{:032x}", rand::random::<u128>()),
                    name,
                    closed_at: now_ms() as i64,
                    tabs: open_tabs.unwrap_or_default(),
                    split: None,
                });
                (None, added.is_some())
            }
            "open-set" => (
                utilities
                    .tab_sets
                    .list()
                    .iter()
                    .find(|set| set.id == id)
                    .map(group_tabs),
                false,
            ),
            "remove-set" => {
                let removed = utilities.tab_sets.take(&id).is_some();
                // Its routine goes with it.
                utilities.routines.retain(|routine| routine.set_id != id);
                (None, removed)
            }
            "routine" => {
                let set = pages::parameter(route, "set");
                let days: Vec<u8> = route
                    .query_pairs()
                    .filter(|(key, _)| key == "day")
                    .filter_map(|(_, day)| day.parse().ok())
                    .collect();
                let workspace = pages::parameter(route, "workspace");
                let last_run = utilities
                    .routines
                    .iter()
                    .find(|routine| routine.set_id == set)
                    .and_then(|routine| routine.last_run.clone());
                let known = utilities.tab_sets.list().iter().any(|one| one.id == set);
                match routine_from(
                    &set,
                    &days,
                    &pages::parameter(route, "time"),
                    Some(&workspace),
                    last_run,
                )
                .filter(|_| known)
                {
                    Some(routine) => {
                        utilities.routines.retain(|one| one.set_id != set);
                        utilities.routines.push(routine);
                        let extra = utilities.routines.len().saturating_sub(MAX_ROUTINES);
                        utilities.routines.drain(..extra);
                        (None, true)
                    }
                    None => {
                        // Nothing to save without a day and a time: the editor stays open.
                        back = pages::make_url(ARCHIVE_URL, &[("edit", &set)]);
                        (None, false)
                    }
                }
            }
            "routine-remove" => {
                let set = pages::parameter(route, "set");
                let before = utilities.routines.len();
                utilities.routines.retain(|routine| routine.set_id != set);
                (None, utilities.routines.len() != before)
            }
            "after" => match pages::parameter(route, "days").parse::<u8>() {
                Ok(days) if ARCHIVE_CHOICES.contains(&days) => {
                    utilities.archive_after_days = days;
                    (None, true)
                }
                _ => (None, false),
            },
            _ => (None, false),
        };
        if changed {
            profile.changed();
        }
        (reopen, changed)
    };
    load_tab(window, origin, &back);
    let opened = reopen
        .and_then(|tabs| open_here(window, tabs, true))
        .is_some();
    if changed && !opened {
        persist_sessions();
    }
}

/// Archives the tabs left unused longer than Settings allows, as the original checked each minute.
fn archive_idle(window: &BrowserWindow) {
    let (profile, days) = {
        let state = window.borrow();
        if state.private || state.window.is_none() {
            return;
        }
        let days = state
            .profile
            .lock()
            .map_or(0, |profile| profile.data.tab_utilities.archive_after_days);
        (state.profile.clone(), days)
    };
    if days == 0 {
        return;
    }
    let now = now_ms() as i64;
    let chosen: Vec<(TabId, SavedTab, i64)> = {
        let state = window.borrow();
        let candidates: Vec<IdleCandidate> = state
            .tabs
            .iter()
            .map(|tab| IdleCandidate {
                url: &tab.saved.url,
                pinned: tab.saved.pinned,
                active: tab.id == state.active,
                in_split: state.split.is_some_and(|pair| pair.contains(&tab.id)),
                audible: tab.audible.audible(),
                dev_tools: tab
                    .view
                    .as_ref()
                    .and_then(|view| view.browser())
                    .and_then(|browser| browser.host())
                    .is_some_and(|host| host.has_dev_tools() != 0),
                last_active_at: tab.last_active_at,
            })
            .collect();
        idle_tabs(&candidates, days, now)
            .into_iter()
            .map(|index| {
                let tab = &state.tabs[index];
                (tab.id, tab.saved.clone(), tab.last_active_at)
            })
            .collect()
    };
    if chosen.is_empty() {
        return;
    }
    if let Ok(mut profile) = profile.lock() {
        profile.data.tab_utilities.archive.add(
            chosen
                .iter()
                .map(|(_, saved, last_active_at)| ArchivedTab {
                    id: format!("{:032x}", rand::random::<u128>()),
                    url: saved.url.clone(),
                    title: saved.title.clone(),
                    container: None,
                    archived_at: now,
                    last_active_at: *last_active_at,
                    by_hand: false,
                })
                .collect(),
        );
        profile.changed();
    }
    for (id, _, _) in chosen {
        close_tab_with_history(window, id, false);
    }
}

/// Opens the saved tab sets whose routines are due, in their workspaces, as the original did.
fn run_routines(window: &BrowserWindow) {
    let profile = window.borrow().profile.clone();
    let now = Zoned::now();
    let due: Vec<(Option<u64>, PageList)> = {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        let utilities = &mut profile.data.tab_utilities;
        let mut due = Vec::new();
        for routine in &mut utilities.routines {
            if !routine.is_due(&now) {
                continue;
            }
            routine.mark_run(&now);
            if let Some(set) = utilities
                .tab_sets
                .list()
                .iter()
                .find(|set| set.id == routine.set_id)
            {
                due.push((
                    routine.workspace.as_deref().and_then(|id| id.parse().ok()),
                    group_tabs(set),
                ));
            }
        }
        if !due.is_empty() {
            profile.changed();
        }
        due
    };
    for (workspace, tabs) in due {
        let known = workspace.filter(|id| {
            profile
                .lock()
                .is_ok_and(|profile| profile.data.workspaces.iter().any(|one| one.id == *id))
        });
        if let Some(id) = known {
            switch_workspace(window, id);
        }
        open_here(window, tabs, true);
    }
}

pub(super) fn archive_page(route: &Url, data: &Data, private: bool) -> String {
    if private {
        return empty_state(
            "archive",
            "Not in a private window",
            "Archived and snoozed tabs are unavailable in private windows.",
            false,
        );
    }
    let utilities = &data.tab_utilities;
    let snoozed = utilities.snoozed.list();
    let workspaces: Vec<(String, String)> = data
        .workspaces
        .iter()
        .map(|workspace| (workspace.id.to_string(), workspace.name.clone()))
        .collect();
    let query = pages::parameter(route, "q");
    let editing = pages::parameter(route, "edit");
    archive::render(
        &ArchiveView {
            archived: utilities.archive.list(),
            snoozed: &snoozed,
            closed_groups: utilities.closed_groups.list(),
            tab_sets: utilities.tab_sets.list(),
            routines: &utilities.routines,
            workspaces: &workspaces,
            archive_after_days: utilities.archive_after_days,
            query: &query,
            editing: (!editing.is_empty()).then_some(editing.as_str()),
        },
        &jiff::tz::TimeZone::system(),
    )
}

fn sidebar_target(params: Option<&ContextMenuParams>, prefix: &str) -> Option<u64> {
    let link = Url::parse(&CefString::from(&params?.link_url()).to_string()).ok()?;
    if link.scheme() != "https" || link.host_str() != Some(super::vertical_tabs::ACTION_HOST) {
        return None;
    }
    link.path().strip_prefix(prefix)?.parse().ok()
}

/// The site a right-clicked sidebar site button stands for.
fn rail_site(params: Option<&ContextMenuParams>) -> Option<String> {
    let link = Url::parse(&CefString::from(&params?.link_url()).to_string()).ok()?;
    super::sidebar_sites::rail_target(&link)
}

wrap_context_menu_handler! {
    pub(super) struct SidebarContextMenu { window: WindowId }

    impl ContextMenuHandler {
        fn on_before_context_menu(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, params: Option<&mut ContextMenuParams>, model: Option<&mut MenuModel>) {
            let Some(model) = model else { return };
            model.clear();
            if let Some(address) = rail_site(params.as_deref()) {
                super::sidebar_sites::rail_menu(self.window, &address, model);
                return;
            }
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
            if let Some(address) = rail_site(params.as_deref()) {
                let Some(action) = super::sidebar_sites::rail_command(address, command) else { return 0 };
                enqueue(self.window, action);
                return 1;
            }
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
