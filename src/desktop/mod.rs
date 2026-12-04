mod assistant_actions;
mod audible;
mod bookmark_actions;
mod chrome;
mod clear_data;
mod client;
mod downloads;
mod element_picker;
mod file_actions;
mod find_actions;
mod pages;
mod permission_actions;
mod print_dialog;
mod qr_actions;
mod reader_actions;
mod reading_page;
mod reporting;
mod shortcut_actions;
mod sidebar_sites;
mod site_appearance;
mod site_icons;
mod site_notifications;
mod site_styles;
mod tab_utility_actions;
mod vertical_tabs;

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet, VecDeque},
    error::Error,
    path::PathBuf,
    rc::Rc as LocalRc,
    sync::{Arc, Mutex},
};

use cef::*;
use directories::ProjectDirs;
use scterra::{
    navigation::{
        NEW_TAB, SEARCH_ENGINES, clean_address, display_address, error_page, is_internal,
        is_new_tab, is_web, openable, resolve,
    },
    omnibox::{self, Action, Autofill, OpenTab, Options},
    profile::{Profile, SavedTab, Session, WindowBounds},
    tab_tools::tabs::{SPLIT_STANDARD, clamp_split_ratio},
};
use url::Url;

use chrome::{Chrome, Suggestion, TabLabel};
use pages::SharedProfile;

type WindowId = u64;
type TabId = u64;
type BrowserWindow = LocalRc<RefCell<WindowState>>;

thread_local! {
    static APP: RefCell<Option<Application>> = const { RefCell::new(None) };
}

struct Application {
    profile: SharedProfile,
    windows: BTreeMap<WindowId, BrowserWindow>,
    browsers: HashSet<i32>,
    transfers: downloads::Transfers,
    reporting: Option<reporting::Reporting>,
    next_window: WindowId,
    startup_urls: Vec<String>,
    quitting: bool,
    session_save_pending: bool,
}

#[derive(Clone)]
enum Command {
    None,
    NewTab,
    CollapseSidebar,
    SearchTabs,
    EditWorkspace(Option<vertical_tabs::WorkspaceEditor>),
    CreateWorkspace(String),
    RenameWorkspace(u64, String),
    RemoveWorkspace(u64),
    SwitchWorkspace(u64),
    WorkspaceByIndex(usize),
    CloseTab(Option<TabId>),
    TabUtility(tab_utility_actions::Action),
    SidebarSites(sidebar_sites::Action),
    Notifications(site_notifications::Action),
    Activate(TabId),
    Reopen,
    NextTab(i32),
    EndRecentCycle,
    NumberTab(usize),
    MoveTab(i32),
    /// A dragged tab dropped at a place among its workspace's tabs.
    MoveTabTo(TabId, usize),
    /// The tab sidebar's edge dragged to a width, and whether it was let go.
    SidebarWidth(i32, bool),
    Go(String),
    /// The home page, or the new tab page when there is none, as the original's goHome.
    Home,
    OpenLink(String, bool),
    InternalAction(TabId, Url),
    TabError(TabId, String, String),
    RedirectTab(TabId, String),
    Page(&'static str),
    AddressEnter(String, bool),
    CopyCalculation(String),
    FillAddress(String),
    AcceptAutofill,
    FocusAddress,
    CancelAddressEdit,
    Suggest(String, bool),
    SuggestStep(i32),
    HideSuggestions,
    Back,
    Forward,
    Reload(bool),
    NewWindow(bool),
    CloseWindow,
    Minimize,
    Maximize,
    Quit,
    Fullscreen,
    RefreshPermissions,
    PermissionAnswer(u64, bool),
    StartFind,
    FindInTab(TabId, String),
    TabTextResult(find_actions::TextReply),
    FindMatchCase,
    Find(String),
    FindNext(bool),
    CloseFind,
    Zoom(Option<f64>),
    Bookmark,
    BookmarkAllTabs,
    ImportBookmarks(TabId, Option<String>, Option<scterra::library::BrowserData>),
    ExportBookmarks(TabId, PathBuf),
    BookmarksBar,
    BookmarkFolder(u64),
    BookmarkOverflow(usize),
    SaveToReadingList,
    Pin,
    Mute,
    Split,
    /// Split view's Swap sides.
    SplitSwap,
    /// Split view's Show only this tab.
    SplitKeep(TabId),
    /// Split view's Open links on the right, on or off.
    SplitLink,
    /// The divider dragged to a share of the room, and whether it was let go.
    SplitRatio(f64, bool),
    /// A link from the left of a linked split, opened on the right.
    OpenLinked(TabId, String),
    Menu,
    DevTools,
    Print,
    PrintDialog(print_dialog::Action),
    OpenFile,
    SaveHtml,
    SaveMhtml,
    Screenshot,
    PickElement,
    WatchElement,
    PickedElement(element_picker::Purpose, TabId, u64, String, String),
    ShareQr,
    ViewSource,
    ToggleReader,
    TranslateMenu,
    Translate(&'static str),
    ReaderArticle(TabId, scterra::page_tools::reader::ReaderArticle),
}

struct Tab {
    id: TabId,
    saved: SavedTab,
    view: Option<BrowserView>,
    allowed_internal: Option<String>,
    last_recorded: Option<String>,
    loading: bool,
    failed: bool,
    last_active_at: i64,
    document_epoch: u64,
    /// The frames of its page now playing sound.
    audible: audible::Frames,
}

struct WindowState {
    id: WindowId,
    window: Option<Window>,
    chrome: Option<LocalRc<Chrome>>,
    context: RequestContext,
    profile: SharedProfile,
    private: bool,
    privacy: scterra::privacy::service::PrivacyState,
    tabs: Vec<Tab>,
    closed: VecDeque<SavedTab>,
    next_tab: TabId,
    active: TabId,
    split: Option<[TabId; 2]>,
    /// The left page's share of split view.
    split_ratio: f64,
    /// Whether the left page's links open on the right.
    split_linked: bool,
    /// The first pages wait for the sites rail's document, so the rail can be clicked by the time
    /// they show. A delayed task shows them anyway should it never load.
    tabs_waiting: bool,
    workspace_tabs: BTreeMap<u64, TabId>,
    initial_size: Option<[i32; 2]>,
    normal_bounds: Option<WindowBounds>,
    initial_maximized: bool,
    permissions: permission_actions::Permissions,
    notifications: LocalRc<RefCell<scterra::privacy::site_notifications::NotificationInbox>>,
    system_dark: bool,
    suggestions: Vec<Suggestion>,
    selection: Option<usize>,
    autofill: Option<Autofill>,
    find_bar: scterra::page_tools::find::FindBar,
    text_search: find_actions::TextSearch,
    print_dialog: Option<print_dialog::Dialog>,
    shortcut_actions: Vec<Command>,
    shortcut_signature: Option<(
        scterra::tab_tools::shortcuts::ShortcutOverrides,
        Option<u64>,
    )>,
    recent_cycle: scterra::tab_tools::shortcuts::RecentCycle,
}

pub fn run() -> Result<i32, Box<dyn Error>> {
    api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = cef::args::Args::new();
    let mut app = BrowserApp::new();
    let exit_code = execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if exit_code >= 0 {
        return Ok(exit_code);
    }

    let data_dir: PathBuf = match std::env::var_os("SCTERRA_DATA_DIR") {
        Some(directory) => std::path::absolute(directory)?,
        None => ProjectDirs::from("dev", "sc-simpledev", "scTerra Rust")
            .ok_or("Could not determine the user data directory")?
            .data_local_dir()
            .to_owned(),
    };
    let profile = Profile::open(data_dir.clone())?;
    scterra::reports::panic_log::install(data_dir.join(scterra::reports::panic_log::FILE_NAME));
    let last_download = profile
        .data
        .downloads
        .iter()
        .map(|item| item.id)
        .max()
        .unwrap_or_default();
    let profile = Arc::new(Mutex::new(profile));
    let executable = std::env::current_exe()?;
    let binary_dir = executable
        .parent()
        .ok_or("Could not locate application resources")?;
    // Cargo leaves CEF under build/. A distribution may place it beside the executable.
    let resources = [binary_dir.to_owned(), binary_dir.join("build")]
        .into_iter()
        .find(|path| path.join("resources.pak").is_file())
        .ok_or("Could not locate Chromium resources")?;
    let resources = resources
        .to_str()
        .ok_or("Chromium resource path must be UTF-8")?;
    let locales = PathBuf::from(resources).join("locales");
    let data_dir = data_dir.to_str().ok_or("Profile path must be UTF-8")?;
    let current_dir = std::env::current_dir().unwrap_or_else(|_| binary_dir.to_owned());
    let startup_urls = scterra::navigation::urls_from_args(
        std::env::args_os()
            .skip(1)
            .filter_map(|entry| entry.into_string().ok()),
        &current_dir,
    );
    APP.with(|state| {
        *state.borrow_mut() = Some(Application {
            profile,
            windows: BTreeMap::new(),
            browsers: HashSet::new(),
            transfers: downloads::Transfers::seed(last_download),
            reporting: None,
            next_window: 1,
            startup_urls,
            quitting: false,
            session_save_pending: false,
        });
    });

    let settings = Settings {
        root_cache_path: CefString::from(data_dir),
        cache_path: CefString::from(format!("{data_dir}/chromium").as_str()),
        resources_dir_path: CefString::from(resources),
        locales_dir_path: CefString::from(locales.to_str().ok_or("Locale path must be UTF-8")?),
        ..Default::default()
    };
    let initialized = initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if initialized == 0 {
        return Err("Chromium could not initialize".into());
    }
    run_message_loop();
    APP.with(|state| {
        if let Some(reporting) = state
            .borrow()
            .as_ref()
            .and_then(|app| app.reporting.as_ref())
        {
            reporting.finish();
        }
    });
    APP.with(|state| {
        state.borrow_mut().take();
    });
    element_picker::shutdown();
    site_styles::shutdown();
    file_actions::shutdown();
    shutdown();
    Ok(0)
}

wrap_app! {
    struct BrowserApp;

    impl App {
        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(scterra::google_sign_in::renderer::handler())
        }

        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            if let Some(registrar) = registrar {
                use sys::cef_scheme_options_t::*;
                registrar.add_custom_scheme(Some(&CefString::from(pages::SCHEME)),
                    CEF_SCHEME_OPTION_STANDARD as i32 | CEF_SCHEME_OPTION_DISPLAY_ISOLATED as i32 | CEF_SCHEME_OPTION_SECURE as i32);
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(BrowserStartup::new())
        }
    }
}

wrap_browser_process_handler! {
    struct BrowserStartup;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let (profile, urls) = APP.with(|state| {
                let mut state = state.borrow_mut();
                let app = state.as_mut().expect("application");
                (app.profile.clone(), std::mem::take(&mut app.startup_urls))
            });
            let Some(context) = request_context_get_global_context() else {
                quit_message_loop();
                return;
            };
            if !pages::install(&context, profile.clone()) {
                eprintln!("Could not register the browser pages");
                quit_message_loop();
                return;
            }
            let reporting = reporting::Reporting::start(profile.clone());
            APP.with(|state| {
                if let Some(app) = state.borrow_mut().as_mut() {
                    app.reporting = Some(reporting);
                }
            });
            let mut sessions = profile.lock().map_or_else(|_| Vec::new(), |profile| {
                if profile.data.settings.restore_session { profile.data.windows.clone() } else { Vec::new() }
            });
            if sessions.is_empty() {
                // "Open these pages", unless something else was asked for, like a link from another app.
                let startup_pages = profile.lock().map_or_else(|_| Vec::new(), |profile| {
                    let settings = &profile.data.settings;
                    if settings.open_startup_pages && !settings.restore_session && urls.is_empty() {
                        settings.startup_pages.clone()
                    } else {
                        Vec::new()
                    }
                });
                let placement = profile.lock().ok().and_then(|profile| profile.data.windows.first().map(Session::window_only)).unwrap_or_default();
                sessions.push(Session {
                    tabs: startup_pages.into_iter().map(|url| SavedTab { url, ..SavedTab::default() }).collect(),
                    ..placement
                });
            }
            if !urls.is_empty() {
                let first = &mut sessions[0];
                first.active = first.tabs.len();
                first.tabs.extend(urls.into_iter().map(|url| SavedTab { url, ..SavedTab::default() }));
            }
            for session in sessions {
                create_window(context.clone(), profile.clone(), session);
            }
            persist_sessions();
            tab_utility_actions::start();
            post_delayed_task(ThreadId::UI, Some(&mut UpdateNewTabClocks::new()), 10_000);
        }
    }
}

wrap_task! {
    struct UpdateNewTabClocks;

    impl Task {
        fn execute(&self) {
            let windows = APP.with(|state| state.borrow().as_ref().map(|app| {
                app.windows.values().cloned().collect::<Vec<_>>()
            }));
            let Some(windows) = windows else { return };
            if windows.is_empty() {
                return;
            }
            let (time, date) = pages::clock_text();
            let Ok(time) = serde_json::to_string(&time) else { return };
            let Ok(date) = serde_json::to_string(&date) else { return };
            // Only update the two text nodes on the browser-owned new tab page.
            let script = CefString::from(format!(
                "document.getElementById('clock-time')?.replaceChildren({time}); document.getElementById('clock-date')?.replaceChildren({date});"
            ).as_str());
            for window in windows {
                let views = window.borrow().tabs.iter().filter(|tab| is_new_tab(&tab.saved.url))
                    .filter_map(|tab| tab.view.clone()).collect::<Vec<_>>();
                for view in views {
                    if let Some(frame) = view.browser().and_then(|browser| browser.main_frame())
                        && is_new_tab(&CefString::from(&frame.url()).to_string())
                    {
                        frame.execute_java_script(Some(&script), None, 0);
                    }
                }
            }
            post_delayed_task(ThreadId::UI, Some(&mut UpdateNewTabClocks::new()), 10_000);
        }
    }
}

fn create_window(context: RequestContext, profile: SharedProfile, mut session: Session) {
    let id = APP.with(|state| {
        let mut state = state.borrow_mut();
        let app = state.as_mut().expect("application");
        let id = app.next_window;
        app.next_window += 1;
        id
    });
    let private = profile.lock().is_ok_and(|profile| profile.is_private());
    if session.tabs.is_empty() {
        session.tabs.push(SavedTab::default());
    }
    let tabs: Vec<_> = session
        .tabs
        .into_iter()
        .enumerate()
        .map(|(index, saved)| make_tab(index as TabId + 1, saved))
        .collect();
    let active = tabs[session.active.min(tabs.len() - 1)].id;
    let split = session
        .split
        .and_then(|[a, b]| Some([tabs.get(a)?.id, tabs.get(b)?.id]));
    let notifications = profile_windows(&profile)
        .first()
        .map(|window| window.borrow().notifications.clone())
        .unwrap_or_default();
    let state = LocalRc::new(RefCell::new(WindowState {
        id,
        window: None,
        chrome: None,
        context,
        profile,
        private,
        privacy: Default::default(),
        next_tab: tabs.len() as TabId + 1,
        active,
        split,
        split_ratio: clamp_split_ratio(session.split_ratio.unwrap_or(SPLIT_STANDARD)),
        split_linked: false,
        tabs_waiting: false,
        workspace_tabs: BTreeMap::new(),
        tabs,
        closed: VecDeque::new(),
        initial_size: session.size,
        normal_bounds: session.bounds,
        initial_maximized: session.maximized,
        permissions: Default::default(),
        notifications,
        system_dark: false,
        suggestions: Vec::new(),
        selection: None,
        autofill: None,
        find_bar: Default::default(),
        text_search: Default::default(),
        print_dialog: None,
        shortcut_actions: Vec::new(),
        shortcut_signature: None,
        recent_cycle: Default::default(),
    }));
    APP.with(|app| {
        app.borrow_mut()
            .as_mut()
            .expect("application")
            .windows
            .insert(id, state);
    });
    if window_create_top_level(Some(&mut WindowEvents::new(id))).is_none() {
        eprintln!("Could not create a browser window");
        remove_window(id);
    }
}

fn state(id: WindowId) -> Option<BrowserWindow> {
    APP.with(|state| state.borrow().as_ref()?.windows.get(&id).cloned())
}

fn make_tab(id: TabId, saved: SavedTab) -> Tab {
    Tab {
        id,
        saved,
        view: None,
        allowed_internal: None,
        last_recorded: None,
        loading: false,
        failed: false,
        last_active_at: scterra::profile::now_ms() as i64,
        document_epoch: 0,
        audible: audible::Frames::default(),
    }
}

wrap_window_delegate! {
    struct WindowEvents { id: WindowId }

    impl ViewDelegate {
        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 540, height: 360 }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 { 1 }

        fn initial_show_state(&self, _window: Option<&mut Window>) -> ShowState {
            if state(self.id).is_some_and(|window| window.borrow().initial_maximized) {
                ShowState::MAXIMIZED
            } else { ShowState::NORMAL }
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            let (saved, size) = state(self.id).map_or((None, None), |window| {
                let state = window.borrow(); (state.normal_bounds, state.initial_size)
            });
            let wanted = saved.map(|bounds| Rect { x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height });
            let area = wanted.as_ref().and_then(|bounds| display_get_matching_bounds(Some(bounds), 0))
                .or_else(display_get_primary)
                .map_or(Rect { x: 0, y: 0, width: 1320, height: 860 }, |display| display.work_area());
            let [width, height] = size.unwrap_or([1320, 860]);
            let initial = saved.unwrap_or(WindowBounds {
                x: area.x.saturating_add((area.width - width.min(area.width)) / 2),
                y: area.y.saturating_add((area.height - height.min(area.height)) / 2), width, height,
            }).fit_to(WindowBounds { x: area.x, y: area.y, width: area.width, height: area.height });
            if let Some(window) = state(self.id) { window.borrow_mut().normal_bounds = Some(initial); }
            Rect { x: initial.x, y: initial.y, width: initial.width, height: initial.height }
        }

        fn on_window_bounds_changed(&self, native: Option<&mut Window>, bounds: Option<&Rect>) {
            let Some(native) = native else { return };
            set_drag_area(native);
            if let Some(state) = state(self.id) {
                if native.is_maximized() == 0 && native.is_minimized() == 0 && native.is_fullscreen() == 0 {
                    let bounds = native.bounds_in_screen();
                    if bounds.width > 0 && bounds.height > 0 {
                        state.borrow_mut().normal_bounds = Some(WindowBounds { x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height });
                    }
                }
                persist_sessions();
                if let Some(chrome) = active_chrome(&state) {
                    chrome.layout_suggestions();
                    chrome.fit_site_panel(native.size().width);
                    refresh_bookmarks(&state);
                }
                if let Some(bounds) = bounds {
                    print_dialog::resize(&state, bounds);
                }
            }
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let (Some(window), Some(state)) = (window, state(self.id)) else { return };
            let chrome = LocalRc::new(Chrome::new(self.id));
            {
                let mut state = state.borrow_mut();
                state.window = Some(window.clone());
                let color = window.theme_color(sys::cef_color_id_t::CEF_ColorPrimaryBackground as i32);
                state.system_dark = color & 0xff < 128;

                state.chrome = Some(chrome.clone());
            }
            // CEF adds a plain native child as each overlay's stacking anchor.
            // A fill layout stretches that anchor over the browser controls,
            // even while the overlay widget itself is hidden.
            let window_layout = window
                .set_to_box_layout(Some(&BoxLayoutSettings {
                    horizontal: 0,
                    cross_axis_alignment: AxisAlignment::STRETCH,
                    ..Default::default()
                }))
                .expect("CEF window layout");
            chrome::add(window, View::from(&chrome.root));
            chrome::flex(&window_layout, View::from(&chrome.root), 1);
            let mut context = state.borrow().context.clone();
            chrome.attach(window, self.id, &mut context);
            set_drag_area(window);
            if let Some(mut icon) = image_create() {
                icon.add_png(1.0, Some(include_bytes!("../../assets/icon.png")));
                window.set_window_icon(Some(&mut icon));
            }
            shortcut_actions::install(&state);
            refresh_theme(&state);
            // The sites rail's document is made with its buttons in it, before the page, so it can
            // be clicked as soon as the window shows.
            sidebar_sites::refresh(&state);
            if active_chrome(&state).is_some_and(|chrome| chrome.sidebar_sites.has_rail()) {
                state.borrow_mut().tabs_waiting = true;
                post_delayed_task(ThreadId::UI, Some(&mut ShowWaitingTabs::new(self.id)), 3_000);
            } else {
                show_tabs(&state);
            }
            refresh_bookmarks(&state);
            window.show();
            if is_new_tab(&active_saved(&state).url) {
                enqueue(self.id, Command::FocusAddress);
            }
        }

        fn on_theme_colors_changed(&self, native: Option<&mut Window>, chrome_theme: i32) {
            let (Some(native), Some(window)) = (native, state(self.id)) else { return };
            let (chrome, profile, system_dark) = {
                let mut state = window.borrow_mut();
                if chrome_theme == 0 {
                    let color = native.theme_color(sys::cef_color_id_t::CEF_ColorPrimaryBackground as i32);
                    state.system_dark = color & 0xff < 128;
                }
                (state.chrome.clone(), state.profile.clone(), state.system_dark)
            };
            if let (Some(chrome), Ok(profile)) = (chrome, profile.lock()) {
                let dark = profile.data.settings.theme.is_dark(system_dark);
                drop(profile);
                chrome.reset_theme(native, dark);
            }
        }

        fn on_accelerator(&self, _window: Option<&mut Window>, index: i32) -> i32 {
            if state(self.id).is_some_and(|window| shortcut_actions::recording(&window)) {
                if std::env::var_os("SCB_E2E_FIND").is_some() { eprintln!("SCB_SHORTCUT recording suppressed action"); }
                return 0;
            }
            let command = state(self.id).and_then(|window| window.borrow().shortcut_actions.get(index.saturating_sub(1) as usize).cloned());
            if let Some(command) = command { enqueue(self.id, command); return 1; }
            0
        }

        fn on_key_event(&self, _window: Option<&mut Window>, event: Option<&KeyEvent>) -> i32 {
            if let Some(event) = event { shortcut_actions::released(self.id, event); }
            0
        }

        fn on_window_closing(&self, _window: Option<&mut Window>) {
            if let Some(window) = state(self.id) { permission_actions::close(&window); }
            flush_sessions();
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 { 1 }
        fn can_resize(&self, _window: Option<&mut Window>) -> i32 { 1 }
        fn can_minimize(&self, _window: Option<&mut Window>) -> i32 { 1 }
        fn can_maximize(&self, _window: Option<&mut Window>) -> i32 { 1 }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            remove_window(self.id);
        }
    }
}

fn set_drag_area(window: &Window) {
    window.set_draggable_regions(Some(&[DraggableRegion {
        bounds: Rect {
            x: 0,
            y: 0,
            width: window.size().width,
            height: 4,
        },
        draggable: 1,
    }]));
}

fn remove_window(id: WindowId) {
    // Drop CEF view references outside the APP borrow since destruction may call back into CEF.
    let removed = APP.with(|app| {
        app.borrow_mut()
            .as_mut()
            .and_then(|app| app.windows.remove(&id))
    });
    if let Some(window) = &removed {
        window.borrow().notifications.borrow_mut().forget_window(id);
    }
    drop(removed);
    persist_sessions();
    maybe_quit();
}

fn maybe_quit() {
    let quit = APP.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|app| app.windows.is_empty() && app.browsers.is_empty())
    });
    if quit {
        quit_message_loop();
    }
}

fn persist_sessions() {
    let schedule = APP.with(|state| {
        let mut state = state.borrow_mut();
        let Some(app) = state
            .as_mut()
            .filter(|app| !app.quitting && !app.session_save_pending)
        else {
            return false;
        };
        app.session_save_pending = true;
        true
    });
    if schedule {
        post_delayed_task(ThreadId::UI, Some(&mut SaveSessions::new()), 1000);
    }
}

wrap_task! {
    struct SaveSessions;
    impl Task {
        fn execute(&self) {
            APP.with(|state| { if let Some(app) = state.borrow_mut().as_mut() { app.session_save_pending = false; } });
            flush_sessions();
        }
    }
}

fn flush_sessions() {
    let Some((profile, windows, quitting)) = APP.with(|state| {
        let state = state.borrow();
        let app = state.as_ref()?;
        Some((
            app.profile.clone(),
            app.windows.values().cloned().collect::<Vec<_>>(),
            app.quitting,
        ))
    }) else {
        return;
    };
    if quitting {
        return;
    }
    let sessions = windows
        .iter()
        .filter_map(|window| {
            let state = window.borrow();
            if state.private {
                return None;
            }
            let index = |id: TabId| state.tabs.iter().position(|tab| tab.id == id);
            Some(Session {
                tabs: state.tabs.iter().map(|tab| tab.saved.clone()).collect(),
                active: index(state.active).unwrap_or_default(),
                split: state.split.and_then(|[a, b]| Some([index(a)?, index(b)?])),
                size: state
                    .normal_bounds
                    .map(|bounds| [bounds.width, bounds.height])
                    .or(state.initial_size),
                bounds: state.normal_bounds,
                maximized: state
                    .window
                    .as_ref()
                    .filter(|window| window.is_valid() != 0)
                    .map_or(state.initial_maximized, |window| window.is_maximized() != 0),
                split_ratio: Some(state.split_ratio),
            })
        })
        .collect::<Vec<_>>();
    if let Ok(mut profile) = profile.lock() {
        if !sessions.is_empty() && profile.data.windows != sessions {
            profile.data.windows = sessions;
            profile.changed();
        }
        flush(&mut profile);
    }
}

fn flush(profile: &mut Profile) {
    if let Err(error) = profile.flush() {
        eprintln!("Could not save browser data: {error}");
    }
}

wrap_task! {
    struct Dispatch { id: WindowId, action: Command }
    impl Task {
        fn execute(&self) { dispatch(self.id, self.action.clone()); }
    }
}

wrap_task! {
    struct ShowWaitingTabs { id: WindowId }
    impl Task {
        fn execute(&self) {
            if let Some(window) = state(self.id) {
                show_waiting_tabs(&window);
            }
        }
    }
}

/// Shows the first pages once the sites rail can be clicked, if they are still waiting for it.
fn show_waiting_tabs(window: &BrowserWindow) {
    let waiting = std::mem::take(&mut window.borrow_mut().tabs_waiting);
    if waiting {
        show_tabs(window);
    }
}

fn enqueue(id: WindowId, action: Command) {
    post_task(ThreadId::UI, Some(&mut Dispatch::new(id, action)));
}

fn show_tabs(window: &BrowserWindow) {
    let pending_find = find_actions::tab_changed(window);
    let ids = {
        let window = window.borrow();
        window
            .split
            .map_or_else(|| vec![window.active], |ids| ids.to_vec())
    };
    for id in &ids {
        attach(window, *id);
    }
    let views = {
        let window = window.borrow();
        if window.chrome.is_none() {
            return;
        }
        window
            .tabs
            .iter()
            .filter_map(|tab| Some((tab.id, tab.view.clone()?)))
            .collect::<Vec<_>>()
    };
    for (id, view) in views {
        view.set_visible(i32::from(ids.contains(&id)));
    }
    arrange_pages(window);
    refresh(window, true);
    if pending_find {
        find_actions::show(window, true);
    }
}

/// Split view's two pages side by side, left then right, or the one page.
fn arrange_pages(window: &BrowserWindow) {
    let (chrome, split) = {
        let mut state = window.borrow_mut();
        if state.split.is_none() {
            state.split_linked = false;
        }
        let view = |id: TabId| {
            state
                .tabs
                .iter()
                .find(|tab| tab.id == id)
                .and_then(|tab| tab.view.clone())
        };
        let split = state
            .split
            .and_then(|[left, right]| Some(([view(left)?, view(right)?], state.split_ratio)));
        (state.chrome.clone(), split)
    };
    if let Some(chrome) = chrome {
        chrome.split_pages(split);
    }
}

fn attach(window: &BrowserWindow, id: TabId) {
    let (chrome, mut context, window_id, address) = {
        let mut state = window.borrow_mut();
        let Some(chrome) = state.chrome.clone() else {
            return;
        };
        let (context, window_id) = (state.context.clone(), state.id);
        let Some(tab) = state
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id && tab.view.is_none())
        else {
            return;
        };
        let address = tab.saved.url.clone();
        tab.allowed_internal = is_internal(&address).then(|| address.clone());
        (chrome, context, window_id, address)
    };
    let mut client = client::PageClient::new(window_id, id, window.borrow().profile.clone());
    let settings = BrowserSettings::default();
    let mut extra = site_notifications::extra(window);
    let Some(view) = browser_view_create(
        Some(&mut client),
        Some(&CefString::from(address.as_str())),
        Some(&settings),
        extra.as_mut(),
        Some(&mut context),
        Some(&mut ViewEvents::new(window_id, id)),
    ) else {
        eprintln!("Could not create a Chromium tab");
        return;
    };
    if let Some(tab) = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == id) {
        tab.view = Some(view.clone());
    }
    view.set_prefer_accelerators(1);
    chrome::add(&chrome.pages, View::from(&view));
    if let Some(layout) = chrome
        .pages
        .get_layout()
        .and_then(|layout| layout.as_box_layout())
    {
        chrome::flex(&layout, View::from(&view), 1);
    }
}

wrap_browser_view_delegate! {
    struct ViewEvents { id: WindowId, tab: TabId }
    impl ViewDelegate {
        fn on_focus(&self, _view: Option<&mut View>) {
            if let Some(window) = state(self.id) {
                let changed = {
                    let mut state = window.borrow_mut();
                    if state.split.is_some_and(|split| split.contains(&self.tab)) && state.active != self.tab {
                        state.active = self.tab;
                        true
                    } else {
                        false
                    }
                };
                if changed {
                    refresh(&window, true);
                }
            }
        }
    }
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

fn refresh(window: &BrowserWindow, location: bool) {
    permission_actions::refresh(window);
    let (chrome, native, profile, labels, active, url, workspace, title, loading, private, split) = {
        let state = window.borrow();
        let Some(chrome) = state.chrome.clone() else {
            return;
        };
        let Some(tab) = state.tabs.iter().find(|tab| tab.id == state.active) else {
            return;
        };
        let labels = state
            .tabs
            .iter()
            .filter(|other| other.saved.workspace == tab.saved.workspace)
            .map(|tab| TabLabel {
                id: tab.id,
                title: tab.saved.title.clone(),
                url: tab.saved.url.clone(),
                loading: tab.loading,
                active: tab.id == state.active,
                pinned: tab.saved.pinned,
                split: state.split.is_some_and(|pair| pair.contains(&tab.id)),
            })
            .collect::<Vec<_>>();
        (
            chrome,
            state.window.clone(),
            state.profile.clone(),
            labels,
            tab.view.clone(),
            tab.saved.url.clone(),
            tab.saved.workspace,
            tab.saved.title.clone(),
            tab.loading,
            state.private,
            state
                .split
                .map(|pair| (pair, state.split_ratio, state.split_linked)),
        )
    };
    let Some((vertical, collapsed, bookmarked, workspaces, widths)) =
        profile.lock().ok().map(|profile| {
            (
                profile.data.settings.vertical_tabs,
                profile.data.settings.sidebar_collapsed,
                profile
                    .data
                    .bookmarks
                    .iter()
                    .any(|bookmark| bookmark.url == url),
                profile.data.workspaces.clone(),
                (
                    profile.data.settings.sidebar_width,
                    profile.data.settings.sidebar_site_width,
                ),
            )
        })
    else {
        return;
    };
    chrome.saved_widths(widths.0, widths.1);
    let browser = active.and_then(|view| view.browser());
    let shown = display_address(&url);
    let location = location.then_some(shown.as_ref());
    chrome.location(
        location,
        browser
            .as_ref()
            .is_some_and(|browser| browser.can_go_back() != 0),
        browser
            .as_ref()
            .is_some_and(|browser| browser.can_go_forward() != 0),
        loading,
        bookmarked,
    );
    chrome.tabs(&labels, vertical, collapsed, &workspaces, workspace);
    if let Some((pair, ratio, linked)) = split {
        let card = |id: TabId| labels.iter().find(|label| label.id == id);
        if let (Some(left), Some(right)) = (card(pair[0]), card(pair[1])) {
            chrome.split_bar([left, right], ratio, linked);
        }
    }
    if let Some(native) = native.filter(|window| window.is_valid() != 0) {
        chrome.fit_site_panel(native.size().width);
        let name = if private {
            "scTerra · Private"
        } else {
            "scTerra"
        };
        native.set_title(Some(&CefString::from(format!("{title} — {name}").as_str())));
    }
}

fn refresh_theme(window: &BrowserWindow) {
    let (native, chrome, profile, context, system_dark) = {
        let state = window.borrow();
        (
            state.window.clone(),
            state.chrome.clone(),
            state.profile.clone(),
            state.context.clone(),
            state.system_dark,
        )
    };
    let theme = profile
        .lock()
        .map(|profile| profile.data.settings.theme)
        .unwrap_or_default();
    let variant = match theme {
        scterra::native_theme::Theme::System => ColorVariant::SYSTEM,
        scterra::native_theme::Theme::Light => ColorVariant::LIGHT,
        scterra::native_theme::Theme::Dark => ColorVariant::DARK,
    };
    if context.chrome_color_scheme_mode() != variant {
        context.set_chrome_color_scheme(variant, 0);
    }
    if let (Some(native), Some(chrome)) = (native, chrome) {
        chrome.apply_theme(&native, theme.is_dark(system_dark));
    }
}

fn refresh_bookmarks(window: &BrowserWindow) {
    let (id, chrome, profile) = {
        let window = window.borrow();
        (window.id, window.chrome.clone(), window.profile.clone())
    };
    if let (Some(chrome), Ok(profile)) = (chrome, profile.lock()) {
        let settings = profile.data.settings.clone();
        let bookmarks = profile.data.library.bookmarks.list();
        let folders = profile.data.library.bookmarks.groups();
        drop(profile);
        let width = window
            .borrow()
            .window
            .as_ref()
            .map_or(1320, |window| window.size().width);
        chrome.bookmarks(id, &settings, &bookmarks, &folders, width);
    }
    // As the original's publishBookmarks: a bookmark with no icon asks its site once.
    site_icons::fill_missing(window);
}

fn active_saved(window: &BrowserWindow) -> SavedTab {
    let window = window.borrow();
    window
        .tabs
        .iter()
        .find(|tab| tab.id == window.active)
        .map_or_else(SavedTab::default, |tab| tab.saved.clone())
}

fn active_view(window: &BrowserWindow) -> Option<BrowserView> {
    let window = window.borrow();
    window
        .tabs
        .iter()
        .find(|tab| tab.id == window.active)?
        .view
        .clone()
}

fn browser(window: &BrowserWindow) -> Option<Browser> {
    active_view(window)?.browser()
}

fn active_chrome(window: &BrowserWindow) -> Option<LocalRc<Chrome>> {
    window.borrow().chrome.clone()
}

fn active_workspace(window: &BrowserWindow) -> u64 {
    let state = window.borrow();
    state
        .tabs
        .iter()
        .find(|tab| tab.id == state.active)
        .map_or(0, |tab| tab.saved.workspace)
}

fn workspace_tab(window: &WindowState, id: u64) -> Option<TabId> {
    window.workspace_tabs.get(&id).copied().or_else(|| {
        window
            .tabs
            .iter()
            .find(|tab| tab.saved.workspace == id)
            .map(|tab| tab.id)
    })
}

fn switch_workspace(window: &BrowserWindow, id: u64) {
    let Some(candidate) = ({
        let state = window.borrow();
        state
            .profile
            .lock()
            .ok()
            .filter(|profile| {
                profile
                    .data
                    .workspaces
                    .iter()
                    .any(|workspace| workspace.id == id)
            })
            .map(|_| workspace_tab(&state, id))
    }) else {
        return;
    };
    if let Some(candidate) = candidate {
        activate(window, candidate);
    } else {
        add_tab(
            window,
            SavedTab {
                workspace: id,
                ..SavedTab::default()
            },
            true,
        );
        if let Some(chrome) = active_chrome(window) {
            chrome.address.request_focus();
        }
    }
}

fn active_id(window: &BrowserWindow) -> TabId {
    window.borrow().active
}

fn focus_page(window: &BrowserWindow) {
    if let Some(view) = active_view(window) {
        view.request_focus();
    }
}

fn activate(window: &BrowserWindow, id: TabId) {
    window.borrow_mut().recent_cycle.end();
    let pending_find = window.borrow().find_bar.pending_for(id);
    {
        let mut state = window.borrow_mut();
        state.autofill = None;
        let Some(workspace) = state
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| tab.saved.workspace)
        else {
            return;
        };
        state.workspace_tabs.insert(workspace, id);
        state.active = id;
        if let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.last_active_at = scterra::profile::now_ms() as i64;
        }
        if state.split.is_some_and(|pair| !pair.contains(&id)) {
            state.split = None;
        }
    }
    set_suggestions(window, Vec::new(), None);
    show_tabs(window);
    if !pending_find {
        focus_page(window);
    }
    persist_sessions();
}

fn insert_tab(window: &BrowserWindow, saved: SavedTab) -> TabId {
    let mut window = window.borrow_mut();
    let id = window.next_tab;
    window.next_tab += 1;
    let index = if saved.pinned {
        window
            .tabs
            .iter()
            .take_while(|tab| tab.saved.pinned)
            .count()
    } else {
        window.tabs.len()
    };
    window.tabs.insert(index, make_tab(id, saved));
    id
}

fn add_tab(window: &BrowserWindow, saved: SavedTab, foreground: bool) {
    let id = insert_tab(window, saved);
    if foreground {
        activate(window, id);
    } else {
        refresh(window, false);
        persist_sessions();
    }
}

fn close_tab(window: &BrowserWindow, id: TabId) {
    close_tab_with_history(window, id, true);
}

fn close_tab_with_history(window: &BrowserWindow, id: TabId, record: bool) {
    permission_actions::forget(window, id);
    let (removed, replacement_workspace, chrome) = {
        let mut state = window.borrow_mut();
        let Some(index) = state.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        state.notifications.borrow_mut().forget_tab(state.id, id);
        state.find_bar.forget(id);
        state.text_search.hits.remove(&id);
        let tab = state.tabs.remove(index);
        let workspace = tab.saved.workspace;
        if state.workspace_tabs.get(&workspace) == Some(&id) {
            state.workspace_tabs.remove(&workspace);
        }
        if record && !is_new_tab(&tab.saved.url) {
            state.closed.push_front(tab.saved.clone());
            state.closed.truncate(25);
        }
        if state.split.is_some_and(|pair| pair.contains(&id)) {
            state.split = None;
        }
        let mut replacement = None;
        if state.active == id {
            let next = state
                .tabs
                .iter()
                .skip(index)
                .chain(state.tabs.iter().take(index).rev())
                .find(|tab| tab.saved.workspace == workspace)
                .map(|tab| tab.id);
            if let Some(next) = next {
                state.active = next;
                state.workspace_tabs.insert(workspace, next);
            } else {
                replacement = Some(workspace);
            }
        }
        (tab, replacement, state.chrome.clone())
    };
    if let (Some(chrome), Some(view)) = (chrome, removed.view) {
        chrome.pages.remove_child_view(Some(&mut View::from(&view)));
    }
    if let Some(workspace) = replacement_workspace {
        add_tab(
            window,
            SavedTab {
                workspace,
                ..SavedTab::default()
            },
            true,
        );
        if let Some(chrome) = active_chrome(window) {
            chrome.address.request_focus();
        }
    } else {
        show_tabs(window);
        focus_page(window);
        persist_sessions();
    }
}

fn move_tab(window: &BrowserWindow, step: i32) {
    {
        let mut state = window.borrow_mut();
        let Some(index) = state.tabs.iter().position(|tab| tab.id == state.active) else {
            return;
        };
        let active = &state.tabs[index].saved;
        let same_group = |tab: &Tab| {
            tab.saved.workspace == active.workspace && tab.saved.pinned == active.pinned
        };
        let target = if step < 0 {
            state.tabs[..index].iter().rposition(same_group)
        } else {
            state.tabs[index + 1..]
                .iter()
                .position(same_group)
                .map(|target| index + 1 + target)
        };
        let Some(target) = target else { return };
        state.tabs.swap(index, target);
    }
    refresh(window, false);
    persist_sessions();
}

/// Puts a dragged tab at `index` among its workspace's other tabs, as the original's `tabs.move`,
/// and keeps pinned tabs first, as its `settlePinned`.
fn move_tab_to(window: &BrowserWindow, id: TabId, index: usize) {
    {
        let mut state = window.borrow_mut();
        let Some(from) = state.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let tab = state.tabs.remove(from);
        let others: Vec<usize> = state
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, other)| other.saved.workspace == tab.saved.workspace)
            .map(|(place, _)| place)
            .collect();
        let at = match others.get(index) {
            Some(&before) => before,
            None => others.last().map_or(state.tabs.len(), |&last| last + 1),
        };
        state.tabs.insert(at, tab);
        let (mut pinned, rest): (Vec<Tab>, Vec<Tab>) = std::mem::take(&mut state.tabs)
            .into_iter()
            .partition(|tab| tab.saved.pinned);
        pinned.extend(rest);
        state.tabs = pinned;
    }
    refresh(window, false);
    persist_sessions();
}

/// The original's `MIN_SIDEBAR` and `MAX_SIDEBAR`.
const SIDEBAR_WIDTHS: std::ops::RangeInclusive<i32> = 180..=480;

/// Draws the tab sidebar at the width its edge is dragged to, and saves it once let go, as the
/// original's `ResizeHandle` with `sidebarWidth`.
fn resize_sidebar(window: &BrowserWindow, width: i32, done: bool) {
    let width = width.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end());
    if let Some(chrome) = active_chrome(window) {
        chrome.resize_sidebar(width);
        if let Some(native) = window.borrow().window.clone() {
            chrome.fit_site_panel(native.size().width);
        }
    }
    if !done {
        return;
    }
    let profile = window.borrow().profile.clone();
    if let Ok(mut profile) = profile.lock() {
        if profile.data.settings.sidebar_width == width {
            return;
        }
        profile.data.settings.sidebar_width = width;
        profile.changed();
        flush(&mut profile);
    }
    refresh_profile_chrome(&profile);
}

fn toggle_pin(window: &BrowserWindow) {
    {
        let mut state = window.borrow_mut();
        let Some(index) = state.tabs.iter().position(|tab| tab.id == state.active) else {
            return;
        };
        let mut tab = state.tabs.remove(index);
        tab.saved.pinned = !tab.saved.pinned;
        let pinned = state.tabs.iter().take_while(|tab| tab.saved.pinned).count();
        state.tabs.insert(pinned, tab);
    }
    refresh(window, false);
    persist_sessions();
}

fn load_tab(window: &BrowserWindow, id: TabId, url: &str) {
    let view = {
        let mut state = window.borrow_mut();
        let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        tab.allowed_internal = is_internal(url).then(|| url.to_owned());
        tab.view.clone()
    };
    if let Some(frame) = view
        .and_then(|view| view.browser())
        .and_then(|browser| browser.main_frame())
    {
        frame.load_url(Some(&CefString::from(url)));
    }
}

/// [`load_tab`] for a page drawn again after a change. When the tab already shows that page,
/// loading it would only move to its `#part`, so it is reloaded where it is instead.
fn show_again(window: &BrowserWindow, id: TabId, url: &str) {
    let browser = {
        let state = window.borrow();
        state
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.view.clone())
            .and_then(|view| view.browser())
    };
    let showing = browser
        .as_ref()
        .and_then(|browser| browser.main_frame())
        .map(|frame| CefString::from(&frame.url()).to_string());
    let page = |address: &str| address.split('#').next().unwrap_or_default().to_owned();
    match (browser, showing) {
        (Some(browser), Some(showing)) if page(&showing) == page(url) => {
            if let Some(tab) = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == id) {
                tab.allowed_internal = is_internal(&showing).then_some(showing);
            }
            browser.reload();
        }
        _ => load_tab(window, id, url),
    }
}

fn navigate(window: &BrowserWindow, url: &str) {
    if !openable(url) {
        return;
    }
    let id = active_id(window);
    set_suggestions(window, Vec::new(), None);
    load_tab(window, id, url);
    focus_page(window);
}

fn navigate_input(window: &BrowserWindow, id: TabId, raw: &str) {
    if scterra::navigation::is_javascript_address(raw) {
        let web_tab = {
            let state = window.borrow();
            state
                .tabs
                .iter()
                .find(|tab| tab.id == id && is_web(&tab.saved.url))
                .and_then(|tab| tab.view.clone())
        };
        if let Some(frame) = web_tab
            .and_then(|view| view.browser())
            .and_then(|browser| browser.main_frame())
        {
            let script = scterra::navigation::javascript_code(raw);
            frame.execute_java_script(Some(&CefString::from(script.as_ref())), None, 0);
            set_suggestions(window, Vec::new(), None);
            refresh(window, true);
            focus_page(window);
        }
        return;
    }
    let profile = window.borrow().profile.clone();
    let Some((template, strip)) = profile.lock().ok().map(|profile| {
        (
            profile.data.settings.search_template.clone(),
            profile.data.settings.strip_tracking,
        )
    }) else {
        return;
    };
    let mut url = resolve(raw, &template);
    if strip {
        url = clean_address(&url);
    }
    if openable(&url) {
        set_suggestions(window, Vec::new(), None);
        load_tab(window, id, &url);
        focus_page(window);
    }
}

fn set_suggestions(window: &BrowserWindow, suggestions: Vec<Suggestion>, selection: Option<usize>) {
    let (id, chrome) = {
        let mut state = window.borrow_mut();
        state.suggestions = suggestions.clone();
        state.selection = selection;
        (state.id, state.chrome.clone())
    };
    if let Some(chrome) = chrome {
        chrome.suggestions(id, &suggestions, selection);
    }
}

fn suggest(window: &BrowserWindow, input: &str, complete: bool) {
    find_actions::search_changed(window, input);
    let (scope, query) = omnibox::scope_from_input(input)
        .map_or((None, input), |(scope, query)| (Some(scope), query));
    let needle = query.trim().to_lowercase();
    let (rows, autofill) = {
        let state = window.borrow();
        let Ok(profile) = state.profile.lock() else {
            return;
        };
        let mut history = profile
            .data
            .history
            .iter()
            .filter(|visit| {
                !needle.is_empty()
                    && (visit.url.to_lowercase().contains(&needle)
                        || visit.title.to_lowercase().contains(&needle))
            })
            .collect::<Vec<_>>();
        let mut autofill_visits = history.clone();
        autofill_visits.sort_by_key(|visit| std::cmp::Reverse((visit.count, visit.last_ms)));
        history.truncate(100);
        let tabs = state
            .tabs
            .iter()
            .map(|tab| OpenTab {
                id: tab.id,
                url: &tab.saved.url,
                title: &tab.saved.title,
            })
            .collect::<Vec<_>>();
        let template = profile.data.settings.search_template.as_str();
        let name = SEARCH_ENGINES
            .iter()
            .find(|(_, url)| *url == template)
            .map_or("the web", |(name, _)| *name);
        let keywords = scterra::navigation::default_search_keywords();
        let autofill = if complete && scope.is_none() && profile.data.settings.address_autofill {
            let urls = profile
                .data
                .bookmarks
                .iter()
                .map(|item| item.url.as_str())
                .chain(autofill_visits.iter().map(|item| item.url.as_str()))
                .chain(tabs.iter().map(|tab| tab.url));
            omnibox::inline_autofill(input, urls)
        } else {
            None
        };
        let mut rows = omnibox::build_suggestions(
            query,
            &Options {
                history: &history,
                bookmarks: &profile.data.bookmarks,
                tabs: &tabs,
                active_tab: Some(state.active),
                engine: (name, template),
                scope,
                keywords: &keywords,
                autofill: autofill.as_ref(),
                ..Options::default()
            },
        )
        .into_iter()
        .filter_map(|row| {
            let action = match row.action {
                Action::Navigate(address) => {
                    if scterra::navigation::is_javascript_address(&address) {
                        Command::AddressEnter(address, false)
                    } else {
                        Command::Go(address)
                    }
                }
                Action::SwitchTab(tab) => Command::Activate(tab),
                Action::Copy(answer) => Command::CopyCalculation(answer),
                Action::Scope(scope) => Command::FillAddress(format!("@{} ", scope.keyword())),
                Action::Fill(text) => Command::FillAddress(text),
                Action::Ask(_) | Action::AskPage(_) => return None,
            };
            Some(Suggestion {
                label: row.title,
                detail: row.detail.unwrap_or_default(),
                action,
            })
        })
        .collect::<Vec<_>>();
        if scope == Some(omnibox::Scope::Tabs) && !state.text_search.collecting() {
            let mut tabs = state.tabs.iter().collect::<Vec<_>>();
            tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
            for tab in tabs {
                let Some(hit) = state.text_search.hits.get(&tab.id) else {
                    continue;
                };
                if rows.len() >= omnibox::MAX_SUGGESTIONS {
                    break;
                }
                let unit = if hit.count == 1 { "match" } else { "matches" };
                rows.push(Suggestion {
                    label: format!("{} · {} {unit}", tab.saved.title, hit.count),
                    detail: format!("{}{}{}", hit.before, hit.matched, hit.after),
                    action: Command::FindInTab(tab.id, query.trim().into()),
                });
            }
        }
        (rows, autofill)
    };
    if let Some(fill) = &autofill
        && let Some(chrome) = active_chrome(window)
        && chrome.address.has_focus() != 0
    {
        chrome
            .address
            .set_text(Some(&CefString::from(fill.text.as_str())));
        chrome.address.select_range(Some(&Range {
            from: input.encode_utf16().count() as u32,
            to: fill.text.encode_utf16().count() as u32,
        }));
    }
    window.borrow_mut().autofill = autofill;
    set_suggestions(window, rows, None);
}

fn has_autofill(id: WindowId) -> bool {
    state(id).is_some_and(|window| window.borrow().autofill.is_some())
}

fn keyword_fill(window: WindowId, input: &str) -> Option<String> {
    state(window)?;
    let keywords = scterra::navigation::default_search_keywords();
    let keyword = scterra::navigation::keyword_named(input, &keywords)?;
    Some(format!("{} ", keyword.keyword))
}

fn split(window: &BrowserWindow) {
    let removed = window.borrow_mut().split.take().is_some();
    if !removed {
        let active = active_id(window);
        let workspace = active_workspace(window);
        let other = window
            .borrow()
            .tabs
            .iter()
            .find(|tab| tab.id != active && tab.saved.workspace == workspace)
            .map(|tab| tab.id);
        let other = other.unwrap_or_else(|| {
            add_tab(
                window,
                SavedTab {
                    workspace,
                    ..SavedTab::default()
                },
                false,
            );
            window.borrow().tabs.last().expect("tab added").id
        });
        window.borrow_mut().split = Some([active, other]);
    }
    show_tabs(window);
    persist_sessions();
}

fn new_window(window: &BrowserWindow, private: bool) {
    let (source, current_context, current_private) = {
        let window = window.borrow();
        (
            window.profile.clone(),
            window.context.clone(),
            window.private,
        )
    };
    if current_private && !private {
        let regular = APP.with(|app| app.borrow().as_ref().map(|app| app.profile.clone()));
        if let (Some(profile), Some(context)) = (regular, request_context_get_global_context()) {
            create_window(context, profile, Session::default());
        }
    } else if private {
        let Some(profile) = source
            .lock()
            .ok()
            .map(|profile| Arc::new(Mutex::new(Profile::private(&profile.data))))
        else {
            return;
        };
        if let Some(context) =
            request_context_create_context(Some(&RequestContextSettings::default()), None)
            && pages::install(&context, profile.clone())
        {
            create_window(context, profile, Session::default());
        }
    } else {
        create_window(current_context, source, Session::default());
    }
    persist_sessions();
}

fn close_window(window: &BrowserWindow) {
    let native = window.borrow().window.clone();
    if let Some(native) = native {
        native.close();
    }
}

fn toggle_setting(window: &BrowserWindow, setting: &str) {
    let profile = window.borrow().profile.clone();
    if let Ok(mut profile) = profile.lock() {
        let settings = &mut profile.data.settings;
        match setting {
            "vertical-tabs" => settings.vertical_tabs = !settings.vertical_tabs,
            "sidebar-collapsed" => settings.sidebar_collapsed = !settings.sidebar_collapsed,
            "bookmarks-bar" => settings.bookmarks_bar = !settings.bookmarks_bar,
            "restore-session" => settings.restore_session = !settings.restore_session,
            "crash-reports" => settings.crash_reports = !settings.crash_reports,
            "usage-stats" => settings.usage_stats = !settings.usage_stats,
            "strip-tracking" => settings.strip_tracking = !settings.strip_tracking,
            "https-only" => settings.privacy.https_only = !settings.privacy.https_only,
            "privacy-signal" => settings.global_privacy_control = !settings.global_privacy_control,
            "address-autofill" => settings.address_autofill = !settings.address_autofill,
            _ => return,
        }
        profile.changed();
        flush(&mut profile);
    }
    refresh_profile_chrome(&profile);
}

fn profile_windows(profile: &SharedProfile) -> Vec<BrowserWindow> {
    APP.with(|state| {
        let state = state.borrow();
        let Some(app) = state.as_ref() else {
            return Vec::new();
        };
        app.windows
            .values()
            .filter(|window| Arc::ptr_eq(&window.borrow().profile, profile))
            .cloned()
            .collect()
    })
}

fn refresh_profile_chrome(profile: &SharedProfile) {
    for window in profile_windows(profile) {
        site_notifications::sync(&window);
        shortcut_actions::install(&window);
        refresh_theme(&window);
        refresh(&window, false);
        refresh_bookmarks(&window);
        sidebar_sites::refresh(&window);
    }
}

fn remove_workspace(window: &BrowserWindow, id: u64) {
    let profile = window.borrow().profile.clone();
    if !profile
        .lock()
        .is_ok_and(|mut profile| profile.remove_workspace(id))
    {
        return;
    }

    let windows = profile_windows(&profile);
    let mut switch = Vec::new();
    for window in &windows {
        if let Some(chrome) = active_chrome(window)
            && chrome.workspace_editor() == Some(vertical_tabs::WorkspaceEditor::Existing(id))
        {
            chrome.set_workspace_editor(None);
        }

        if active_workspace(window) == id {
            let personal = workspace_tab(&window.borrow(), 0);
            let personal = personal.unwrap_or_else(|| insert_tab(window, SavedTab::default()));
            switch.push((window.clone(), personal));
        }
        let mut state = window.borrow_mut();
        state.workspace_tabs.remove(&id);
        for tab in &mut state.tabs {
            if tab.saved.workspace == id {
                tab.saved.workspace = 0;
            }
        }
        for tab in &mut state.closed {
            if tab.workspace == id {
                tab.workspace = 0;
            }
        }
    }

    for (window, tab) in switch {
        activate(&window, tab);
    }
    persist_sessions();
    refresh_profile_chrome(&profile);
}

fn change_internal(window: &BrowserWindow, id: TabId, route: &Url) {
    let section = route.host_str().unwrap_or_default();
    if section == "newtab" && route.path() == "/search" {
        navigate_input(window, id, &pages::parameter(route, "q"));
        return;
    }
    if route.path() != "/change" {
        return;
    }
    if section == "error" {
        let address = pages::parameter(route, "continue");
        let current = window
            .borrow()
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| tab.saved.url.clone());
        if let Some(error) = current.and_then(|url| Url::parse(&url).ok())
            && error.host_str() == Some("error")
            && pages::parameter(&error, "http") == address
            && scterra::privacy::https_upgrade(&address).as_deref()
                == Some(pages::parameter(&error, "url").as_str())
        {
            window.borrow_mut().privacy.allow_http(&address);
            load_tab(window, id, &address);
        }
        return;
    }
    if section == "clear-data" {
        clear_data::apply(window, id, route);
        return;
    }
    if section == "permissions" {
        permission_actions::revoke(window, id, route);
        return;
    }
    if section == "site-appearance" {
        site_appearance::change(window, id, route);
        return;
    }
    if section == "reading" {
        if let Some(action) = reading_page::parse_action(route) {
            let profile = window.borrow().profile.clone();
            let mut address = None;
            if let Ok(mut profile) = profile.lock()
                && !profile.is_private()
            {
                let list = &mut profile.data.library.reading;
                let now = scterra::profile::now_ms() as i64;
                let changed = match action.kind {
                    reading_page::ReadingActionKind::Open => {
                        address = list
                            .get(&action.id, false)
                            .filter(|item| {
                                scterra::reading_library::eligible_reading_url(&item.url)
                            })
                            .map(|item| item.url.clone());
                        address.is_some() && list.set_read(&action.id, true, now, false)
                    }
                    reading_page::ReadingActionKind::MarkRead => {
                        list.set_read(&action.id, true, now, false)
                    }
                    reading_page::ReadingActionKind::MarkUnread => {
                        list.set_read(&action.id, false, now, false)
                    }
                    reading_page::ReadingActionKind::Remove => list.remove(&action.id, false),
                };
                if changed {
                    profile.changed();
                    flush(&mut profile);
                }
            }
            load_tab(
                window,
                id,
                address
                    .as_deref()
                    .unwrap_or(reading_page::view_url(action.filter)),
            );
        }
        return;
    }
    if section == "bookmarks" {
        bookmark_actions::change(window, id, route);
        return;
    }
    if section == "downloads" {
        let action = pages::parameter(route, "action");
        let mut back = "sc://downloads/".to_owned();
        if action == "clear" {
            downloads::clear_finished(window);
        } else if let Ok(download) = pages::parameter(route, "id").parse() {
            if action == "rename" {
                if let Err(problem) =
                    downloads::rename(window, download, &pages::parameter(route, "name"))
                {
                    back = pages::make_url(
                        "sc://downloads/",
                        &[("rename", &download.to_string()), ("error", &problem)],
                    );
                }
            } else {
                downloads::action(window, download, &action);
            }
        }
        load_tab(window, id, &back);
        return;
    }
    if section == "qr" {
        qr_actions::copy(window, id);
        return;
    }
    if section == "archive" {
        tab_utility_actions::archive_action(window, id, route);
        return;
    }
    let profile = window.borrow().profile.clone();
    if section == "reports" {
        if pages::parameter(route, "clear") == "1"
            && let Ok(mut profile) = profile.lock()
            && let Err(error) = scterra::reports::runtime::clear(&mut profile)
        {
            eprintln!("Could not clear diagnostic log: {error}");
        }
        load_tab(window, id, "sc://reports/");
        return;
    }
    if section == "settings" {
        let source = pages::parameter(route, "import");
        if !source.is_empty() {
            if profile.lock().is_ok_and(|profile| !profile.is_private()) {
                let window_id = window.borrow().id;
                bookmark_actions::import_source(window_id, id, source);
            }
            return;
        }
        settings_change(window, id, route);
        return;
    }
    if section != "history" {
        return;
    }
    if let Ok(mut profile) = profile.lock() {
        let address = pages::parameter(route, "remove");
        if pages::parameter(route, "clear") == "1" {
            profile.data.history.clear();
        } else {
            profile.data.history.retain(|visit| visit.url != address);
        }
        profile.changed();
        flush(&mut profile);
    }
    refresh_profile_chrome(&profile);
    // History goes back to the search the action was taken from.
    let back = scterra::internal_pages::history::page_url(&pages::parameter(route, "q"));
    load_tab(window, id, &back);
}

/// A change from sc://settings: one setting set or put back, or a whole page of them put back,
/// then the page again where it was.
fn settings_change(window: &BrowserWindow, id: TabId, route: &Url) {
    use scterra::internal_pages::{SETTINGS_GROUPS, settings};
    let profile = window.borrow().profile.clone();
    let key = pages::parameter(route, "set");
    let reset = pages::parameter(route, "reset");
    let group = pages::parameter(route, "reset-group");
    let startup_add = pages::parameter(route, "startup-add");
    let startup_remove = pages::parameter(route, "startup-remove");
    // Page tweaks: a site typed to write CSS for, CSS saved for one, or its hidden parts shown.
    let css_add = pages::parameter(route, "css-add");
    let css_site = scterra::site_tweaks::typed_site(&pages::parameter(route, "css-site"));
    let css_show = scterra::site_tweaks::typed_site(&pages::parameter(route, "css-show"));
    // "Use open tabs": the web pages open in this window, in their order.
    let open_tabs = (pages::parameter(route, "startup-open-tabs") == "1").then(|| {
        window
            .borrow()
            .tabs
            .iter()
            .map(|tab| tab.saved.url.clone())
            .filter(|url| scterra::settings::is_web_address(url))
            .collect::<Vec<_>>()
    });
    let Ok(mut locked) = profile.lock() else {
        return;
    };
    let values = &mut locked.data.settings;
    let browsing = format!("{}#browsing", settings::PAGE);
    let appearance = format!("{}#appearance", settings::PAGE);
    let tweaked = css_site.clone().or_else(|| css_show.clone());
    // A page not kept goes back with what was typed and why, as the original's warnings.
    let refused = |problem: &str, draft: &str| {
        pages::make_url(settings::PAGE, &[("problem", problem), ("draft", draft)]) + "#browsing"
    };
    let shortcut = pages::parameter(route, "shortcut");
    let (changed, back) = if !shortcut.is_empty() {
        let keys = match pages::parameter(route, "operation").as_str() {
            "reset" => None,
            "disable" => Some(Vec::new()),
            "set" => Some(vec![pages::parameter(route, "value")]),
            _ => {
                drop(locked);
                return;
            }
        };
        match scterra::tab_tools::shortcuts::edit_override(
            &mut values.shortcut_overrides,
            &shortcut,
            keys,
        ) {
            Ok(changed) => (changed, format!("{}#keyboard", settings::PAGE)),
            Err(problem) => (
                false,
                pages::make_url(settings::PAGE, &[("shortcut-error", &problem)]) + "#keyboard",
            ),
        }
    } else if key == "home-page" {
        let typed = pages::parameter(route, "value");
        if settings::set(values, &key, &typed) {
            (true, browsing)
        } else {
            (false, refused("home-page", &typed))
        }
    } else if !key.is_empty() {
        (
            settings::set(values, &key, &pages::parameter(route, "value")),
            settings::page_for(&key),
        )
    } else if !startup_add.is_empty() {
        match settings::add_startup_page(values, &startup_add) {
            Ok(()) => (true, browsing),
            Err(problem) if problem == settings::ALREADY_LISTED => {
                (false, refused("startup-listed", &startup_add))
            }
            Err(_) => (false, refused("startup-address", &startup_add)),
        }
    } else if !css_add.is_empty() {
        match scterra::site_tweaks::typed_site(&css_add) {
            Some(site) => (false, settings::css_editor_url(&site)),
            None => (
                false,
                pages::make_url(
                    settings::PAGE,
                    &[("problem", "css-site"), ("draft", &css_add)],
                ) + "#appearance",
            ),
        }
    } else if let Some(site) = css_site.as_deref() {
        (
            settings::save_site_css(values, site, &pages::parameter(route, "css")),
            appearance.clone(),
        )
    } else if let Some(site) = css_show.as_deref() {
        let shown = values.site_appearance.hidden_count(site) > 0;
        values.site_appearance.show_all(site);
        (shown, appearance.clone())
    } else if !startup_remove.is_empty() {
        (
            settings::remove_startup_page(values, &startup_remove),
            browsing,
        )
    } else if let Some(open_tabs) = open_tabs {
        (settings::add_open_tabs(values, &open_tabs), browsing)
    } else if !reset.is_empty() {
        (settings::reset(values, &reset), settings::page_for(&reset))
    } else if SETTINGS_GROUPS.iter().any(|known| known.0 == group) {
        (
            settings::reset_group(values, &group) > 0,
            format!("{}#{group}", settings::PAGE),
        )
    } else {
        (false, settings::PAGE.to_owned())
    };
    if changed {
        locked.changed();
        flush(&mut locked);
    }
    let tweaks = locked.data.settings.site_appearance.clone();
    drop(locked);
    if changed {
        refresh_profile_chrome(&profile);
        if let Some(site) = tweaked {
            site_appearance::update_tabs(&profile, &site, &tweaks);
        }
    }
    show_again(window, id, &back);
}

fn dispatch(id: WindowId, command: Command) {
    let Some(window) = state(id) else { return };
    match command {
        Command::None => {}
        Command::SidebarSites(action) => sidebar_sites::run(&window, action),
        Command::CollapseSidebar => toggle_setting(&window, "sidebar-collapsed"),
        Command::SearchTabs => dispatch(id, Command::FillAddress("@tabs ".into())),
        Command::EditWorkspace(target) => {
            if let Some(chrome) = active_chrome(&window) {
                chrome.set_workspace_editor(target);
            }
            refresh(&window, false);
        }
        Command::CreateWorkspace(name) => {
            let profile = window.borrow().profile.clone();
            let created = profile.lock().ok().and_then(|mut profile| {
                let id = profile.create_workspace(&name)?;
                flush(&mut profile);
                Some(id)
            });
            if let Some(created) = created {
                if let Some(chrome) = active_chrome(&window) {
                    chrome.set_workspace_editor(None);
                }
                switch_workspace(&window, created);
                refresh_profile_chrome(&profile);
            } else if let Some(chrome) = active_chrome(&window) {
                chrome.show_workspace_name_error();
                refresh(&window, false);
            }
        }
        Command::RenameWorkspace(id, name) => {
            let profile = window.borrow().profile.clone();
            let renamed = profile.lock().is_ok_and(|mut profile| {
                if !profile.rename_workspace(id, &name) {
                    return false;
                }
                flush(&mut profile);
                true
            });
            if let Some(chrome) = active_chrome(&window) {
                if renamed {
                    chrome.set_workspace_editor(None);
                } else {
                    chrome.show_workspace_name_error();
                }
            }
            refresh_profile_chrome(&profile);
        }
        Command::RemoveWorkspace(id) => remove_workspace(&window, id),
        Command::SwitchWorkspace(workspace) => switch_workspace(&window, workspace),
        Command::WorkspaceByIndex(index) => {
            let profile = window.borrow().profile.clone();
            let id = profile.lock().ok().and_then(|profile| {
                profile
                    .data
                    .workspaces
                    .get(index)
                    .map(|workspace| workspace.id)
            });
            if let Some(id) = id {
                switch_workspace(&window, id);
            }
        }
        Command::NewTab => {
            let workspace = active_workspace(&window);
            add_tab(
                &window,
                SavedTab {
                    workspace,
                    ..SavedTab::default()
                },
                true,
            );
            dispatch(id, Command::FocusAddress);
        }
        Command::CloseTab(tab) => close_tab(&window, tab.unwrap_or_else(|| active_id(&window))),
        Command::TabUtility(action) => tab_utility_actions::run(&window, action),
        Command::Activate(tab) => activate(&window, tab),
        Command::Reopen => {
            let saved = window.borrow_mut().closed.pop_front();
            if let Some(saved) = saved {
                add_tab(&window, saved, true);
            }
        }
        Command::EndRecentCycle => window.borrow_mut().recent_cycle.end(),
        Command::NextTab(step) => {
            let workspace = active_workspace(&window);
            let recent_order = window
                .borrow()
                .profile
                .lock()
                .is_ok_and(|profile| profile.data.settings.recent_tab_order);
            let mut cycle = std::mem::take(&mut window.borrow_mut().recent_cycle);
            let candidate = {
                let state = window.borrow();
                let mut local = state
                    .tabs
                    .iter()
                    .filter(|tab| tab.saved.workspace == workspace)
                    .collect::<Vec<_>>();
                if recent_order {
                    local.sort_by_key(|tab| {
                        (
                            tab.id != state.active,
                            std::cmp::Reverse(tab.last_active_at),
                        )
                    });
                    cycle.step(
                        &local.iter().map(|tab| tab.id).collect::<Vec<_>>(),
                        state.active,
                        step,
                    )
                } else {
                    local
                        .iter()
                        .position(|tab| tab.id == state.active)
                        .map(|index| {
                            local[(index as i32 + step).rem_euclid(local.len() as i32) as usize].id
                        })
                }
            };
            if let Some(candidate) = candidate {
                activate(&window, candidate);
            }
            if recent_order {
                window.borrow_mut().recent_cycle = cycle;
            }
        }
        Command::NumberTab(index) => {
            let workspace = active_workspace(&window);
            let candidate = {
                let state = window.borrow();
                let mut local = state
                    .tabs
                    .iter()
                    .filter(|tab| tab.saved.workspace == workspace);
                if index == usize::MAX {
                    local.next_back().map(|tab| tab.id)
                } else {
                    local.nth(index).map(|tab| tab.id)
                }
            };
            if let Some(candidate) = candidate {
                activate(&window, candidate);
            }
        }
        Command::MoveTab(step) => move_tab(&window, step),
        Command::MoveTabTo(tab, index) => move_tab_to(&window, tab, index),
        Command::SidebarWidth(width, done) => resize_sidebar(&window, width, done),
        Command::Home => {
            let home = window
                .borrow()
                .profile
                .lock()
                .map(|profile| profile.data.settings.home_page.clone())
                .unwrap_or_default();
            navigate(&window, if home.is_empty() { NEW_TAB } else { &home });
        }
        Command::Go(url) => {
            let clean = window
                .borrow()
                .profile
                .lock()
                .is_ok_and(|profile| profile.data.settings.strip_tracking);
            let url = if clean { clean_address(&url) } else { url };
            navigate(&window, &url);
        }
        Command::OpenLink(url, foreground) => {
            if is_web(&url) || url == "about:blank" {
                add_tab(
                    &window,
                    SavedTab {
                        url,
                        workspace: active_workspace(&window),
                        ..SavedTab::default()
                    },
                    foreground,
                );
            }
        }
        Command::InternalAction(tab, route) => change_internal(&window, tab, &route),
        Command::RedirectTab(tab, address) => load_tab(&window, tab, &address),
        Command::TabError(tab_id, url, reason) => {
            let render = {
                let mut state = window.borrow_mut();
                state
                    .tabs
                    .iter_mut()
                    .find(|tab| tab.id == tab_id)
                    .is_some_and(|tab| {
                        let render = !tab.failed && !is_internal(&url);
                        tab.failed = true;
                        render
                    })
            };
            if render {
                let state = window.borrow();
                let error = error_page(&url, &reason, state.privacy.upgraded_from(&url));
                drop(state);
                load_tab(&window, tab_id, &error);
            }
        }
        Command::Page(url) => navigate(&window, url),
        Command::AddressEnter(raw, complete) => {
            let autofill = window.borrow_mut().autofill.take();
            let completed = complete.then(|| omnibox::complete_domain(&raw)).flatten();
            let selected = {
                let state = window.borrow();
                state
                    .selection
                    .and_then(|index| state.suggestions.get(index))
                    .map(|row| row.action.clone())
            };
            if let Some(address) = completed {
                navigate(&window, &address);
            } else if let Some(selected) = selected {
                set_suggestions(&window, Vec::new(), None);
                dispatch(id, selected);
            } else if let Some(autofill) = autofill.filter(|fill| fill.text == raw) {
                navigate(&window, &autofill.url);
            } else if omnibox::scope_from_input(&raw).is_some() || raw.starts_with('@') {
                let suggested = window
                    .borrow()
                    .suggestions
                    .first()
                    .map(|row| row.action.clone());
                if let Some(action) = suggested {
                    set_suggestions(&window, Vec::new(), None);
                    dispatch(id, action);
                }
            } else {
                navigate_input(&window, active_id(&window), &raw);
            }
        }
        Command::CopyCalculation(answer) => {
            if let Some(chrome) = active_chrome(&window) {
                let before = chrome.address.text();
                chrome.address.request_focus();
                chrome
                    .address
                    .set_text(Some(&CefString::from(answer.as_str())));
                chrome.address.select_all(0);
                chrome.address.execute_command(TextFieldCommands::COPY);
                chrome.address.set_text(Some(&CefString::from(&before)));
                set_suggestions(&window, Vec::new(), None);
            }
        }
        Command::FillAddress(text) => {
            if let Some(chrome) = active_chrome(&window) {
                chrome
                    .address
                    .set_text(Some(&CefString::from(text.as_str())));
                let end = text.encode_utf16().count() as u32;
                chrome
                    .address
                    .select_range(Some(&Range { from: end, to: end }));
                chrome.address.request_focus();
                suggest(&window, &text, false);
            }
        }
        Command::AcceptAutofill => {
            let autofill = window.borrow_mut().autofill.take();
            if let Some(autofill) = autofill {
                dispatch(id, Command::FillAddress(autofill.text));
            }
        }
        Command::FocusAddress => {
            if let Some(chrome) = active_chrome(&window) {
                chrome.address.request_focus();
                chrome.address.select_all(0);
            }
        }
        Command::CancelAddressEdit => {
            window.borrow_mut().autofill.take();
            set_suggestions(&window, Vec::new(), None);
            refresh(&window, true);
            focus_page(&window);
        }
        Command::Suggest(query, complete) => suggest(&window, &query, complete),
        Command::SuggestStep(step) => {
            let (entries, selection) = {
                let state = window.borrow();
                let count = state.suggestions.len() as i32;
                if count == 0 {
                    return;
                }
                let selection = state
                    .selection
                    .map_or(if step < 0 { 0 } else { -1 }, |index| index as i32);
                (
                    state.suggestions.clone(),
                    Some((selection + step).rem_euclid(count) as usize),
                )
            };
            set_suggestions(&window, entries, selection);
        }
        Command::HideSuggestions => {
            window.borrow_mut().autofill.take();
            set_suggestions(&window, Vec::new(), None);
        }
        Command::Back => {
            if let Some(browser) = browser(&window) {
                browser.go_back();
            }
        }
        Command::Forward => {
            if let Some(browser) = browser(&window) {
                browser.go_forward();
            }
        }
        Command::Reload(force) => {
            if let Some(browser) = browser(&window) {
                if force {
                    browser.reload_ignore_cache();
                } else if browser.is_loading() != 0 {
                    browser.stop_load();
                } else {
                    let address = active_saved(&window).url;
                    let error_page = Url::parse(&address)
                        .ok()
                        .filter(|url| url.scheme() == "sc" && url.host_str() == Some("error"));
                    if let Some(error_page) = error_page {
                        navigate(&window, &pages::parameter(&error_page, "url"));
                    } else {
                        browser.reload();
                    }
                }
            }
        }
        Command::NewWindow(private) => new_window(&window, private),
        Command::CloseWindow => close_window(&window),
        Command::Minimize => {
            let native = window.borrow().window.clone();
            if let Some(native) = native {
                native.minimize();
            }
        }
        Command::Maximize => {
            let native = window.borrow().window.clone();
            if let Some(native) = native {
                if native.is_maximized() == 0 {
                    native.maximize();
                } else {
                    native.restore();
                }
            }
        }
        Command::Quit => {
            flush_sessions();
            let windows = APP.with(|state| {
                let mut state = state.borrow_mut();
                let app = state.as_mut().expect("application");
                app.quitting = true;
                app.windows.values().cloned().collect::<Vec<_>>()
            });
            for window in windows {
                close_window(&window);
            }
        }
        Command::Fullscreen => {
            let native = window.borrow().window.clone();
            if let Some(native) = native {
                let enter = native.is_fullscreen() == 0;
                native.set_fullscreen(i32::from(enter));
                if let Some(chrome) = active_chrome(&window) {
                    chrome.show_toolbar(!enter);
                }
            }
        }
        Command::RefreshPermissions => permission_actions::refresh(&window),
        Command::PermissionAnswer(id, allowed) => permission_actions::answer(&window, id, allowed),
        Command::StartFind => find_actions::show(&window, false),
        Command::FindInTab(tab, query) => find_actions::open_in_tab(&window, tab, query),
        Command::TabTextResult(reply) => find_actions::text_reply(&window, reply),
        Command::FindMatchCase => {
            let (enabled, query) = {
                let mut state = window.borrow_mut();
                state.find_bar.match_case = !state.find_bar.match_case;
                (state.find_bar.match_case, state.find_bar.text.clone())
            };
            if let Some(chrome) = active_chrome(&window) {
                chrome.set_match_case(enabled);
                chrome.find.request_focus();
            }
            find_actions::query(&window, &query, true, false);
        }
        Command::Find(query) => find_actions::query(&window, &query, true, false),
        Command::FindNext(forward) => {
            let query = active_chrome(&window).map_or_else(String::new, |chrome| {
                CefString::from(&chrome.find.text()).to_string()
            });
            find_actions::query(&window, &query, forward, true);
        }
        Command::CloseFind => find_actions::close(&window),
        Command::Zoom(step) => {
            if let Some(host) = browser(&window).and_then(|browser| browser.host()) {
                let level = step.map_or(0.0, |step| (host.zoom_level() + step).clamp(-5.0, 5.0));
                host.set_zoom_level(level);
                let mut state = window.borrow_mut();
                let id = state.active;
                if let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.saved.zoom = level;
                }
                drop(state);
                persist_sessions();
            }
        }
        Command::Notifications(action) => site_notifications::act(&window, action),
        Command::BookmarkAllTabs => bookmark_actions::bookmark_all_tabs(&window),
        Command::Bookmark => {
            let saved = active_saved(&window);
            let profile = window.borrow().profile.clone();
            if let Ok(mut profile) = profile.lock() {
                profile.toggle_bookmark(&saved.url, &saved.title);
                flush(&mut profile);
            }
            refresh_profile_chrome(&profile);
        }
        Command::SaveToReadingList => {
            let saved = active_saved(&window);
            let profile = window.borrow().profile.clone();
            let mut added = false;
            if let Ok(mut profile) = profile.lock()
                && !profile.is_private()
            {
                added = profile
                    .data
                    .library
                    .reading
                    .add(
                        &saved.url,
                        &saved.title,
                        scterra::profile::now_ms() as i64,
                        false,
                    )
                    .is_some();
                if added {
                    profile.changed();
                    flush(&mut profile);
                }
            }
            if added {
                navigate(&window, "sc://reading/");
            }
        }
        Command::BookmarksBar => toggle_setting(&window, "bookmarks-bar"),
        Command::BookmarkFolder(id) => bookmark_actions::show_folder_menu(&window, Some(id), 0),
        Command::BookmarkOverflow(skip) => bookmark_actions::show_folder_menu(&window, None, skip),
        Command::Pin => toggle_pin(&window),
        Command::Mute => {
            if let Some(host) = browser(&window).and_then(|browser| browser.host()) {
                host.set_audio_muted(i32::from(host.is_audio_muted() == 0));
            }
        }
        Command::Split => split(&window),
        Command::SplitSwap => {
            let swapped = {
                let mut state = window.borrow_mut();
                state.split = state.split.map(|[left, right]| [right, left]);
                state.split.is_some()
            };
            if swapped {
                show_tabs(&window);
                persist_sessions();
            }
        }
        Command::SplitKeep(id) => {
            let kept = window.borrow().split.is_some_and(|pair| pair.contains(&id));
            if kept {
                window.borrow_mut().split = None;
                activate(&window, id);
            }
        }
        Command::SplitLink => {
            let changed = {
                let mut state = window.borrow_mut();
                state.split_linked = state.split.is_some() && !state.split_linked;
                state.split.is_some()
            };
            if changed {
                refresh(&window, false);
            }
        }
        Command::SplitRatio(ratio, done) => {
            window.borrow_mut().split_ratio = clamp_split_ratio(ratio);
            arrange_pages(&window);
            if done {
                refresh(&window, false);
            }
        }
        Command::OpenLinked(id, url) => load_tab(&window, id, &url),
        Command::Menu => show_menu(&window),
        Command::DevTools => {
            if let Some(host) = browser(&window).and_then(|browser| browser.host()) {
                if host.has_dev_tools() != 0 {
                    host.close_dev_tools();
                } else {
                    host.show_dev_tools(None, Some(&mut client::ToolsClient::new()), None, None);
                }
            }
        }
        Command::ImportBookmarks(tab, source, data) => {
            bookmark_actions::import_result(id, tab, source, data)
        }
        Command::ExportBookmarks(tab, path) => bookmark_actions::export_file(&window, tab, &path),
        Command::OpenFile => file_actions::open(&window),
        Command::SaveHtml => file_actions::save_html(&window),
        Command::SaveMhtml => file_actions::save_mhtml(&window),
        Command::Screenshot => file_actions::screenshot(&window),
        Command::PickElement => element_picker::start(&window, element_picker::Purpose::Hide),
        Command::WatchElement => element_picker::start(&window, element_picker::Purpose::Watch),
        Command::PickedElement(purpose, tab, epoch, address, selector) => match purpose {
            element_picker::Purpose::Hide => {
                site_appearance::picked(&window, tab, epoch, &address, &selector)
            }
            element_picker::Purpose::Watch => {
                element_picker::picked_watch(&window, tab, epoch, &address, &selector)
            }
        },
        Command::ToggleReader => reader_actions::toggle(&window),
        Command::TranslateMenu => {}
        Command::Translate(language) => assistant_actions::translate(&window, language),
        Command::ReaderArticle(tab, article) => reader_actions::show(&window, tab, article),
        Command::ShareQr => qr_actions::open(&window),
        Command::PrintDialog(action) => print_dialog::run(&window, action),
        Command::Print => {
            if let Some(host) = browser(&window).and_then(|browser| browser.host()) {
                host.print();
            }
        }
        Command::ViewSource => {
            let url = active_saved(&window).url;
            if is_web(&url) {
                add_tab(
                    &window,
                    SavedTab {
                        url: format!("view-source:{url}"),
                        workspace: active_workspace(&window),
                        ..SavedTab::default()
                    },
                    true,
                );
            }
        }
    }
}

const MENU: &[(&str, Command)] = &[
    ("New window", Command::NewWindow(false)),
    ("New private window", Command::NewWindow(true)),
    ("Reopen closed tab", Command::Reopen),
    ("Pin or unpin tab", Command::Pin),
    ("Mute or unmute tab", Command::Mute),
    ("Move tab earlier", Command::MoveTab(-1)),
    ("Move tab later", Command::MoveTab(1)),
    ("Split view", Command::Split),
    ("Find in page", Command::StartFind),
    (
        "Add this page to the sidebar",
        Command::SidebarSites(sidebar_sites::Action::AddCurrent),
    ),
    ("History", Command::Page("sc://history/")),
    ("Archived tabs", Command::Page("sc://archive/")),
    ("Bookmarks", Command::Page("sc://bookmarks/")),
    ("Reading list", Command::Page("sc://reading/")),
    ("Add to reading list", Command::SaveToReadingList),
    ("Downloads", Command::Page("sc://downloads/")),
    ("Toggle bookmarks bar", Command::BookmarksBar),
    ("Settings", Command::Page("sc://settings/")),
    ("Open file", Command::OpenFile),
    ("Save page as HTML", Command::SaveHtml),
    ("Screenshot", Command::Screenshot),
    ("Save page as web archive (MHTML)", Command::SaveMhtml),
    ("Hide part of this page", Command::PickElement),
    (
        "Watch part of this page (Ctrl+Alt+J)",
        Command::WatchElement,
    ),
    ("Reader view", Command::ToggleReader),
    ("Translate page", Command::TranslateMenu),
    ("Print", Command::Print),
    (
        "Print preview",
        Command::PrintDialog(print_dialog::Action::Open),
    ),
    ("QR code for this page", Command::ShareQr),
    ("View page source", Command::ViewSource),
    ("Developer tools", Command::DevTools),
    ("Split: more room on left", Command::SplitRatio(0.7, true)),
    ("Split: equal panes", Command::SplitRatio(0.5, true)),
    ("Split: more room on right", Command::SplitRatio(0.3, true)),
    (
        "Notifications",
        Command::Notifications(site_notifications::Action::Show),
    ),
    ("Site permissions", Command::Page("sc://permissions/")),
    ("Quit", Command::Quit),
];

fn show_menu(window: &BrowserWindow) {
    let (id, native, chrome) = {
        let window = window.borrow();
        (window.id, window.window.clone(), window.chrome.clone())
    };
    let (Some(native), Some(chrome)) = (native, chrome) else {
        return;
    };
    if let Some(mut menu) = menu_model_create(Some(&mut MenuEvents::new(id))) {
        for (index, (label, command)) in MENU.iter().enumerate() {
            if matches!(command, Command::TranslateMenu) {
                if let Some(submenu) =
                    menu.add_sub_menu(index as i32 + 1, Some(&CefString::from(*label)))
                {
                    for (index, (language, _)) in scterra::assistant::shared::TRANSLATE_LANGUAGES
                        .iter()
                        .enumerate()
                    {
                        submenu.add_item(1000 + index as i32, Some(&CefString::from(*language)));
                    }
                }
            } else {
                menu.add_item(index as i32 + 1, Some(&CefString::from(*label)));
            }
        }
        let anchor = chrome.address.bounds_in_screen();
        native.show_menu(
            Some(&mut menu),
            Some(&Point {
                x: anchor.x + anchor.width,
                y: anchor.y + anchor.height,
            }),
            MenuAnchorPosition::TOPRIGHT,
        );
    }
}

wrap_menu_model_delegate! {
    struct MenuEvents { id: WindowId }

    impl MenuModelDelegate {
        fn execute_command(&self, _model: Option<&mut MenuModel>, command: i32, _flags: EventFlags) {
            if command >= 1000 {
                if let Some((language, _)) = scterra::assistant::shared::TRANSLATE_LANGUAGES.get((command - 1000) as usize) {
                    enqueue(self.id, Command::Translate(language));
                }
                return;
            }
            if let Some((_, action)) = MENU.get(command.saturating_sub(1) as usize) {
                enqueue(self.id, action.clone());
            }
        }
    }
}

#[cfg(test)]
mod late_callback_tests {
    use super::*;
    #[test]
    fn session_and_profile_refresh_callbacks_are_noops_after_application_teardown() {
        assert!(APP.with(|state| state.borrow().is_none()));
        let profile = Arc::new(Mutex::new(Profile::private(&Default::default())));
        flush_sessions();
        assert!(profile_windows(&profile).is_empty());
        refresh_profile_chrome(&profile);
    }
}
