use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    fmt::Write,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
};

use cef::*;
use scterra::{
    navigation::{clean_address, is_internal, is_web},
    profile::{Data, now_ms},
    sidebar_sites::{MAX_SIDEBAR_SITES, MAX_SIDEBAR_TITLE_LENGTH, SidebarSite, SidebarSiteState},
};
use url::{Position, Url};

use super::{
    BrowserWindow, Command, SharedProfile, WindowId, active_chrome, active_saved, chrome, client,
    enqueue, flush, focus_page, pages, profile_windows, state,
    vertical_tabs::{
        ACTION_HOST, ARROW_LEFT, CLOSE, EXTERNAL_LINK, PLUS, ROTATE_CW, SidebarView, ViewKind, icon,
    },
};

const KEEP_LOADED: usize = 4;
/// The original's `sidebarSiteWidth` default, `MIN_WIDTH` and `MAX_WIDTH`.
const PANEL_WIDTH: i32 = 400;
const MIN_WIDTH: i32 = 300;
const MAX_WIDTH: i32 = 720;
const RAIL_WIDTH: i32 = 44;
const HANDLE_WIDTH: i32 = 6;
/// The original header's `h-9`.
const HEADER_HEIGHT: i32 = 36;
const MENU_OPEN: i32 = 26_100;
const MENU_RELOAD: i32 = 26_101;
const MENU_UP: i32 = 26_102;
const MENU_DOWN: i32 = 26_103;
const MENU_REMOVE: i32 = 26_104;

#[derive(Clone)]
pub(super) enum Action {
    AddCurrent,
    Toggle(String),
    Refresh,
    Back,
    Reload,
    OpenTab,
    Close,
    /// The rail menu's Open as tab, for any of its sites.
    OpenSite(String),
    /// The rail menu's Reload: the open site reloads, another one opens.
    ReloadSite(String),
    /// The panel's edge dragged to a width, and whether it was let go.
    Width(i32, bool),
    Move(String, isize),
    Remove(String),
    Redirect(i32, String),
    Title(i32, String),
    Crashed(i32),
    Blocked(i32, String),
}

struct Loaded {
    home: String,
    title: String,
    view: BrowserView,
}

impl Loaded {
    fn browser_id(&self) -> Option<i32> {
        self.view.browser().map(|browser| browser.identifier())
    }

    fn state(&self) -> Option<SidebarSiteState> {
        let browser = self.view.browser()?;
        let address = browser
            .main_frame()
            .map(|frame| CefString::from(&frame.url()).to_string())
            .filter(|address| is_web(address))
            .unwrap_or_else(|| self.home.clone());
        Some(SidebarSiteState {
            url: address,
            home: self.home.clone(),
            title: self.title.clone(),
            can_go_back: browser.can_go_back() != 0,
            loading: browser.is_loading() != 0,
        })
    }
}

pub(super) struct SidebarSites {
    pub(super) rail: Panel,
    pub(super) panel: Panel,
    content: Panel,
    handle_slot: Panel,
    header_slot: Panel,
    rail_view: RefCell<Option<SidebarView>>,
    header_view: RefCell<Option<SidebarView>>,
    handle_view: RefCell<Option<SidebarView>>,
    width: Arc<AtomicI32>,
    /// The width kept in the settings, or the one being dragged to.
    preferred: Cell<i32>,
    /// The room there was at the last fit: the window's width and the tab sidebar's.
    room: Cell<(i32, i32)>,
    loaded: RefCell<VecDeque<Loaded>>,
    open: Cell<bool>,
    hidden: Cell<scterra::sidebar_sites::HiddenReasons>,
    resize_revision: Cell<u64>,
    dark: Cell<bool>,
    has_sites: Cell<bool>,
    /// The window and its profile's context, for the rail's document, which is made with its first
    /// markup in it.
    window: Cell<Option<WindowId>>,
    context: RefCell<Option<RequestContext>>,
}

impl SidebarSites {
    pub(super) fn new() -> Self {
        let rail = panel_create(Some(&mut Width::new(Arc::new(AtomicI32::new(RAIL_WIDTH)))))
            .expect("CEF sites rail");
        rail.set_to_fill_layout();
        rail.set_visible(0);
        let width = Arc::new(AtomicI32::new(PANEL_WIDTH));
        let panel = panel_create(Some(&mut Width::new(width.clone()))).expect("CEF site panel");
        let layout = panel
            .set_to_box_layout(Some(&BoxLayoutSettings {
                horizontal: 1,
                cross_axis_alignment: AxisAlignment::STRETCH,
                ..Default::default()
            }))
            .expect("CEF site panel layout");
        panel.set_visible(0);
        let handle_slot = panel_create(Some(&mut Width::new(Arc::new(AtomicI32::new(
            HANDLE_WIDTH,
        )))))
        .expect("CEF site panel edge");
        handle_slot.set_to_fill_layout();
        let (column, column_layout) = chrome::panel(false, 0, 0);
        let header_slot =
            panel_create(Some(&mut Height::new(HEADER_HEIGHT))).expect("CEF site panel header");
        header_slot.set_to_fill_layout();
        let (content, _) = chrome::panel(false, 0, 0);
        content.set_to_fill_layout();
        chrome::add(&column, View::from(&header_slot));
        chrome::add(&column, View::from(&content));
        chrome::flex(&column_layout, View::from(&content), 1);
        chrome::add(&panel, View::from(&handle_slot));
        chrome::add(&panel, View::from(&column));
        chrome::flex(&layout, View::from(&column), 1);
        Self {
            rail,
            panel,
            content,
            handle_slot,
            header_slot,
            rail_view: RefCell::new(None),
            header_view: RefCell::new(None),
            handle_view: RefCell::new(None),
            width,
            preferred: Cell::new(PANEL_WIDTH),
            room: Cell::new((0, 0)),
            loaded: RefCell::new(VecDeque::new()),
            open: Cell::new(false),
            hidden: Cell::new(Default::default()),
            resize_revision: Cell::new(0),
            dark: Cell::new(false),
            has_sites: Cell::new(false),
            window: Cell::new(None),
            context: RefCell::new(None),
        }
    }

    /// The rail, the panel's header and its edge are drawn by the browser's own documents.
    pub(super) fn attach(&self, window: WindowId, context: &mut RequestContext) {
        self.window.set(Some(window));
        self.context.replace(Some(context.clone()));
        for (slot, cell) in [
            (&self.header_slot, &self.header_view),
            (&self.handle_slot, &self.handle_view),
        ] {
            if let Some(view) = SidebarView::create(window, context, ViewKind::Document) {
                chrome::add(slot, View::from(&view.view));
                cell.replace(Some(view));
            }
        }
    }

    /// Whether the window has a sites rail: any sidebar sites.
    pub(super) fn has_rail(&self) -> bool {
        self.has_sites.get() && self.rail_view.borrow().is_some()
    }

    /// Whether `browser` is the rail's document.
    pub(super) fn is_rail(&self, browser: &Browser) -> bool {
        self.rail_view
            .borrow()
            .as_ref()
            .and_then(|view| view.view.browser())
            .is_some_and(|rail| rail.identifier() == browser.identifier())
    }

    pub(super) fn paint(&self) {
        for cell in [&self.rail_view, &self.header_view, &self.handle_view] {
            if let Some(view) = cell.borrow().as_ref() {
                view.paint();
            }
        }
    }

    pub(super) fn theme(&self, dark: bool) {
        self.dark.set(dark);
        let color = if dark { 0xff171717 } else { 0xfff9f9f9 };
        self.rail.set_background_color(color);
        self.panel.set_background_color(color);
    }

    pub(super) fn saved_width(&self, width: i32) {
        self.preferred.set(width.clamp(MIN_WIDTH, MAX_WIDTH));
    }

    pub(super) fn fit(&self, window_width: i32, tab_width: i32) {
        self.room.set((window_width, tab_width));
        let preferred = self.preferred.get();
        let width = (window_width - tab_width - RAIL_WIDTH - 160).clamp(120, preferred);
        if self.width.swap(width, Ordering::Relaxed) != width {
            self.set_hidden_for(scterra::sidebar_sites::HiddenFor::Resizing, true);
            let revision = self.resize_revision.get().saturating_add(1);
            self.resize_revision.set(revision);
            post_delayed_task(
                ThreadId::UI,
                Some(&mut ResizeSettled::new(
                    self.window.get().unwrap_or_default(),
                    revision,
                )),
                150,
            );
            self.panel.invalidate_layout();
        }
        if let Some(view) = self.handle_view.borrow().as_ref() {
            view.set_markup(handle_markup(preferred, self.dark.get()));
        }
    }

    /// Draws the panel at the width its edge is dragged to.
    fn resize(&self, width: i32) {
        self.preferred.set(width.clamp(MIN_WIDTH, MAX_WIDTH));
        let (window_width, tab_width) = self.room.get();
        self.fit(window_width, tab_width);
    }

    pub(super) fn set_hidden(&self, hidden: bool) {
        self.set_hidden_for(scterra::sidebar_sites::HiddenFor::Fullscreen, hidden);
    }

    fn set_hidden_for(&self, reason: scterra::sidebar_sites::HiddenFor, hidden: bool) {
        let mut reasons = self.hidden.get();
        reasons.set(reason, hidden);
        self.hidden.set(reasons);
        self.apply_visibility();
        if std::env::var_os("SCB_E2E_FIND").is_some() {
            let reason = match reason {
                scterra::sidebar_sites::HiddenFor::Resizing => "resize",
                scterra::sidebar_sites::HiddenFor::Fullscreen => "fullscreen",
            };
            eprintln!(
                "SCB_SIDEBAR visibility reason={reason} hidden={hidden} open={} visible={}",
                self.open.get(),
                self.panel.is_visible() != 0
            );
        }
    }

    fn apply_visibility(&self) {
        let open = self.open.get() && !self.hidden.get().is_hidden();
        self.rail.set_visible(i32::from(
            self.has_sites.get() && !self.hidden.get().is_hidden(),
        ));
        self.panel.set_visible(i32::from(open));
        for (index, entry) in self.loaded.borrow().iter().enumerate() {
            entry.view.set_visible(i32::from(open && index == 0));
        }
    }

    fn state(&self) -> Option<SidebarSiteState> {
        if !self.open.get() {
            return None;
        }
        self.loaded.borrow().front()?.state()
    }

    fn browser(&self) -> Option<Browser> {
        if !self.open.get() {
            return None;
        }
        self.loaded.borrow().front()?.view.browser()
    }

    fn close(&self) {
        self.open.set(false);
    }

    fn remove(&self, index: usize) {
        let entry = self.loaded.borrow_mut().remove(index);
        let Some(entry) = entry else { return };
        if index == 0 {
            self.close();
        }
        self.content
            .remove_child_view(Some(&mut View::from(&entry.view)));
    }

    fn prune(&self, sites: &[SidebarSite]) {
        let retired: Vec<_> = self
            .loaded
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, entry)| !sites.iter().any(|site| site.url == entry.home))
            .map(|(index, _)| index)
            .collect();
        for index in retired.into_iter().rev() {
            self.remove(index);
        }
    }

    fn open(
        &self,
        id: WindowId,
        context: &mut RequestContext,
        profile: SharedProfile,
        site: &SidebarSite,
    ) {
        let index = self
            .loaded
            .borrow()
            .iter()
            .position(|entry| entry.home == site.url);
        if let Some(index) = index {
            let mut loaded = self.loaded.borrow_mut();
            if let Some(entry) = loaded.remove(index) {
                loaded.push_front(entry);
            }
        } else {
            let Some(view) = browser_view_create(
                Some(&mut SiteClient::new(id, profile)),
                Some(&CefString::from(site.url.as_str())),
                Some(&BrowserSettings::default()),
                None,
                Some(context),
                Some(&mut SiteViewDelegate::new()),
            ) else {
                return;
            };
            view.set_prefer_accelerators(1);
            view.set_visible(0);
            chrome::add(&self.content, View::from(&view));
            self.loaded.borrow_mut().push_front(Loaded {
                home: site.url.clone(),
                title: site.title.clone(),
                view,
            });
            let count = self.loaded.borrow().len();
            if count > KEEP_LOADED {
                self.remove(count - 1);
            }
        }
        self.open.set(true);
    }

    fn refresh(&self, sites: &[SidebarSite], icons: &BTreeMap<String, String>) {
        self.prune(sites);
        let state = self.state();
        let dark = self.dark.get();
        if let (Some(state), Some(view)) = (&state, self.header_view.borrow().as_ref()) {
            view.set_markup(header_markup(state, dark));
        }
        let open = state.as_ref().map(|state| state.home.as_str());
        let markup = rail_markup(sites, open, icons, dark);
        let made = self.rail_view.borrow().is_some();
        if made {
            if let Some(view) = self.rail_view.borrow().as_ref() {
                view.set_markup(markup);
            }
        } else if let (Some(window), Some(mut context)) =
            (self.window.get(), self.context.borrow().clone())
            && let Some(view) =
                SidebarView::create_with(window, &mut context, ViewKind::Document, markup)
        {
            chrome::add(&self.rail, View::from(&view.view));
            self.rail_view.replace(Some(view));
        }
        self.has_sites.set(!sites.is_empty());
        self.apply_visibility();
    }
}

/// The original's `hostOf`: a site's host without `www.`.
fn host_of(address: &str) -> String {
    Url::parse(address).map_or_else(
        |_| address.to_owned(),
        |url| {
            url[Position::BeforeHost..Position::AfterPort]
                .trim_start_matches("www.")
                .to_owned()
        },
    )
}

/// Bookmark icons by site. They are saved on this computer, so drawing the rail contacts nobody.
fn bookmark_icons(data: &Data) -> BTreeMap<String, String> {
    let mut icons = BTreeMap::new();
    for bookmark in super::bookmark_actions::library_bookmarks(data).list() {
        if let Some(icon) = bookmark.icon.filter(|icon| icon.starts_with("data:image/")) {
            icons.entry(host_of(&bookmark.url)).or_insert(icon);
        }
    }
    icons
}

fn route(path: &str) -> String {
    format!("https://{ACTION_HOST}/site/{path}")
}

/// The original's `SidebarRail`: a button for each site, with an accent bar by the open one.
fn rail_markup(
    sites: &[SidebarSite],
    open: Option<&str>,
    icons: &BTreeMap<String, String>,
    dark: bool,
) -> String {
    let theme = if dark { "dark" } else { "light" };
    let mut result =
        format!(r#"<nav class="site-rail" data-theme="{theme}" aria-label="Sidebar sites">"#);
    for site in sites {
        let host = host_of(&site.url);
        let label = pages::escape(if site.title.is_empty() {
            &host
        } else {
            &site.title
        });
        let pressed = open == Some(site.url.as_str());
        let mark = if pressed {
            r#"<span aria-hidden="true" class="site-mark"></span>"#
        } else {
            ""
        };
        // A site's icon from its bookmark, or its first letter.
        let icon = icons.get(&host).map_or_else(
            || {
                let letter = host.chars().next().map(String::from).unwrap_or_default();
                format!(
                    r#"<span class="site-letter">{}</span>"#,
                    pages::escape(&letter)
                )
            },
            |icon| {
                format!(
                    r#"<img src="{}" alt="" class="site-icon">"#,
                    pages::escape(icon)
                )
            },
        );
        let address = pages::escape(
            &url::form_urlencoded::Serializer::new(String::new())
                .append_pair("url", &site.url)
                .finish(),
        );
        let _ = write!(
            result,
            r#"<a class="rail-site" href="{}?{address}" aria-label="{label}" title="{label}" aria-pressed="{pressed}">{mark}{icon}</a>"#,
            route("toggle")
        );
    }
    if sites.len() < MAX_SIDEBAR_SITES {
        let _ = write!(
            result,
            r#"<a class="rail-site" href="{}" aria-label="Add this page to the sidebar" title="Add this page to the sidebar">{}</a>"#,
            route("add"),
            icon(PLUS)
        );
    }
    result.push_str("</nav>");
    result
}

/// The original `SidebarSitePanel`'s header: Back, the site's name, Reload, Open as tab and Close.
fn header_markup(state: &SidebarSiteState, dark: bool) -> String {
    let theme = if dark { "dark" } else { "light" };
    let name = pages::escape(&if state.title.trim().is_empty() {
        host_of(&state.url)
    } else {
        state.title.clone()
    });
    let back = if state.can_go_back {
        format!(
            r#"<a class="icon-button" href="{}" aria-label="Back" title="Back">{}</a>"#,
            route("back"),
            icon(ARROW_LEFT)
        )
    } else {
        format!(
            r#"<span class="icon-button" role="button" aria-disabled="true" aria-label="Back">{}</span>"#,
            icon(ARROW_LEFT)
        )
    };
    let spinning = if state.loading { " spinning" } else { "" };
    format!(
        r#"<header class="site-header" data-theme="{theme}" aria-label="{name} in the sidebar">{back}<span class="site-name" title="{name}">{name}</span><a class="icon-button{spinning}" href="{}" aria-label="Reload" title="Reload">{}</a><a class="icon-button" href="{}" aria-label="Open as tab" title="Open as tab">{}</a><a class="icon-button" href="{}" aria-label="Close" title="Close">{}</a></header>"#,
        route("reload"),
        icon(ROTATE_CW),
        route("open-tab"),
        icon(EXTERNAL_LINK),
        route("close"),
        icon(CLOSE)
    )
}

/// The panel's edge, as the original's `ResizeHandle` on its left.
fn handle_markup(width: i32, dark: bool) -> String {
    let theme = if dark { "dark" } else { "light" };
    format!(
        r#"<div class="site-edge" data-theme="{theme}"><div class="resize-handle" data-edge="left" data-route="site-width" role="separator" aria-orientation="vertical" aria-label="Sidebar site width" aria-valuenow="{width}" aria-valuemin="{MIN_WIDTH}" aria-valuemax="{MAX_WIDTH}" tabindex="0"></div></div>"#
    )
}

/// The rail's right-click menu for one site, as the original's `sidebarSiteMenu`.
pub(super) fn rail_menu(window: WindowId, address: &str, model: &mut MenuModel) {
    let Some(window) = state(window) else { return };
    let profile = window.borrow().profile.clone();
    let Some((index, count)) = profile.lock().ok().and_then(|profile| {
        let sites = &profile.data.settings.sidebar_sites;
        Some((
            sites.iter().position(|site| site.url == address)?,
            sites.len(),
        ))
    }) else {
        return;
    };
    model.add_item(MENU_OPEN, Some(&CefString::from("Open as tab")));
    model.add_item(MENU_RELOAD, Some(&CefString::from("Reload")));
    model.add_separator();
    model.add_item(MENU_UP, Some(&CefString::from("Move up")));
    model.set_enabled(MENU_UP, i32::from(index > 0));
    model.add_item(MENU_DOWN, Some(&CefString::from("Move down")));
    model.set_enabled(MENU_DOWN, i32::from(index + 1 < count));
    model.add_separator();
    model.add_item(MENU_REMOVE, Some(&CefString::from("Remove from sidebar")));
}

/// What a rail menu choice does, or `None` for other menus' commands.
pub(super) fn rail_command(address: String, command: i32) -> Option<Command> {
    let action = match command {
        MENU_OPEN => Action::OpenSite(address),
        MENU_RELOAD => Action::ReloadSite(address),
        MENU_UP => Action::Move(address, -1),
        MENU_DOWN => Action::Move(address, 1),
        MENU_REMOVE => Action::Remove(address),
        _ => return None,
    };
    Some(Command::SidebarSites(action))
}

/// The site a right-clicked rail button stands for.
pub(super) fn rail_target(link: &Url) -> Option<String> {
    (link.scheme() == "https"
        && link.host_str() == Some(ACTION_HOST)
        && link.path() == "/site/toggle")
        .then(|| pages::parameter(link, "url"))
        .filter(|address| !address.is_empty())
}

fn host_label(address: &str) -> String {
    Url::parse(address)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| address.to_owned())
}

pub(super) fn refresh(window: &BrowserWindow) {
    let Some(chrome) = active_chrome(window) else {
        return;
    };
    let profile = window.borrow().profile.clone();
    let (sites, icons) = profile.lock().map_or_else(
        |_| (Vec::new(), BTreeMap::new()),
        |profile| {
            (
                profile.data.settings.sidebar_sites.clone(),
                bookmark_icons(&profile.data),
            )
        },
    );
    chrome.sidebar_sites.refresh(&sites, &icons);
    chrome.root.layout();
}

pub(super) fn run(window: &BrowserWindow, action: Action) {
    let Some(chrome) = active_chrome(window) else {
        return;
    };
    let panel = &chrome.sidebar_sites;
    let (id, mut context, profile) = {
        let window = window.borrow();
        (window.id, window.context.clone(), window.profile.clone())
    };

    match action {
        Action::AddCurrent => {
            let page = active_saved(window);
            let title = if page.title.trim().is_empty() {
                host_label(&page.url)
            } else {
                page.title
            };
            let mut length = 0;
            let title = title
                .chars()
                .take_while(|ch| {
                    length += ch.len_utf16();
                    length <= MAX_SIDEBAR_TITLE_LENGTH
                })
                .collect();
            let site = SidebarSite {
                url: page.url,
                title,
            };
            if !site.is_valid() {
                return;
            }
            let mut profile_state = match profile.lock() {
                Ok(profile) => profile,
                Err(_) => return,
            };
            let sites = &mut profile_state.data.settings.sidebar_sites;
            if !sites.iter().any(|saved| saved.url == site.url) {
                if sites.len() >= MAX_SIDEBAR_SITES {
                    return;
                }
                sites.push(site.clone());
                profile_state.changed();
                flush(&mut profile_state);
            }
            drop(profile_state);
            panel.open(id, &mut context, profile.clone(), &site);
            for window in profile_windows(&profile) {
                refresh(&window);
            }
            return;
        }
        Action::Toggle(address) => {
            if panel.state().is_some_and(|state| state.home == address) {
                panel.close();
                focus_page(window);
            } else {
                let site = profile.lock().ok().and_then(|profile| {
                    profile
                        .data
                        .settings
                        .sidebar_sites
                        .iter()
                        .find(|site| site.url == address)
                        .cloned()
                });
                if let Some(site) = site {
                    panel.open(id, &mut context, profile, &site);
                }
            }
        }
        Action::Refresh => {}
        Action::Back => {
            if let Some(browser) = panel.browser().filter(|browser| browser.can_go_back() != 0) {
                browser.go_back();
            }
        }
        Action::Reload => {
            if let Some(browser) = panel.browser() {
                browser.reload();
            }
        }
        Action::OpenTab => {
            if let Some(state) = panel.state().filter(|state| is_web(&state.url)) {
                panel.close();
                enqueue(id, Command::OpenLink(state.url, true));
            }
        }
        Action::Close => {
            panel.close();
            focus_page(window);
        }
        Action::OpenSite(address) => {
            enqueue(id, Command::OpenLink(address, true));
            return;
        }
        Action::ReloadSite(address) => {
            if panel.state().is_some_and(|state| state.home == address) {
                if let Some(browser) = panel.browser() {
                    browser.reload();
                }
            } else {
                enqueue(id, Command::SidebarSites(Action::Toggle(address)));
                return;
            }
        }
        Action::Width(width, done) => {
            panel.resize(width);
            chrome.root.layout();
            if done {
                let width = panel.preferred.get();
                let saved = profile.lock().is_ok_and(|mut profile| {
                    if profile.data.settings.sidebar_site_width == width {
                        return false;
                    }
                    profile.data.settings.sidebar_site_width = width;
                    profile.changed();
                    flush(&mut profile);
                    true
                });
                if saved {
                    super::refresh_profile_chrome(&profile);
                }
            }
            return;
        }
        Action::Move(address, offset) => {
            change_sites(&profile, &address, |sites, index| {
                if let Some(to) = index
                    .checked_add_signed(offset)
                    .filter(|to| *to < sites.len())
                {
                    sites.swap(index, to);
                    true
                } else {
                    false
                }
            });
            return;
        }
        Action::Remove(address) => {
            change_sites(&profile, &address, |sites, index| {
                sites.remove(index);
                true
            });
            focus_page(window);
            return;
        }
        Action::Redirect(browser_id, address) => {
            let browser = panel.loaded.borrow().iter().find_map(|entry| {
                entry
                    .view
                    .browser()
                    .filter(|browser| browser.identifier() == browser_id)
            });
            if let Some(frame) = browser.and_then(|browser| browser.main_frame()) {
                frame.load_url(Some(&CefString::from(address.as_str())));
            }
        }
        Action::Title(browser_id, title) => {
            if let Some(entry) = panel
                .loaded
                .borrow_mut()
                .iter_mut()
                .find(|entry| entry.browser_id() == Some(browser_id))
            {
                entry.title = title;
            }
        }
        Action::Blocked(browser_id, address) => {
            let index = panel
                .loaded
                .borrow()
                .iter()
                .position(|entry| entry.browser_id() == Some(browser_id));
            if let Some(index) = index {
                panel.remove(index);
                enqueue(id, Command::OpenLink(address, true));
                if std::env::var_os("SCB_E2E_FIND").is_some() {
                    eprintln!("SCB_SIDEBAR blocked panel retired");
                }
            }
        }
        Action::Crashed(browser_id) => {
            let index = panel
                .loaded
                .borrow()
                .iter()
                .position(|entry| entry.browser_id() == Some(browser_id));
            if let Some(index) = index {
                panel.remove(index);
            }
        }
    }
    refresh(window);
}

fn change_sites(
    profile: &SharedProfile,
    address: &str,
    change: impl FnOnce(&mut Vec<SidebarSite>, usize) -> bool,
) {
    if let Ok(mut profile_state) = profile.lock() {
        let sites = &mut profile_state.data.settings.sidebar_sites;
        if let Some(index) = sites.iter().position(|site| site.url == address)
            && change(sites, index)
        {
            profile_state.changed();
            flush(&mut profile_state);
        }
    }
    for window in profile_windows(profile) {
        refresh(&window);
    }
}

wrap_panel_delegate! {
    struct Width { width: Arc<AtomicI32> }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: self.width.load(Ordering::Relaxed), height: 200 }
        }
    }
    impl PanelDelegate {}
}

wrap_panel_delegate! {
    struct Height { height: i32 }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            // CEF takes a size with no width as none, and would size the panel by its page.
            Size { width: 1, height: self.height }
        }
    }
    impl PanelDelegate {}
}

wrap_browser_view_delegate! {
    struct SiteViewDelegate {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

wrap_client! {
    struct SiteClient { window: WindowId, profile: SharedProfile }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(client::LifespanEvents::new(self.window, 0))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(SiteDisplay::new(self.window))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(SiteLoad::new(self.window))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(SiteNavigation::new(self.window, self.profile.clone()))
        }
    }
}

wrap_display_handler! {
    struct SiteDisplay { window: WindowId }
    impl DisplayHandler {
        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let (Some(browser), Some(title)) = (browser, title) {
                let title = title.to_string().chars().take(512).collect();
                enqueue(self.window, Command::SidebarSites(Action::Title(browser.identifier(), title)));
            }
        }

        fn on_address_change(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _url: Option<&CefString>) {
            if frame.is_some_and(|frame| frame.is_main() != 0) {
                enqueue(self.window, Command::SidebarSites(Action::Refresh));
            }
        }
    }
}

wrap_load_handler! {
    struct SiteLoad { window: WindowId }
    impl LoadHandler {
        fn on_loading_state_change(&self, _browser: Option<&mut Browser>, _loading: i32, _back: i32, _forward: i32) {
            enqueue(self.window, Command::SidebarSites(Action::Refresh));
        }
    }
}

wrap_request_handler! {
    struct SiteNavigation { window: WindowId, profile: SharedProfile }
    impl RequestHandler {
        fn on_before_browse(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, _gesture: i32, _redirected: i32) -> i32 {
            let (Some(browser), Some(frame), Some(request)) = (browser, frame, request) else { return 1 };
            let url = CefString::from(&request.url()).to_string();
            if !scterra::sidebar_sites::allows_navigation(&url, frame.is_main() != 0) { return 1; }
            if frame.is_main() == 0 { return 0; }
            if client::blocked_address(&self.profile, &url).is_some() {
                enqueue(self.window, Command::SidebarSites(Action::Blocked(browser.identifier(), url)));
                return 1;
            }
            if let Some(window) = state(self.window)
                && let Ok(profile) = self.profile.lock()
            {
                let method = CefString::from(&request.method()).to_string();
                if let Some(redirect) = window.borrow_mut().privacy.navigation_redirect(
                    &profile.data.settings.privacy,
                    profile.data.settings.strip_tracking,
                    &url,
                    &method,
                    now_ms(),
                    clean_address,
                ) {
                    enqueue(self.window, Command::SidebarSites(Action::Redirect(browser.identifier(), redirect)));
                    return 1;
                }
            }
            0
        }

        fn resource_request_handler(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, _navigation: i32, _download: i32, initiator: Option<&CefString>, _disable_handling: Option<&mut i32>) -> Option<ResourceRequestHandler> {
            client::resource_privacy(&self.profile, frame.as_deref(), request.as_deref(), initiator)
        }

        fn on_open_urlfrom_tab(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, url: Option<&CefString>, disposition: WindowOpenDisposition, gesture: i32) -> i32 {
            if disposition == WindowOpenDisposition::CURRENT_TAB {
                return 0;
            }
            client::open_link(self.window, url, disposition, gesture);
            1
        }

        fn on_render_process_terminated(&self, browser: Option<&mut Browser>, _status: TerminationStatus, _code: i32, _error: Option<&CefString>) {
            if let Some(browser) = browser {
                enqueue(self.window, Command::SidebarSites(Action::Crashed(browser.identifier())));
            }
        }
    }
}

wrap_task! {
    struct ResizeSettled { window: WindowId, revision: u64 }
    impl Task {
        fn execute(&self) {
            if let Some(window) = state(self.window)
                && let Some(chrome) = active_chrome(&window)
                && chrome.sidebar_sites.resize_revision.get() == self.revision
            {
                chrome.sidebar_sites.set_hidden_for(scterra::sidebar_sites::HiddenFor::Resizing, false);
                chrome.root.layout();
            }
        }
    }
}
