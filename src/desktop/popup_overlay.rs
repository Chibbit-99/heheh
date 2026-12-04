use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write,
    sync::atomic::{AtomicU64, Ordering},
};

use base64::Engine;
use cef::*;
use scterra::{
    library::{KeyValue, forget_site_history},
    navigation::is_web,
    privacy::{
        SiteContentBlock,
        permissions::PERMISSION_LABELS,
        service::{Protection, site_authority},
        site_blocks,
        site_content::{SITE_CONTENT_BLOCKS, set_site_block},
    },
    profile::SavedTab,
    site_controls_view::{
        ForgetRule, QrGraphic, SITE_POPUP_WIDTH, SiteContentRowInput, SiteControlsInput,
        SitePermissionRowInput, SiteWorkspaceOption, site_controls_view,
    },
    site_font::{SiteFont, site_font_of},
    site_tweaks::site_of,
    tab_search_view::{
        PALETTE_HEIGHT, PALETTE_WIDTH, TabSearchAction, TabSearchItem, step_selection,
        tab_search_view,
    },
    tab_text::find_tab_text,
    tab_tools::tabs::{MIN_TAB_TEXT_QUERY, PutAwayKind, PutAwayTab, TabSearchRow, TabTextMatch},
};
use url::Url;

use super::{
    BrowserWindow, Command, TabId, WindowId, activate, active_chrome, active_id, active_saved,
    active_workspace, add_tab, browser, close_tab, enqueue, find, flush, focus_page, navigate,
    pages, persist_sessions, refresh_profile_chrome, site_appearance, state,
};

const ACTION_HOST: &str = "sc-overlay.invalid";
const AI_BLOCKED_KEY: &str = "ai-blocked-sites";
const FORGET_RULES_KEY: &str = "site-forget-rules";
const SITE_WORKSPACES_KEY: &str = "site-workspaces";

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub(super) enum Action {
    OpenTabSearch,
    ToggleSiteControls,
    StepSiteControls(isize),
    ConfirmSiteControls,
    CloseCurrent,
    RestoreFocus,
    RouteCurrent(Url),
    TabText(u64, TabId, String),
}

pub(super) enum ActiveKind {
    TabSearch {
        query: String,
        selected: usize,
        page_texts: HashMap<TabId, String>,
    },
    SiteControls {
        selected: usize,
        qr_open: bool,
        qr_copied: bool,
        content_open: bool,
        blocked_open: bool,
    },
}

pub(super) struct PopupHost {
    view: BrowserView,
    overlay: OverlayController,
}

pub(super) struct Popup {
    session: u64,
    kind: ActiveKind,
    dark: bool,
}

pub(super) fn attach(window: &BrowserWindow, native: &Window, context: &mut RequestContext) {
    let window_id = window.borrow().id;
    let css = pages::styles();
    let popup_css = include_str!("popup_overlay.css");
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; base-uri 'none'; form-action https://{ACTION_HOST}\"><title>Overlay</title><style>{css}{popup_css}</style></head><body></body></html>"
    );
    let encoded = base64::engine::general_purpose::STANDARD.encode(html);
    let address = format!("data:text/html;base64,{encoded}");
    let mut client = PopupClient::new(window_id, address.clone());
    let Some(view) = browser_view_create(
        Some(&mut client),
        Some(&CefString::from(address.as_str())),
        Some(&BrowserSettings::default()),
        None,
        Some(context),
        Some(&mut PopupDelegate::new()),
    ) else {
        return;
    };
    view.set_prefer_accelerators(1);
    let Some(overlay) =
        native.add_overlay_view(Some(&mut View::from(&view)), DockingMode::CUSTOM, 1)
    else {
        return;
    };
    overlay.set_visible(0);
    window.borrow_mut().popup_host = Some(PopupHost { view, overlay });
}

pub(super) fn run(window: &BrowserWindow, action: Action) {
    match action {
        Action::OpenTabSearch => open_tab_search(window),
        Action::ToggleSiteControls => toggle_site_controls(window),
        Action::StepSiteControls(delta) => step_site_controls(window, delta),
        Action::ConfirmSiteControls => confirm_site_controls(window),
        Action::CloseCurrent => {
            if window.borrow().popup.is_some() {
                close(window);
            }
        }
        Action::RestoreFocus => {
            let view = {
                let state = window.borrow();
                state
                    .popup
                    .as_ref()
                    .and(state.popup_host.as_ref())
                    .map(|host| host.view.clone())
            };
            if let Some(view) = view {
                view.request_focus();
                if let Some(host) = view.browser().and_then(|browser| browser.host()) {
                    host.set_focus(1);
                }
                if let Some(frame) = view.browser().and_then(|browser| browser.main_frame())
                    && CefString::from(&frame.url())
                        .to_string()
                        .starts_with("data:text/html;base64,")
                {
                    frame.execute_java_script(
                        Some(&CefString::from(
                            "if (!document.activeElement || !document.activeElement.closest?.('.popup-card')) { (document.getElementById('tab-search-input') || document.querySelector('.popup-card a[href]'))?.focus(); }",
                        )),
                        None,
                        0,
                    );
                }
            }
        }
        Action::RouteCurrent(route) => {
            let session = window.borrow().popup.as_ref().map(|p| p.session);
            if let Some(session) = session {
                handle_route(window, session, &route);
            }
        }
        Action::TabText(session, tab_id, text) => {
            let should_paint = {
                let mut state = window.borrow_mut();
                let Some(popup) = state.popup.as_mut().filter(|p| p.session == session) else {
                    return;
                };
                if let ActiveKind::TabSearch {
                    query, page_texts, ..
                } = &mut popup.kind
                {
                    page_texts.insert(tab_id, text);
                    query.trim().encode_utf16().count() >= MIN_TAB_TEXT_QUERY
                } else {
                    false
                }
            };
            if should_paint {
                paint_current(window);
            }
        }
    }
}

pub(super) fn resize(window: &BrowserWindow, bounds: &Rect) {
    let (overlay, active) = {
        let state = window.borrow();
        (
            state.popup_host.as_ref().map(|host| host.overlay.clone()),
            state.popup.is_some(),
        )
    };
    if let Some(overlay) = overlay.filter(|overlay| overlay.is_valid() != 0) {
        overlay.set_bounds(Some(&Rect {
            x: 0,
            y: 0,
            width: bounds.width,
            height: bounds.height,
        }));
        if active {
            paint_current(window);
        }
    }
}

pub(super) fn close(window: &BrowserWindow) {
    let (had_popup, host) = {
        let mut state = window.borrow_mut();
        let had = state.popup.take().is_some();
        let host = state
            .popup_host
            .as_ref()
            .map(|h| (h.view.clone(), h.overlay.clone()));
        (had, host)
    };
    if let Some((view, overlay)) = host {
        if overlay.is_valid() != 0 {
            overlay.set_visible(0);
        }
        if let Some(frame) = view.browser().and_then(|browser| browser.main_frame())
            && CefString::from(&frame.url())
                .to_string()
                .starts_with("data:text/html;base64,")
        {
            frame.execute_java_script(
                Some(&CefString::from("document.body.innerHTML='';")),
                None,
                0,
            );
        }
    }
    if had_popup {
        focus_page(window);
    }
}

fn matches_session(window: &BrowserWindow, session: u64) -> bool {
    window
        .borrow()
        .popup
        .as_ref()
        .is_some_and(|popup| popup.session == session)
}

fn activate_popup(window: &BrowserWindow, kind: ActiveKind) -> Option<u64> {
    let (session, view, overlay, size) = {
        let mut state = window.borrow_mut();
        let native = state.window.clone()?;
        let host = state.popup_host.as_ref()?;
        let view = host.view.clone();
        let overlay = host.overlay.clone();
        let dark = state
            .profile
            .lock()
            .is_ok_and(|profile| profile.data.settings.theme.is_dark(state.system_dark));
        let session = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
        state.popup = Some(Popup {
            session,
            kind,
            dark,
        });
        (session, view, overlay, native.size())
    };
    if overlay.is_valid() != 0 {
        overlay.set_bounds(Some(&Rect {
            x: 0,
            y: 0,
            width: size.width,
            height: size.height,
        }));
        overlay.set_visible(1);
    }
    view.request_focus();
    if let Some(host) = view.browser().and_then(|browser| browser.host()) {
        host.set_focus(1);
    }
    paint_current(window);
    Some(session)
}

fn open_tab_search(window: &BrowserWindow) {
    let already_tab_search = window
        .borrow()
        .popup
        .as_ref()
        .is_some_and(|popup| matches!(popup.kind, ActiveKind::TabSearch { .. }));
    if already_tab_search {
        close(window);
        return;
    }
    let Some(session) = activate_popup(
        window,
        ActiveKind::TabSearch {
            query: String::new(),
            selected: 0,
            page_texts: HashMap::new(),
        },
    ) else {
        return;
    };
    let (window_id, sources) = {
        let state = window.borrow();
        let sources = state
            .tabs
            .iter()
            .filter(|tab| is_web(&tab.saved.url))
            .filter_map(|tab| Some((tab.id, tab.view.clone()?)))
            .collect::<Vec<_>>();
        (state.id, sources)
    };
    for (tab_id, view) in sources {
        if let Some(frame) = view.browser().and_then(|browser| browser.main_frame()) {
            frame.source(Some(&mut PageTextVisitor::new(window_id, session, tab_id)));
        }
    }
}

fn toggle_site_controls(window: &BrowserWindow) {
    let already_site_controls = window
        .borrow()
        .popup
        .as_ref()
        .is_some_and(|popup| matches!(popup.kind, ActiveKind::SiteControls { .. }));
    if std::env::var_os("SCTERRA_SMOKE_TRACE").is_some() {
        let anchor = active_chrome(window).map(|c| c.site_controls_anchor());
        eprintln!(
            "[trace] toggle_site_controls already={already_site_controls} url={} anchor={anchor:?}",
            active_saved(window).url
        );
    }
    if already_site_controls {
        close(window);
        return;
    }
    let saved = active_saved(window);
    if !is_web(&saved.url) {
        return;
    }
    activate_popup(
        window,
        ActiveKind::SiteControls {
            selected: 0,
            qr_open: false,
            qr_copied: false,
            content_open: false,
            blocked_open: false,
        },
    );
}

pub(super) fn handle_key_code(window_id: WindowId, key: i32) -> bool {
    let Some(window) = state(window_id) else {
        return false;
    };
    let is_site_controls = {
        let state = window.borrow();
        let Some(popup) = state.popup.as_ref() else {
            return false;
        };
        matches!(popup.kind, ActiveKind::SiteControls { .. })
    };
    if std::env::var_os("SCTERRA_SMOKE_TRACE").is_some() {
        eprintln!("[trace] handle_key_code key={key} is_site_controls={is_site_controls}");
    }
    if key == 27 {
        enqueue(window_id, Command::Popup(Action::CloseCurrent));
        return true;
    }
    if is_site_controls {
        match key {
            40 => {
                enqueue(window_id, Command::Popup(Action::StepSiteControls(1)));
                return true;
            }
            38 => {
                enqueue(window_id, Command::Popup(Action::StepSiteControls(-1)));
                return true;
            }
            13 => {
                enqueue(window_id, Command::Popup(Action::ConfirmSiteControls));
                return true;
            }
            _ => {}
        }
    }
    false
}

fn site_control_routes(window: &BrowserWindow) -> Vec<String> {
    let (saved, qr_open, content_open, profile) = {
        let state = window.borrow();
        let Some(popup) = state.popup.as_ref() else {
            return Vec::new();
        };
        let ActiveKind::SiteControls {
            qr_open,
            content_open,
            ..
        } = popup.kind
        else {
            return Vec::new();
        };
        let Some(tab) = state.tabs.iter().find(|t| t.id == state.active) else {
            return Vec::new();
        };
        (
            tab.saved.clone(),
            qr_open,
            content_open,
            state.profile.clone(),
        )
    };
    let mut routes = vec![
        format!("https://{ACTION_HOST}/site/qr-toggle"),
        format!("https://{ACTION_HOST}/close"),
    ];
    if qr_open {
        routes.push(format!("https://{ACTION_HOST}/site/copy-link"));
    } else {
        let origin = Url::parse(&saved.url)
            .ok()
            .map(|u| u.origin().ascii_serialization())
            .unwrap_or_default();
        if let Ok(profile) = profile.lock() {
            if profile.data.settings.privacy.tracking_protection != Protection::Off {
                routes.push(format!("https://{ACTION_HOST}/site/tracking"));
            }
            routes.push(format!("https://{ACTION_HOST}/site/ai"));
            routes.push(format!("https://{ACTION_HOST}/site/zoom-out"));
            routes.push(format!("https://{ACTION_HOST}/site/zoom-reset"));
            routes.push(format!("https://{ACTION_HOST}/site/zoom-in"));
            for font in ["default", "serif", "sans", "mono"] {
                routes.push(format!("https://{ACTION_HOST}/site/font?value={font}"));
            }
            routes.push(format!("https://{ACTION_HOST}/site/content-toggle"));
            if content_open {
                for (kind, ..) in SITE_CONTENT_BLOCKS {
                    routes.push(format!(
                        "https://{ACTION_HOST}/site/content?kind={}",
                        content_block_id(*kind)
                    ));
                }
            }
            for entry in profile.data.library.permissions.list() {
                if entry.origin == origin {
                    routes.push(pages::make_url(
                        &format!("https://{ACTION_HOST}/site/permission"),
                        &[("name", &entry.permission)],
                    ));
                }
            }
        }
    }
    routes.push(format!("https://{ACTION_HOST}/site/forget-now"));
    routes.push(format!("https://{ACTION_HOST}/site/settings"));
    routes
}

fn step_site_controls(window: &BrowserWindow, delta: isize) {
    let total = site_control_routes(window).len();
    if total == 0 {
        return;
    }
    let changed = {
        let mut state = window.borrow_mut();
        if let Some(popup) = state.popup.as_mut()
            && let ActiveKind::SiteControls { selected, .. } = &mut popup.kind
        {
            let next = ((*selected as isize) + delta).rem_euclid(total as isize) as usize;
            let updated = next != *selected;
            *selected = next;
            updated
        } else {
            false
        }
    };
    if changed {
        paint_current(window);
    }
}

fn confirm_site_controls(window: &BrowserWindow) {
    let routes = site_control_routes(window);
    if routes.is_empty() {
        return;
    }
    let target = {
        let state = window.borrow();
        let Some(popup) = state.popup.as_ref() else {
            return;
        };
        let ActiveKind::SiteControls { selected, .. } = popup.kind else {
            return;
        };
        let idx = selected.min(routes.len() - 1);
        (popup.session, routes[idx].clone())
    };
    if let Ok(route) = Url::parse(&target.1) {
        handle_route(window, target.0, &route);
    }
}

struct TabSearchData {
    query: String,
    selected: usize,
    rows: Vec<TabSearchRow>,
    text_matches: Vec<TabTextMatch>,
    put_away: Vec<PutAwayTab>,
}

fn collect_tab_search_data(window: &BrowserWindow) -> Option<TabSearchData> {
    let state = window.borrow();
    let popup = state.popup.as_ref()?;
    let ActiveKind::TabSearch {
        query,
        selected,
        page_texts,
    } = &popup.kind
    else {
        return None;
    };
    let workspace_names: HashMap<u64, String> = state
        .profile
        .lock()
        .map(|p| {
            p.data
                .workspaces
                .iter()
                .map(|ws| (ws.id, ws.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    let multi_ws = workspace_names.len() > 1;
    let rows = state
        .tabs
        .iter()
        .map(|tab| {
            let muted = tab
                .view
                .as_ref()
                .and_then(|v| v.browser())
                .and_then(|b| b.host())
                .is_some_and(|h| h.is_audio_muted() != 0);
            TabSearchRow {
                id: tab.id,
                title: if tab.saved.title.trim().is_empty() {
                    tab.saved.url.clone()
                } else {
                    tab.saved.title.clone()
                },
                url: tab.saved.url.clone(),
                favicon_url: None,
                is_loading: tab.loading,
                pinned: tab.saved.pinned,
                audible: false,
                muted,
                workspace_name: multi_ws
                    .then(|| workspace_names.get(&tab.saved.workspace).cloned())
                    .flatten(),
                last_active_at: tab.last_active_at,
            }
        })
        .collect::<Vec<_>>();

    let mut text_matches = Vec::new();
    if query.trim().encode_utf16().count() >= MIN_TAB_TEXT_QUERY {
        for tab in &rows {
            if let Some(text) = page_texts.get(&tab.id)
                && let Some(found) = find_tab_text(tab.id, text, query)
            {
                text_matches.push(found);
            }
        }
    }

    let mut put_away = Vec::new();
    for (index, closed) in state.closed.iter().enumerate() {
        put_away.push(PutAwayTab {
            key: format!("closed:{index}"),
            kind: PutAwayKind::Closed,
            title: if closed.title.trim().is_empty() {
                closed.url.clone()
            } else {
                closed.title.clone()
            },
            url: closed.url.clone(),
        });
    }
    if !state.private
        && let Ok(profile) = state.profile.lock()
    {
        for archived in profile.data.tab_utilities.archive.list() {
            put_away.push(PutAwayTab {
                key: format!("archived:{}", archived.id),
                kind: PutAwayKind::Archived,
                title: archived.title.clone(),
                url: archived.url.clone(),
            });
        }
        for snoozed in profile.data.tab_utilities.snoozed.list() {
            put_away.push(PutAwayTab {
                key: format!("snoozed:{}", snoozed.id),
                kind: PutAwayKind::Snoozed,
                title: snoozed.title.clone(),
                url: snoozed.url.clone(),
            });
        }
    }

    Some(TabSearchData {
        query: query.clone(),
        selected: *selected,
        rows,
        text_matches,
        put_away,
    })
}

fn step_tab_selection(window: &BrowserWindow, session: u64, delta: isize) {
    let Some(data) = collect_tab_search_data(window) else {
        return;
    };
    let view = tab_search_view(
        &data.query,
        data.selected,
        &data.rows,
        &data.text_matches,
        &data.put_away,
    );
    let total = view.items.len();
    if total == 0 {
        return;
    }
    let changed = {
        let mut state = window.borrow_mut();
        let Some(popup) = state.popup.as_mut().filter(|p| p.session == session) else {
            return;
        };
        if let ActiveKind::TabSearch { selected, .. } = &mut popup.kind {
            let next = step_selection(view.selected_index, total, delta);
            let updated = next != *selected;
            *selected = next;
            updated
        } else {
            false
        }
    };
    if changed {
        paint_current(window);
    }
}

fn confirm_selection(window: &BrowserWindow, session: u64) {
    if !matches_session(window, session) {
        return;
    }
    let Some(data) = collect_tab_search_data(window) else {
        return;
    };
    let view = tab_search_view(
        &data.query,
        data.selected,
        &data.rows,
        &data.text_matches,
        &data.put_away,
    );
    let action = view
        .items
        .get(view.selected_index)
        .map(|item| item.action(&data.query));
    match action {
        Some(TabSearchAction::PickTab { id, find: find_opt }) => {
            close(window);
            activate(window, id);
            if let Some(find_query) = find_opt.filter(|q| !q.is_empty()) {
                if let Some(chrome) = active_chrome(window) {
                    chrome.open_find_with(&find_query);
                }
                find(window, &find_query, true, false);
            }
        }
        Some(TabSearchAction::ReopenPutAway { key }) => {
            close(window);
            reopen_put_away(window, &key);
        }
        None => {}
    }
}

fn reopen_put_away(window: &BrowserWindow, key: &str) {
    let workspace = active_workspace(window);
    if let Some(idx_str) = key.strip_prefix("closed:") {
        if let Ok(index) = idx_str.parse::<usize>() {
            let saved = window.borrow_mut().closed.remove(index);
            if let Some(saved) = saved {
                add_tab(window, saved, true);
            }
        }
        return;
    }
    let profile = window.borrow().profile.clone();
    let reopened = if let Some(id) = key.strip_prefix("archived:") {
        profile.lock().ok().and_then(|mut profile| {
            let tab = profile.data.tab_utilities.archive.take(id)?;
            profile.changed();
            flush(&mut profile);
            Some((tab.url, tab.title))
        })
    } else if let Some(id) = key.strip_prefix("snoozed:") {
        profile.lock().ok().and_then(|mut profile| {
            let tab = profile.data.tab_utilities.snoozed.take(id)?;
            profile.changed();
            flush(&mut profile);
            Some((tab.url, tab.title))
        })
    } else {
        None
    };
    if let Some((url, title)) = reopened {
        add_tab(
            window,
            SavedTab {
                url,
                title,
                workspace,
                ..SavedTab::default()
            },
            true,
        );
    }
}

fn parse_content_block(name: &str) -> Option<SiteContentBlock> {
    match name {
        "scripts" => Some(SiteContentBlock::Scripts),
        "images" => Some(SiteContentBlock::Images),
        "popups" => Some(SiteContentBlock::Popups),
        "drm" => Some(SiteContentBlock::Drm),
        _ => None,
    }
}

fn content_block_id(kind: SiteContentBlock) -> &'static str {
    match kind {
        SiteContentBlock::Scripts => "scripts",
        SiteContentBlock::Images => "images",
        SiteContentBlock::Popups => "popups",
        SiteContentBlock::Drm => "drm",
    }
}

fn handle_route(window: &BrowserWindow, session: u64, route: &Url) {
    if !matches_session(window, session) {
        return;
    }
    let path = route.path().trim_start_matches('/');
    if std::env::var_os("SCTERRA_SMOKE_TRACE").is_some() {
        eprintln!("[trace] handle_route path={path} route={route}");
    }
    match path {
        "close" => close(window),
        "tab-search/query" => {
            let next_query = pages::parameter(route, "q");
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::TabSearch {
                        query, selected, ..
                    } = &mut popup.kind
                    && *query != next_query
                {
                    *query = next_query;
                    *selected = 0;
                }
            }
            paint_current(window);
        }
        "tab-search/step" => {
            let next_query = pages::parameter(route, "q");
            let delta = pages::parameter(route, "delta")
                .parse::<isize>()
                .unwrap_or(1);
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::TabSearch {
                        query, selected, ..
                    } = &mut popup.kind
                    && *query != next_query
                {
                    *query = next_query;
                    *selected = 0;
                }
            }
            step_tab_selection(window, session, delta);
        }
        "tab-search/confirm" => {
            let next_query = pages::parameter(route, "q");
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::TabSearch {
                        query, selected, ..
                    } = &mut popup.kind
                    && *query != next_query
                {
                    *query = next_query;
                    *selected = 0;
                }
            }
            confirm_selection(window, session);
        }
        "tab-search/pick" => {
            let Ok(id) = pages::parameter(route, "id").parse::<TabId>() else {
                return;
            };
            let find_query = pages::parameter(route, "find");
            close(window);
            activate(window, id);
            if !find_query.is_empty() {
                if let Some(chrome) = active_chrome(window) {
                    chrome.open_find_with(&find_query);
                }
                find(window, &find_query, true, false);
            }
        }
        "tab-search/close-tab" => {
            let Ok(id) = pages::parameter(route, "id").parse::<TabId>() else {
                return;
            };
            close_tab(window, id);
            paint_current(window);
        }
        "tab-search/reopen" => {
            let key = pages::parameter(route, "key");
            close(window);
            reopen_put_away(window, &key);
        }
        "site/qr-toggle" => {
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::SiteControls {
                        qr_open, qr_copied, ..
                    } = &mut popup.kind
                {
                    *qr_open = !*qr_open;
                    *qr_copied = false;
                }
            }
            paint_current(window);
        }
        "site/copy-link" => {
            let url = active_saved(window).url;
            if let Some(chrome) = active_chrome(window) {
                chrome.copy_text(&url);
            }
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::SiteControls { qr_copied, .. } = &mut popup.kind
                {
                    *qr_copied = true;
                }
            }
            paint_current(window);
        }
        "site/tracking" => {
            let url = active_saved(window).url;
            if let Some(authority) = site_authority(&url) {
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    if profile.data.settings.privacy.tracking_protection == Protection::Off {
                        profile.data.settings.privacy.tracking_protection = Protection::Standard;
                        profile.data.settings.privacy.off_hosts.remove(&authority);
                    } else if !profile.data.settings.privacy.off_hosts.remove(&authority) {
                        profile.data.settings.privacy.off_hosts.insert(authority);
                    }
                    profile.changed();
                    flush(&mut profile);
                }
                if let Some(browser) = browser(window) {
                    browser.reload();
                }
            }
            paint_current(window);
        }
        "site/blocked-toggle" => {
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::SiteControls { blocked_open, .. } = &mut popup.kind
                {
                    *blocked_open = !*blocked_open;
                }
            }
            paint_current(window);
        }
        "site/ai" => {
            let url = active_saved(window).url;
            if let Some(site) = site_of(&url) {
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    let mut set = read_string_set(&profile.data.library.values, AI_BLOCKED_KEY);
                    if !set.remove(&site) {
                        set.insert(site);
                    }
                    write_string_set(&mut profile.data.library.values, AI_BLOCKED_KEY, &set);
                    profile.changed();
                    flush(&mut profile);
                }
            }
            paint_current(window);
        }
        "site/forget" => {
            let url = active_saved(window).url;
            let mode =
                ForgetRule::parse(&pages::parameter(route, "mode")).unwrap_or(ForgetRule::Keep);
            if let Some(site) = site_of(&url) {
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    let mut map = read_string_map(&profile.data.library.values, FORGET_RULES_KEY);
                    if mode == ForgetRule::Keep {
                        map.remove(&site);
                    } else {
                        map.insert(site, mode.as_str().to_owned());
                    }
                    write_string_map(&mut profile.data.library.values, FORGET_RULES_KEY, &map);
                    profile.changed();
                    flush(&mut profile);
                }
            }
            paint_current(window);
        }
        "site/zoom-in" => {
            adjust_zoom(window, Some(0.5));
            paint_current(window);
        }
        "site/zoom-out" => {
            adjust_zoom(window, Some(-0.5));
            paint_current(window);
        }
        "site/zoom-reset" => {
            adjust_zoom(window, None);
            paint_current(window);
        }
        "site/font" => {
            let url = active_saved(window).url;
            if let (Some(site), Some(font)) = (
                site_of(&url),
                SiteFont::parse(&pages::parameter(route, "value")),
            ) {
                let profile = window.borrow().profile.clone();
                site_appearance::set_site_font(&profile, &site, font);
            }
            paint_current(window);
        }
        "site/workspace" => {
            let url = active_saved(window).url;
            let value = pages::parameter(route, "id");
            if let Some(site) = site_of(&url) {
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    let mut map =
                        read_string_map(&profile.data.library.values, SITE_WORKSPACES_KEY);
                    if value.is_empty() {
                        map.remove(&site);
                    } else if value.parse::<u64>().is_ok() {
                        map.insert(site, value);
                    }
                    write_string_map(&mut profile.data.library.values, SITE_WORKSPACES_KEY, &map);
                    profile.changed();
                    flush(&mut profile);
                }
            }
            paint_current(window);
        }
        "site/content-toggle" => {
            {
                let mut state = window.borrow_mut();
                if let Some(popup) = state.popup.as_mut()
                    && let ActiveKind::SiteControls { content_open, .. } = &mut popup.kind
                {
                    *content_open = !*content_open;
                }
            }
            paint_current(window);
        }
        "site/content" => {
            let url = active_saved(window).url;
            if let (Some(site), Some(kind)) = (
                site_of(&url),
                parse_content_block(&pages::parameter(route, "kind")),
            ) {
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    let currently_blocked =
                        site_blocks(&profile.data.settings.privacy.site_content, &url, kind);
                    set_site_block(
                        &mut profile.data.settings.privacy.site_content,
                        &site,
                        kind,
                        !currently_blocked,
                    );
                    profile.changed();
                    flush(&mut profile);
                }
                if let Some(browser) = browser(window) {
                    browser.reload();
                }
            }
            paint_current(window);
        }
        "site/permission" => {
            let url = active_saved(window).url;
            let perm = pages::parameter(route, "name");
            if let Ok(parsed) = Url::parse(&url) {
                let origin = parsed.origin().ascii_serialization();
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    let had = profile
                        .data
                        .library
                        .permissions
                        .get(&origin, &perm)
                        .is_some();
                    profile.data.library.permissions.revoke(&origin, &perm);
                    if had {
                        profile.changed();
                        flush(&mut profile);
                    }
                }
            }
            paint_current(window);
        }
        "site/forget-now" => {
            let url = active_saved(window).url;
            close(window);
            forget_site_now(window, &url);
        }
        "site/settings" => {
            close(window);
            navigate(window, "sc://settings/");
        }
        _ => {}
    }
}

pub(super) fn forget_site_now(window: &BrowserWindow, url: &str) {
    let Some(site) = site_of(url) else {
        return;
    };
    let (profile, context) = {
        let state = window.borrow();
        (state.profile.clone(), state.context.clone())
    };
    if let Ok(mut profile) = profile.lock()
        && !forget_site_history(&mut profile.data.history, &site).is_empty()
    {
        profile.changed();
        flush(&mut profile);
    }
    if let Some(cookies) = context.cookie_manager(None) {
        for scheme in ["https", "http"] {
            let target = format!("{scheme}://{site}");
            cookies.delete_cookies(Some(&CefString::from(target.as_str())), None, None);
        }
    }
    refresh_profile_chrome(&profile);
    if let Some(browser) = browser(window) {
        browser.reload();
    }
}

pub(super) fn forget_rule_for_site(values: &KeyValue, url: &str) -> ForgetRule {
    let Some(site) = site_of(url) else {
        return ForgetRule::Keep;
    };
    read_string_map(values, FORGET_RULES_KEY)
        .get(&site)
        .and_then(|mode| ForgetRule::parse(mode))
        .unwrap_or(ForgetRule::Keep)
}

fn adjust_zoom(window: &BrowserWindow, step: Option<f64>) {
    if let Some(host) = browser(window).and_then(|browser| browser.host()) {
        let level = step.map_or(0.0, |delta| (host.zoom_level() + delta).clamp(-5.0, 5.0));
        host.set_zoom_level(level);
        let active = active_id(window);
        if let Some(tab) = window
            .borrow_mut()
            .tabs
            .iter_mut()
            .find(|tab| tab.id == active)
        {
            tab.saved.zoom = level;
        }
        persist_sessions();
    }
}

pub(super) fn paint_current(window: &BrowserWindow) {
    let (frame, session, html, rows_only, flags, is_tab_search) = {
        let state = window.borrow();
        let Some(popup) = state.popup.as_ref() else {
            return;
        };
        let Some(host) = state.popup_host.as_ref() else {
            return;
        };
        let Some(frame) = host.view.browser().and_then(|browser| browser.main_frame()) else {
            return;
        };
        let bounds = state.window.as_ref().map_or(
            Size {
                width: 1200,
                height: 800,
            },
            |w| w.size(),
        );
        let flags = state
            .profile
            .lock()
            .map(|p| p.data.settings.flags.clone())
            .unwrap_or_default();
        let is_tab_search = matches!(popup.kind, ActiveKind::TabSearch { .. });
        let session = popup.session;
        let dark = popup.dark;
        drop(state);

        if is_tab_search {
            let Some((full, rows)) = render_tab_search_html(window, &bounds, dark, session) else {
                return;
            };
            (frame, session, full, Some(rows), flags, true)
        } else {
            let Some(full) = render_site_controls_html(window, &bounds, dark) else {
                return;
            };
            (frame, session, full, None, flags, false)
        }
    };
    if !CefString::from(&frame.url())
        .to_string()
        .starts_with("data:text/html;base64,")
    {
        return;
    }
    let Ok(html_json) = serde_json::to_string(&html) else {
        return;
    };
    let flag_refs = flags.iter().map(String::as_str).collect::<Vec<_>>();
    let fun_script = scterra::fun_flags::apply_fun_flags_script(&flag_refs);
    let script = if is_tab_search {
        let rows_json =
            serde_json::to_string(rows_only.as_deref().unwrap_or_default()).unwrap_or_default();
        format!(
            r#"(() => {{
  const existing = document.querySelector('.popup-backdrop[data-session="{session}"]');
  const list = document.getElementById('tab-search-list');
  if (existing && list) {{
    list.innerHTML = {rows_json};
  }} else {{
    document.body.innerHTML = {html_json};
    const input = document.getElementById('tab-search-input');
    if (input) {{
      input.focus();
      input.addEventListener('input', () => {{
        location.replace('https://{ACTION_HOST}/tab-search/query?q=' + encodeURIComponent(input.value));
      }});
      input.addEventListener('keydown', (e) => {{
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {{
          e.preventDefault();
          const d = e.key === 'ArrowDown' ? 1 : -1;
          location.replace('https://{ACTION_HOST}/tab-search/step?delta=' + d + '&q=' + encodeURIComponent(input.value));
        }}
      }});
    }}
  }}
  document.querySelector('[data-selected="true"]')?.scrollIntoView({{ block: 'nearest' }});
  {fun_script}
}})();"#
        )
    } else {
        format!(
            r#"(() => {{
  const activeHref = document.activeElement?.getAttribute?.('href');
  document.body.innerHTML = {html_json};
  const items = [...document.querySelectorAll('.popup-card a[href], .popup-card select')];
  if (window.__scSiteSession !== {session}) {{
    window.__scSiteSession = {session};
    window.__scSiteIdx = 0;
  }}
  let restored = false;
  if (activeHref) {{
    const idx = items.findIndex((el) => el.getAttribute('href') === activeHref);
    if (idx >= 0) {{ window.__scSiteIdx = idx; items[idx].focus(); restored = true; }}
  }}
  if (!restored && items.length > 0) {{
    const idx = Math.min(window.__scSiteIdx || 0, items.length - 1);
    window.__scSiteIdx = idx;
    items[idx].focus();
    requestAnimationFrame(() => {{
      if (!document.activeElement?.closest?.('.popup-card')) items[idx]?.focus();
    }});
  }}
  if (!window.__scSiteKeyBound) {{
    window.__scSiteKeyBound = true;
    window.addEventListener('keydown', (e) => {{
      if (document.getElementById('tab-search-input')) return;
      const list = [...document.querySelectorAll('.popup-card a[href], .popup-card select')];
      if (!list.length) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {{
        if (document.activeElement?.tagName === 'SELECT') return;
        e.preventDefault();
        const step = e.key === 'ArrowDown' ? 1 : -1;
        const cur = list.indexOf(document.activeElement);
        const base = cur >= 0 ? cur : (window.__scSiteIdx || 0);
        const next = (base + step + list.length) % list.length;
        window.__scSiteIdx = next;
        list[next]?.focus();
      }} else if (e.key === 'Enter' || e.key === ' ') {{
        if (document.activeElement?.tagName === 'SELECT') return;
        const active = document.activeElement?.closest?.('.popup-card a[href]');
        const target = active || list[window.__scSiteIdx || 0];
        const href = target?.getAttribute?.('href');
        if (href && (e.key === 'Enter' || target?.getAttribute?.('role') === 'switch')) {{
          e.preventDefault();
          location.replace(href);
        }}
      }}
    }}, true);
  }}
  document.getElementById('sc-forget-select')?.addEventListener('change', (e) => {{
    location.replace('https://{ACTION_HOST}/site/forget?mode=' + encodeURIComponent(e.target.value));
  }});
  document.getElementById('sc-workspace-select')?.addEventListener('change', (e) => {{
    location.replace('https://{ACTION_HOST}/site/workspace?id=' + encodeURIComponent(e.target.value));
  }});
  {fun_script}
}})();"#
        )
    };
    frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
}

fn host_label(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|parsed| {
            parsed
                .host_str()
                .map(|h| h.strip_prefix("www.").unwrap_or(h).to_owned())
        })
        .unwrap_or_default()
}

fn render_tab_search_html(
    window: &BrowserWindow,
    bounds: &Size,
    dark: bool,
    session: u64,
) -> Option<(String, String)> {
    let data = collect_tab_search_data(window)?;
    let view = tab_search_view(
        &data.query,
        data.selected,
        &data.rows,
        &data.text_matches,
        &data.put_away,
    );
    let theme = if dark { "dark" } else { "light" };
    let width = PALETTE_WIDTH.min((bounds.width - 24).max(280));
    let height = PALETTE_HEIGHT.min((bounds.height - 80).max(220));
    let left = ((bounds.width - width) / 2).max(12);
    let top = 56.min((bounds.height - height - 12).max(8));

    let mut rows = String::new();
    for (idx, item) in view.items.iter().enumerate() {
        if view.first_text_index == Some(idx) {
            rows.push_str(r#"<div class="ts-heading">In pages</div>"#);
        }
        if view.first_away_index == Some(idx) {
            rows.push_str(r#"<div class="ts-heading">Closed and put away</div>"#);
        }
        match item {
            TabSearchItem::Tab {
                row,
                selected,
                close_label,
                ..
            } => {
                let title = pages::escape(&row.title);
                let host = pages::escape(&host_label(&row.url));
                let pick_url = pages::make_url(
                    &format!("https://{ACTION_HOST}/tab-search/pick"),
                    &[("id", &row.id.to_string())],
                );
                let close_btn = if row.pinned {
                    String::new()
                } else {
                    let close_url = pages::make_url(
                        &format!("https://{ACTION_HOST}/tab-search/close-tab"),
                        &[("id", &row.id.to_string())],
                    );
                    let close_esc = pages::escape(close_label);
                    format!(
                        r#"<a class="ts-close" href="{}" aria-label="{close_esc}" title="{close_esc}">×</a>"#,
                        pages::escape(&close_url)
                    )
                };
                let pin = if row.pinned { "◆ " } else { "" };
                let _ = write!(
                    rows,
                    r#"<div class="ts-row" data-selected="{selected}"><a class="ts-main" role="option" aria-selected="{selected}" href="{}"><div class="ts-copy"><div class="ts-title-line"><span class="ts-title">{pin}{title}</span><span class="ts-host">{host}</span></div></div></a>{close_btn}</div>"#,
                    pages::escape(&pick_url),
                );
            }
            TabSearchItem::Text {
                row,
                matched,
                selected,
                matches_badge,
                ..
            } => {
                let title = pages::escape(&row.title);
                let count_label = pages::escape(matches_badge.as_deref().unwrap_or("1 match"));
                let pick_url = pages::make_url(
                    &format!("https://{ACTION_HOST}/tab-search/pick"),
                    &[("id", &row.id.to_string()), ("find", data.query.trim())],
                );
                let snippet = format!(
                    "{}<mark>{}</mark>{}",
                    pages::escape(&matched.before),
                    pages::escape(&matched.matched),
                    pages::escape(&matched.after),
                );
                let _ = write!(
                    rows,
                    r#"<a class="ts-row" role="option" aria-selected="{selected}" data-selected="{selected}" href="{}"><div class="ts-copy"><div class="ts-title-line"><span class="ts-title">{title}</span><span class="ts-meta">{count_label}</span></div><div class="ts-snippet">{snippet}</div></div></a>"#,
                    pages::escape(&pick_url),
                );
            }
            TabSearchItem::Away {
                away,
                selected,
                aria_label,
                status_label,
            } => {
                let title = pages::escape(&away.title);
                let host = pages::escape(&host_label(&away.url));
                let label = pages::escape(status_label);
                let aria = pages::escape(aria_label);
                let reopen_url = pages::make_url(
                    &format!("https://{ACTION_HOST}/tab-search/reopen"),
                    &[("key", &away.key)],
                );
                let _ = write!(
                    rows,
                    r#"<a class="ts-row" role="option" aria-label="{aria}" aria-selected="{selected}" data-selected="{selected}" href="{}"><div class="ts-copy"><div class="ts-title-line"><span class="ts-title">{title}</span><span class="ts-host">{host}</span><span class="ts-meta">{label}</span></div></div></a>"#,
                    pages::escape(&reopen_url),
                );
            }
        }
    }

    if let Some(empty) = view.empty_message {
        let _ = write!(
            rows,
            r#"<div class="ts-empty">{}</div>"#,
            pages::escape(empty)
        );
    }

    let query = pages::escape(&data.query);
    let full = format!(
        r#"<div class="popup-backdrop" data-theme="{theme}" data-session="{session}"><a class="popup-scrim" href="https://{ACTION_HOST}/close" aria-hidden="true" tabindex="-1"></a><div class="popup-card" role="dialog" aria-modal="true" aria-label="{}" style="left:{left}px;top:{top}px;width:{width}px;height:{height}px"><form class="tab-search-header" action="https://{ACTION_HOST}/tab-search/confirm" method="get"><svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg><input id="tab-search-input" name="q" role="combobox" aria-expanded="true" aria-controls="tab-search-list" aria-label="{}" placeholder="{}" value="{query}" autocomplete="off" spellcheck="false"></form><div id="tab-search-list" class="tab-search-list" role="listbox" aria-label="{}">{rows}</div></div></div>"#,
        pages::escape(view.dialog_label),
        pages::escape(view.dialog_label),
        pages::escape(view.input_placeholder),
        pages::escape(view.listbox_label),
    );
    Some((full, rows))
}

fn render_site_controls_html(window: &BrowserWindow, bounds: &Size, dark: bool) -> Option<String> {
    let (saved, qr_open, qr_copied, content_open, blocked_open, anchor_x, anchor_y, profile) = {
        let state = window.borrow();
        let popup = state.popup.as_ref()?;
        let ActiveKind::SiteControls {
            qr_open,
            qr_copied,
            content_open,
            blocked_open,
            ..
        } = popup.kind
        else {
            return None;
        };
        let saved = state
            .tabs
            .iter()
            .find(|t| t.id == state.active)?
            .saved
            .clone();
        let (ax, ay) = state
            .chrome
            .as_ref()
            .map_or((56, 44), |chrome| chrome.site_controls_anchor());
        (
            saved,
            qr_open,
            qr_copied,
            content_open,
            blocked_open,
            ax,
            ay,
            state.profile.clone(),
        )
    };
    let zoom_percent = (1.2_f64.powf(saved.zoom) * 100.0)
        .round()
        .clamp(25.0, 500.0) as u16;
    let site = site_of(&saved.url).unwrap_or_default();
    let authority = site_authority(&saved.url).unwrap_or_default();
    let origin = Url::parse(&saved.url)
        .ok()
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default();
    let secure = saved.url.starts_with("https://");

    let model = {
        let Ok(profile) = profile.lock() else {
            return None;
        };
        let privacy = &profile.data.settings.privacy;
        let tracking = (privacy.tracking_protection != Protection::Off)
            .then(|| !privacy.off_hosts.contains(&authority));
        let ai_enabled =
            !read_string_set(&profile.data.library.values, AI_BLOCKED_KEY).contains(&site);
        let forget_mode = forget_rule_for_site(&profile.data.library.values, &saved.url);
        let site_workspace = read_string_map(&profile.data.library.values, SITE_WORKSPACES_KEY)
            .get(&site)
            .cloned();
        let workspaces = profile
            .data
            .workspaces
            .iter()
            .map(|ws| SiteWorkspaceOption {
                id: ws.id.to_string(),
                name: ws.name.clone(),
            })
            .collect::<Vec<_>>();
        let font = site_font_of(profile.data.settings.site_appearance.css(&site));
        let content = SITE_CONTENT_BLOCKS
            .iter()
            .map(|(kind, label, blocked_hint, allowed_hint)| {
                let blocked = site_blocks(&privacy.site_content, &saved.url, *kind);
                SiteContentRowInput {
                    id: content_block_id(*kind).into(),
                    label: (*label).into(),
                    hint: if blocked {
                        *blocked_hint
                    } else {
                        *allowed_hint
                    }
                    .into(),
                    blocked,
                    locked: false,
                }
            })
            .collect::<Vec<_>>();
        let permissions = profile
            .data
            .library
            .permissions
            .list()
            .into_iter()
            .filter(|entry| entry.origin == origin)
            .map(|entry| {
                let label = PERMISSION_LABELS
                    .iter()
                    .find(|(p, _)| p.as_str() == entry.permission)
                    .map_or_else(|| entry.permission.clone(), |(_, label)| (*label).into());
                SitePermissionRowInput {
                    permission: entry.permission,
                    label,
                    allowed: entry.allowed,
                }
            })
            .collect::<Vec<_>>();

        site_controls_view(
            &SiteControlsInput {
                site: site.clone(),
                url: saved.url.clone(),
                secure,
                certificate: None,
                qr_open,
                tracking,
                blocked: 0,
                blocked_open,
                blocked_hosts: Vec::new(),
                ai: ai_enabled,
                forget_on_close: forget_mode == ForgetRule::Quit,
                forget_on_tabs_close: forget_mode == ForgetRule::Tabs,
                zoom_percent,
                font,
                workspace: site_workspace,
                workspaces,
                content_open,
                content,
                permissions,
                cookies: None,
            },
            qr_copied,
        )
    };

    let theme = if dark { "dark" } else { "light" };
    let width = SITE_POPUP_WIDTH.min((bounds.width - 16).max(260));
    let max_height = model.height.min((bounds.height - anchor_y - 12).max(240));
    let left = anchor_x.clamp(8, (bounds.width - width - 8).max(8));
    let top = anchor_y.clamp(8, (bounds.height - 200).max(8));

    let lock_svg = if model.secure {
        r#"<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>"#
    } else {
        r#"<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>"#
    };

    let mut body = String::new();
    if let Some(qr) = &model.qr {
        let graphic_html = match &qr.graphic {
            QrGraphic::Svg {
                aria_label,
                view_box_size,
                path,
            } => format!(
                r##"<svg role="img" aria-label="{}" viewBox="0 0 {view_box_size} {view_box_size}"><path d="{path}" fill="#111"/></svg>"##,
                pages::escape(aria_label),
            ),
            QrGraphic::TooLong(msg) => format!(r#"<p>{}</p>"#, pages::escape(msg)),
        };
        let _ = write!(
            body,
            r#"<div class="sc-qr">{graphic_html}<div class="sc-qr-url">{}</div><a class="sc-qr-copy" href="https://{ACTION_HOST}/site/copy-link">{}</a></div>"#,
            pages::escape(&qr.shown_url),
            pages::escape(qr.copy_label),
        );
    } else {
        if let Some(checked) = model.tracking_switch_checked {
            let _ = write!(
                body,
                r#"<div class="sc-row"><div class="sc-row-copy"><span>Tracking protection</span><small>{}</small></div><a class="sc-switch" role="switch" tabindex="0" aria-checked="{checked}" aria-label="Tracking protection on this site" href="https://{ACTION_HOST}/site/tracking"><span class="sc-sr">Tracking protection</span></a></div>"#,
                pages::escape(&model.tracking_caption),
            );
        }
        let _ = write!(
            body,
            r#"<div class="sc-row"><div class="sc-row-copy"><span>AI on this site</span><small>{}</small></div><a class="sc-switch" role="switch" tabindex="0" aria-checked="{}" aria-label="AI on this site" href="https://{ACTION_HOST}/site/ai"><span class="sc-sr">AI on this site</span></a></div>"#,
            pages::escape(model.ai_hint),
            model.ai_checked,
        );

        let mut forget_opts = String::new();
        for (mode, label) in [
            (ForgetRule::Keep, "Never"),
            (ForgetRule::Quit, "When scTerra closes"),
            (ForgetRule::Tabs, "When its tabs close"),
        ] {
            let sel = if mode == model.forget_rule {
                " selected"
            } else {
                ""
            };
            let _ = write!(
                forget_opts,
                r#"<option value="{}"{sel}>{label}</option>"#,
                mode.as_str(),
            );
        }
        let _ = write!(
            body,
            r#"<div class="sc-row"><div class="sc-row-copy"><label for="sc-forget-select">Forget this site</label><small>{}</small></div><select id="sc-forget-select" class="sc-select" aria-label="Forget this site">{forget_opts}</select></div>"#,
            pages::escape(model.forget_hint),
        );

        let _ = write!(
            body,
            r#"<div class="sc-row"><span>Zoom</span><div class="sc-zoom"><a href="https://{ACTION_HOST}/site/zoom-out" aria-label="Zoom out">−</a><a href="https://{ACTION_HOST}/site/zoom-reset" aria-label="Reset zoom">{}</a><a href="https://{ACTION_HOST}/site/zoom-in" aria-label="Zoom in">+</a></div></div>"#,
            pages::escape(&model.zoom_label),
        );

        let mut fonts = String::new();
        for (id, label) in model.font_options {
            let selected = model.font.as_str() == id;
            let _ = write!(
                fonts,
                r#"<a href="https://{ACTION_HOST}/site/font?value={id}" aria-pressed="{selected}">{}</a>"#,
                pages::escape(label),
            );
        }
        let _ = write!(
            body,
            r#"<div class="sc-segmented" role="group" aria-label="Font">{fonts}</div>"#
        );

        if let Some((selected_ws, hint, choices)) = &model.workspace_select {
            let mut ws_opts = format!(
                r#"<option value=""{}>Any workspace</option>"#,
                if selected_ws.is_none() {
                    " selected"
                } else {
                    ""
                }
            );
            for ws in choices {
                let sel = if selected_ws.as_deref() == Some(ws.id.as_str()) {
                    " selected"
                } else {
                    ""
                };
                let _ = write!(
                    ws_opts,
                    r#"<option value="{}"{sel}>{}</option>"#,
                    pages::escape(&ws.id),
                    pages::escape(&ws.name),
                );
            }
            let _ = write!(
                body,
                r#"<div class="sc-row"><div class="sc-row-copy"><label for="sc-workspace-select">Opens in</label><small>{}</small></div><select id="sc-workspace-select" class="sc-select" aria-label="Opens in workspace">{ws_opts}</select></div>"#,
                pages::escape(hint),
            );
        }

        let summary = model
            .content_summary
            .as_deref()
            .map(|s| format!(" · {}", pages::escape(s)))
            .unwrap_or_default();
        let _ = write!(
            body,
            r#"<a class="sc-expand" href="https://{ACTION_HOST}/site/content-toggle" aria-expanded="{}"><span>Site settings{summary}</span><span>{}</span></a>"#,
            model.content_open,
            if model.content_open { "▴" } else { "▾" },
        );
        if model.content_open {
            body.push_str(r#"<div class="sc-sublist">"#);
            for item in &model.content_rows {
                let switch_label = item.switch_label.as_deref().unwrap_or(&item.label);
                let _ = write!(
                    body,
                    r#"<div class="sc-row"><div class="sc-row-copy"><span>{}</span><small>{}</small></div><a class="sc-switch" role="switch" tabindex="0" aria-checked="{}" aria-label="{}" href="https://{ACTION_HOST}/site/content?kind={}"><span class="sc-sr">{}</span></a></div>"#,
                    pages::escape(&item.label),
                    pages::escape(&item.hint),
                    item.checked,
                    pages::escape(switch_label),
                    pages::escape(&item.id),
                    pages::escape(switch_label),
                );
            }
            body.push_str("</div>");
        }

        if !model.permissions.is_empty() {
            body.push_str(r#"<div class="sc-sublist">"#);
            for perm in &model.permissions {
                let reset_url = pages::make_url(
                    &format!("https://{ACTION_HOST}/site/permission"),
                    &[("name", &perm.permission)],
                );
                let _ = write!(
                    body,
                    r#"<div class="sc-row"><div class="sc-row-copy"><span>{}{}</span></div><a class="sc-perm-reset" href="{}">Reset</a></div>"#,
                    pages::escape(&perm.label),
                    pages::escape(perm.status_suffix),
                    pages::escape(&reset_url),
                );
            }
            body.push_str("</div>");
        }
    }

    let qr_btn = format!(
        r#"<a class="sc-icon-btn" href="https://{ACTION_HOST}/site/qr-toggle" aria-label="{}" title="{}" aria-pressed="{}">⊞</a>"#,
        pages::escape(model.qr_button_label),
        pages::escape(model.qr_button_title.unwrap_or(model.qr_button_label)),
        model.qr.is_some(),
    );

    Some(format!(
        r#"<div class="popup-backdrop" data-theme="{theme}"><a class="popup-scrim" href="https://{ACTION_HOST}/close" aria-hidden="true" tabindex="-1"></a><div class="popup-card" role="dialog" aria-modal="true" aria-label="{}" style="left:{left}px;top:{top}px;width:{width}px;max-height:{max_height}px"><div class="sc-header">{lock_svg}<div class="sc-header-copy"><div class="sc-site">{}</div><div class="sc-conn" data-secure="{}">{}</div></div>{qr_btn}<a class="sc-icon-btn" href="https://{ACTION_HOST}/close" aria-label="Close">×</a></div><div class="sc-body">{body}</div><div class="sc-footer"><a class="sc-danger" href="https://{ACTION_HOST}/site/forget-now">Forget this site…</a><a href="https://{ACTION_HOST}/site/settings">Privacy settings</a></div></div></div>"#,
        pages::escape(&model.dialog_label),
        pages::escape(&model.site),
        model.secure,
        pages::escape(&model.connection_text),
    ))
}

fn read_string_set(values: &KeyValue, key: &str) -> BTreeSet<String> {
    values
        .get(key)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn write_string_set(values: &mut KeyValue, key: &str, set: &BTreeSet<String>) {
    if set.is_empty() {
        values.delete(key);
    } else {
        values.set(
            key,
            serde_json::Value::Array(set.iter().cloned().map(serde_json::Value::String).collect()),
        );
    }
}

fn read_string_map(values: &KeyValue, key: &str) -> BTreeMap<String, String> {
    values
        .get(key)
        .and_then(|v| v.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(k, val)| Some((k.clone(), val.as_str()?.to_owned())))
        .collect()
}

fn write_string_map(values: &mut KeyValue, key: &str, map: &BTreeMap<String, String>) {
    if map.is_empty() {
        values.delete(key);
    } else {
        let mut obj = serde_json::Map::new();
        for (k, val) in map {
            obj.insert(k.clone(), serde_json::Value::String(val.clone()));
        }
        values.set(key, serde_json::Value::Object(obj));
    }
}

pub(super) fn visible_text_from_html(html: &str) -> String {
    let bytes = html.as_bytes();
    let mut out = String::with_capacity(html.len().min(32_768));
    let mut i = 0;
    let mut prev_space = true;
    while i < bytes.len() && out.len() < 120_000 {
        if bytes[i] == b'<' {
            let rest = &html[i..];
            let lower_prefix: String = rest
                .chars()
                .take(12)
                .map(|c| c.to_ascii_lowercase())
                .collect();
            let skip_until = if lower_prefix.starts_with("<script") {
                Some("</script")
            } else if lower_prefix.starts_with("<style") {
                Some("</style")
            } else if lower_prefix.starts_with("<noscript") {
                Some("</noscript")
            } else if lower_prefix.starts_with("<template") {
                Some("</template")
            } else {
                None
            };
            if let Some(closing) = skip_until {
                if let Some(end_rel) = rest
                    .to_ascii_lowercase()
                    .find(closing)
                    .and_then(|pos| rest[pos..].find('>').map(|gt| pos + gt + 1))
                {
                    i += end_rel;
                } else {
                    break;
                }
            } else if let Some(gt) = rest.find('>') {
                i += gt + 1;
            } else {
                break;
            }
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        if bytes[i] == b'&' {
            let rest = &html[i..];
            if let Some(semi) = rest.as_bytes().iter().take(10).position(|&b| b == b';') {
                let entity = &rest[1..semi];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" | "#39" => Some('\''),
                    "nbsp" => Some(' '),
                    _ => None,
                };
                if let Some(ch) = decoded {
                    if ch.is_whitespace() {
                        if !prev_space {
                            out.push(' ');
                            prev_space = true;
                        }
                    } else {
                        out.push(ch);
                        prev_space = false;
                    }
                    i += semi + 1;
                    continue;
                }
            }
        }
        let Some(ch) = html[i..].chars().next() else {
            break;
        };
        i += ch.len_utf8();
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_owned()
}

wrap_string_visitor! {
    struct PageTextVisitor { window: WindowId, session: u64, tab: TabId }

    impl CefStringVisitor {
        fn visit(&self, source: Option<&CefString>) {
            let Some(source) = source.map(CefString::to_string) else { return };
            if source.len() > 2 * 1024 * 1024 {
                return;
            }
            let text = visible_text_from_html(&source);
            if !text.is_empty() {
                enqueue(self.window, Command::Popup(Action::TabText(self.session, self.tab, text)));
            }
        }
    }
}

wrap_browser_view_delegate! {
    struct PopupDelegate {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

wrap_client! {
    struct PopupClient { window: WindowId, address: String }

    impl Client {
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(PopupKeys::new(self.window))
        }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(super::client::LifespanEvents::new(0, 0))
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(PopupLoad::new(self.window))
        }
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(PopupNav::new(self.window, self.address.clone()))
        }
    }
}

wrap_keyboard_handler! {
    struct PopupKeys { window: WindowId }

    impl KeyboardHandler {
        fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut sys::XEvent>, _shortcut: Option<&mut i32>) -> i32 {
            if let Some(event) = event.filter(|e| e.type_ == KeyEventType::RAWKEYDOWN)
                && handle_key_code(self.window, event.windows_key_code)
            {
                return 1;
            }
            0
        }
    }
}

wrap_load_handler! {
    struct PopupLoad { window: WindowId }

    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            if frame.is_some_and(|frame| frame.is_main() != 0)
                && let Some(window) = state(self.window)
            {
                let active_view = {
                    let state = window.borrow();
                    state
                        .popup
                        .as_ref()
                        .and(state.popup_host.as_ref())
                        .map(|host| host.view.clone())
                };
                if let Some(view) = active_view {
                    paint_current(&window);
                    view.request_focus();
                    if let Some(host) = view.browser().and_then(|browser| browser.host()) {
                        host.set_focus(1);
                    }
                }
            }
        }
    }
}

wrap_request_handler! {
    struct PopupNav { window: WindowId, address: String }

    impl RequestHandler {
        fn on_before_browse(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, _gesture: i32, redirected: i32) -> i32 {
            let (Some(frame), Some(request)) = (frame, request) else { return 1 };
            if frame.is_main() == 0 || redirected != 0 {
                return 1;
            }
            let target = CefString::from(&request.url()).to_string();
            let current = CefString::from(&frame.url()).to_string();
            if matches!(current.as_str(), "" | "about:blank") && target == self.address {
                return 0;
            }
            if current.starts_with("data:text/html;base64,")
                && let Ok(route) = Url::parse(&target)
                && route.scheme() == "https"
                && route.host_str() == Some(ACTION_HOST)
            {
                enqueue(self.window, Command::Popup(Action::RouteCurrent(route)));
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_text_from_html_strips_scripts_styles_and_decodes_entities() {
        let html = "<!doctype html><html><head><title>Doc</title><style>.a{color:red}</style><script>const secret = 'hidden';</script></head><body><h1>Hello &amp; welcome</h1><p>Unique needle phrase here.</p></body></html>";
        let text = visible_text_from_html(html);
        assert!(text.contains("Hello & welcome"));
        assert!(text.contains("Unique needle phrase here."));
        assert!(!text.contains("hidden"));
        assert!(!text.contains("color:red"));
    }
}
