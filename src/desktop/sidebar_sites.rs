use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
};

use cef::*;
use scterra::{
    navigation::{clean_address, is_web},
    profile::now_ms,
    sidebar_sites::{MAX_SIDEBAR_SITES, MAX_SIDEBAR_TITLE_LENGTH, SidebarSite, SidebarSiteState},
};
use url::Url;

use super::{
    BrowserWindow, Command, SharedProfile, WindowId, active_chrome, active_saved, chrome, client,
    enqueue, flush, focus_page, profile_windows, state,
};

const KEEP_LOADED: usize = 4;
const PANEL_WIDTH: i32 = 400;
const RAIL_WIDTH: i32 = 44;
type RenderedRail = (Vec<SidebarSite>, Option<String>, bool);

#[derive(Clone)]
pub(super) enum Action {
    AddCurrent,
    Toggle(String),
    Refresh,
    Back,
    Reload,
    OpenTab,
    Close,
    Menu,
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
    label: LabelButton,
    back: LabelButton,
    reload: LabelButton,
    menu: LabelButton,
    width: Arc<AtomicI32>,
    loaded: RefCell<VecDeque<Loaded>>,
    open: Cell<bool>,
    hidden: Cell<scterra::sidebar_sites::HiddenReasons>,
    window: WindowId,
    resize_revision: Cell<u64>,
    dark: Cell<bool>,
    rendered_rail: RefCell<Option<RenderedRail>>,
}

impl SidebarSites {
    pub(super) fn new(window: WindowId) -> Self {
        let rail = panel_create(Some(&mut Width::new(Arc::new(AtomicI32::new(RAIL_WIDTH)))))
            .expect("CEF sites rail");
        rail.set_to_box_layout(Some(&BoxLayoutSettings {
            between_child_spacing: 4,
            inside_border_insets: Insets {
                top: 8,
                right: 4,
                bottom: 0,
                left: 4,
            },
            cross_axis_alignment: AxisAlignment::STRETCH,
            ..Default::default()
        }));
        rail.set_visible(0);
        let width = Arc::new(AtomicI32::new(PANEL_WIDTH));
        let panel = panel_create(Some(&mut Width::new(width.clone()))).expect("CEF site panel");
        let layout = panel
            .set_to_box_layout(Some(&BoxLayoutSettings {
                cross_axis_alignment: AxisAlignment::STRETCH,
                ..Default::default()
            }))
            .expect("CEF site panel layout");
        panel.set_visible(0);
        let (content, _) = chrome::panel(false, 0, 0);
        content.set_to_fill_layout();

        let (header, header_layout) = chrome::panel(true, 1, 2);
        let back = control(window, "←", "Panel back", Action::Back);
        let label = chrome::button(window, "", "Open site", Command::None);
        label.set_focusable(0);
        let reload = control(window, "↻", "Reload panel", Action::Reload);
        let open = control(window, "↗", "Open panel as tab", Action::OpenTab);
        let menu = control(window, "⋯", "Sidebar site menu", Action::Menu);
        let close = control(window, "×", "Close sidebar site", Action::Close);
        for button in [&back, &label, &reload, &open, &menu, &close] {
            chrome::add(&header, View::from(button));
        }
        chrome::flex(&header_layout, View::from(&label), 1);
        chrome::add(&panel, View::from(&header));
        chrome::add(&panel, View::from(&content));
        chrome::flex(&layout, View::from(&content), 1);
        Self {
            rail,
            panel,
            content,
            label,
            back,
            reload,
            menu,
            width,
            loaded: RefCell::new(VecDeque::new()),
            open: Cell::new(false),
            hidden: Cell::new(Default::default()),
            window,
            resize_revision: Cell::new(0),
            dark: Cell::new(false),
            rendered_rail: RefCell::new(None),
        }
    }

    pub(super) fn theme(&self, dark: bool) {
        self.dark.set(dark);
        let color = if dark { 0xff171717 } else { 0xfff9f9f9 };
        self.rail.set_background_color(color);
        self.panel.set_background_color(color);
    }

    pub(super) fn fit(&self, window_width: i32, tab_width: i32) {
        let width = (window_width - tab_width - RAIL_WIDTH - 160).clamp(120, PANEL_WIDTH);
        if self.width.swap(width, Ordering::Relaxed) != width {
            self.set_hidden_for(scterra::sidebar_sites::HiddenFor::Resizing, true);
            let revision = self.resize_revision.get().saturating_add(1);
            self.resize_revision.set(revision);
            post_delayed_task(
                ThreadId::UI,
                Some(&mut ResizeSettled::new(self.window, revision)),
                150,
            );
            self.panel.invalidate_layout();
        }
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
        let has_sites = self
            .rendered_rail
            .borrow()
            .as_ref()
            .is_some_and(|(sites, _, _)| !sites.is_empty());
        self.rail
            .set_visible(i32::from(has_sites && !self.hidden.get().is_hidden()));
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

    fn refresh(&self, window: WindowId, sites: Vec<SidebarSite>) {
        self.prune(&sites);
        let state = self.state();
        let active = state.as_ref().map(|state| state.home.clone());
        if let Some(state) = state {
            let display = if state.title.trim().is_empty() {
                host_label(&state.url)
            } else {
                state.title
            };
            let title: String = display.chars().take(20).collect();
            self.label.set_text(Some(&CefString::from(title.as_str())));
            self.label
                .set_tooltip_text(Some(&CefString::from(display.as_str())));
            self.label
                .set_accessible_name(Some(&CefString::from(display.as_str())));
            self.back.set_enabled(i32::from(state.can_go_back));
            self.reload
                .set_text(Some(&CefString::from(if state.loading {
                    "…"
                } else {
                    "↻"
                })));
        }
        let dark = self.dark.get();
        let redraw = self.rendered_rail.borrow().as_ref().is_none_or(
            |(drawn_sites, drawn_active, drawn_dark)| {
                *drawn_sites != sites || *drawn_active != active || *drawn_dark != dark
            },
        );
        if redraw {
            self.rail.remove_all_child_views();
            for site in &sites {
                let label = host_label(&site.url);
                let letter = label
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "•".into());
                let button = rail_control(
                    window,
                    &letter,
                    if site.title.is_empty() {
                        &label
                    } else {
                        &site.title
                    },
                    Action::Toggle(site.url.clone()),
                );
                if active.as_ref() == Some(&site.url) {
                    button.set_background_color(if dark { 0xff343434 } else { 0xffe5e5e5 });
                }
                chrome::add(&self.rail, View::from(&button));
            }
            if !sites.is_empty() && sites.len() < MAX_SIDEBAR_SITES {
                let add = rail_control(
                    window,
                    "+",
                    "Add this page to the sidebar",
                    Action::AddCurrent,
                );
                chrome::add(&self.rail, View::from(&add));
            }
            self.rendered_rail.replace(Some((sites, active, dark)));
        }
        self.apply_visibility();
    }

    fn menu(&self, window: &BrowserWindow, sites: &[SidebarSite]) {
        let Some(native) = window.borrow().window.clone() else {
            return;
        };
        let Some(current) = self.state() else {
            return;
        };
        let Some(index) = sites.iter().position(|site| site.url == current.home) else {
            return;
        };
        let actions = vec![
            Action::OpenTab,
            Action::Reload,
            Action::Move(current.home.clone(), -1),
            Action::Move(current.home.clone(), 1),
            Action::Remove(current.home),
        ];
        let id = window.borrow().id;
        let Some(mut menu) = menu_model_create(Some(&mut MenuEvents::new(id, actions))) else {
            return;
        };
        menu.add_item(1, Some(&CefString::from("Open as tab")));
        menu.add_item(2, Some(&CefString::from("Reload")));
        menu.add_separator();
        menu.add_item(3, Some(&CefString::from("Move up")));
        menu.set_enabled(3, i32::from(index > 0));
        menu.add_item(4, Some(&CefString::from("Move down")));
        menu.set_enabled(4, i32::from(index + 1 < sites.len()));
        menu.add_separator();
        menu.add_item(5, Some(&CefString::from("Remove from sidebar")));
        let bounds = self.menu.bounds_in_screen();
        native.show_menu(
            Some(&mut menu),
            Some(&Point {
                x: bounds.x + bounds.width,
                y: bounds.y + bounds.height,
            }),
            MenuAnchorPosition::TOPRIGHT,
        );
    }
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

fn control(window: WindowId, text: &str, tooltip: &str, action: Action) -> LabelButton {
    chrome::button(window, text, tooltip, Command::SidebarSites(action))
}

fn rail_control(window: WindowId, text: &str, tooltip: &str, action: Action) -> LabelButton {
    let button = control(window, text, tooltip, action);
    let size = Size {
        width: RAIL_WIDTH - 8,
        height: 32,
    };
    button.set_minimum_size(Some(&size));
    button.set_maximum_size(Some(&size));
    button.set_horizontal_alignment(HorizontalAlignment::CENTER);
    button
}

pub(super) fn refresh(window: &BrowserWindow) {
    let Some(chrome) = active_chrome(window) else {
        return;
    };
    let (id, profile) = {
        let window = window.borrow();
        (window.id, window.profile.clone())
    };
    let sites = profile.lock().map_or_else(
        |_| Vec::new(),
        |profile| profile.data.settings.sidebar_sites.clone(),
    );
    chrome.sidebar_sites.refresh(id, sites);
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
        Action::Menu => {
            let sites = profile.lock().map_or_else(
                |_| Vec::new(),
                |profile| profile.data.settings.sidebar_sites.clone(),
            );
            panel.menu(window, &sites);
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

wrap_menu_model_delegate! {
    struct MenuEvents { id: WindowId, actions: Vec<Action> }
    impl MenuModelDelegate {
        fn execute_command(&self, _model: Option<&mut MenuModel>, command: i32, _flags: EventFlags) {
            if let Some(action) = self.actions.get(command.saturating_sub(1) as usize) {
                enqueue(self.id, Command::SidebarSites(action.clone()));
            }
        }
    }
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
