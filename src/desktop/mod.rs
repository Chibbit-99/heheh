mod assistant_actions;
mod audible;
mod bookmark_actions;
mod chrome;
mod clear_data;
mod client;
mod downloads;
mod file_actions;
mod pages;
mod popup_overlay;
mod print_dialog;
mod qr_actions;
mod reader_actions;
mod reading_page;
mod sidebar_sites;
mod site_appearance;
mod site_icons;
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
    omnibox::{self, Action, AutofillController, OpenTab, Options},
    profile::{Profile, SavedTab, Session},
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
    next_window: WindowId,
    startup_urls: Vec<String>,
    last_scheduled_workspace: Option<u64>,
    quitting: bool,
}

#[derive(Clone)]
enum Command {
    None,
    NewTab,
    CollapseSidebar,
    ResizeSidebar(i32),
    SearchTabs,
    EditWorkspace(Option<vertical_tabs::WorkspaceEditor>),
    WorkspaceDraft(vertical_tabs::DraftUpdate, String, String, String),
    SaveWorkspace(Option<u64>, String, String, String),
    RemoveWorkspace(u64),
    SwitchWorkspace(u64),
    WorkspaceByIndex(usize),
    CloseTab(Option<TabId>),
    TabUtility(tab_utility_actions::Action),
    SidebarSites(sidebar_sites::Action),
    Popup(popup_overlay::Action),
    Activate(TabId),
    Reopen,
    NextTab(i32),
    NumberTab(usize),
    MoveTab(i32),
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
    DeleteSuggestedHistory,
    TypewriterClack,
    FocusAddress,
    RestoreAddressFocus(TabId),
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
    StartFind,
    FindMatchCase,
    Find(String),
    FindNext(bool),
    CloseFind,
    Zoom(Option<f64>),
    Bookmark,
    ImportBookmarks(TabId, Option<String>, Option<scterra::library::BrowserData>),
    ExportBookmarks(TabId, PathBuf),
    BookmarksBar,
    BookmarkFolder(u64),
    SaveToReadingList,
    Pin,
    Mute,
    Split,
    Menu,
    DevTools,
    Print,
    PrintDialog(print_dialog::Action),
    OpenFile,
    SaveHtml,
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
    workspace_tabs: BTreeMap<u64, TabId>,
    initial_size: Option<[i32; 2]>,
    system_dark: bool,
    suggestions: Vec<Suggestion>,
    selection: Option<usize>,
    autofill: AutofillController,
    address_draft: String,
    find_query: String,
    find_match_case: bool,
    print_dialog: Option<print_dialog::Dialog>,
    popup_host: Option<popup_overlay::PopupHost>,
    popup: Option<popup_overlay::Popup>,
    pending_address_focus: Option<(TabId, std::time::Instant)>,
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
            next_window: 1,
            startup_urls,
            last_scheduled_workspace: None,
            quitting: false,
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
        state.borrow_mut().take();
    });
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
                sessions.push(Session {
                    tabs: startup_pages.into_iter().map(|url| SavedTab { url, ..SavedTab::default() }).collect(),
                    ..Session::default()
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
            let (windows, profile) = APP.with(|state| {
                let state = state.borrow();
                let app = state.as_ref()?;
                Some((
                    app.windows.values().cloned().collect::<Vec<_>>(),
                    app.profile.clone(),
                ))
            }).unzip();
            let Some(windows) = windows else { return };
            if windows.is_empty() {
                return;
            }
            if let Some(profile) = profile {
                check_scheduled_workspaces(&profile, &windows);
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
        workspace_tabs: BTreeMap::new(),
        tabs,
        closed: VecDeque::new(),
        initial_size: session.size,
        system_dark: false,
        suggestions: Vec::new(),
        selection: None,
        autofill: AutofillController::default(),
        address_draft: String::new(),
        find_query: String::new(),
        find_match_case: false,
        print_dialog: None,
        popup_host: None,
        popup: None,
        pending_address_focus: None,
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
        audible: audible::Frames::default(),
    }
}

const SHORTCUTS: &[(i32, bool, bool, bool, Command)] = &[
    (b'T' as i32, false, true, false, Command::NewTab),
    (b'E' as i32, true, true, false, Command::SearchTabs),
    (
        b'I' as i32,
        false,
        true,
        true,
        Command::Popup(popup_overlay::Action::ToggleSiteControls),
    ),
    (
        b'I' as i32,
        false,
        false,
        true,
        Command::Popup(popup_overlay::Action::ToggleSiteControls),
    ),
    (b'1' as i32, false, true, true, Command::WorkspaceByIndex(0)),
    (b'2' as i32, false, true, true, Command::WorkspaceByIndex(1)),
    (b'3' as i32, false, true, true, Command::WorkspaceByIndex(2)),
    (b'4' as i32, false, true, true, Command::WorkspaceByIndex(3)),
    (b'5' as i32, false, true, true, Command::WorkspaceByIndex(4)),
    (b'6' as i32, false, true, true, Command::WorkspaceByIndex(5)),
    (b'7' as i32, false, true, true, Command::WorkspaceByIndex(6)),
    (b'8' as i32, false, true, true, Command::WorkspaceByIndex(7)),
    (b'9' as i32, false, true, true, Command::WorkspaceByIndex(8)),
    (b'T' as i32, true, true, false, Command::Reopen),
    (b'W' as i32, false, true, false, Command::CloseTab(None)),
    (b'W' as i32, true, true, false, Command::CloseWindow),
    (b'N' as i32, false, true, false, Command::NewWindow(false)),
    (b'N' as i32, true, true, false, Command::NewWindow(true)),
    (b'Q' as i32, false, true, false, Command::Quit),
    (b'L' as i32, false, true, false, Command::FocusAddress),
    (b'D' as i32, false, false, true, Command::FocusAddress),
    (117, false, false, false, Command::FocusAddress),
    (b'R' as i32, false, true, false, Command::Reload(false)),
    (b'R' as i32, true, true, false, Command::Reload(true)),
    (116, false, false, false, Command::Reload(false)),
    (116, true, false, false, Command::Reload(true)),
    (37, false, false, true, Command::Back),
    (39, false, false, true, Command::Forward),
    (36, false, false, true, Command::Home),
    (9, false, true, false, Command::NextTab(1)),
    (9, true, true, false, Command::NextTab(-1)),
    (33, false, true, false, Command::NextTab(-1)),
    (34, false, true, false, Command::NextTab(1)),
    (b'1' as i32, false, true, false, Command::NumberTab(0)),
    (b'2' as i32, false, true, false, Command::NumberTab(1)),
    (b'3' as i32, false, true, false, Command::NumberTab(2)),
    (b'4' as i32, false, true, false, Command::NumberTab(3)),
    (b'5' as i32, false, true, false, Command::NumberTab(4)),
    (b'6' as i32, false, true, false, Command::NumberTab(5)),
    (b'7' as i32, false, true, false, Command::NumberTab(6)),
    (b'8' as i32, false, true, false, Command::NumberTab(7)),
    (
        b'9' as i32,
        false,
        true,
        false,
        Command::NumberTab(usize::MAX),
    ),
    (
        b'H' as i32,
        false,
        true,
        false,
        Command::Page("sc://history/"),
    ),
    (
        b'J' as i32,
        false,
        true,
        false,
        Command::Page("sc://downloads/"),
    ),
    (
        b'O' as i32,
        true,
        true,
        false,
        Command::Page("sc://bookmarks/"),
    ),
    (b'F' as i32, false, true, false, Command::StartFind),
    (b'D' as i32, false, true, false, Command::Bookmark),
    (b'B' as i32, true, true, false, Command::BookmarksBar),
    (188, false, true, false, Command::Page("sc://settings/")),
    (46, true, true, false, Command::Page(clear_data::PAGE)),
    (b'K' as i32, false, true, false, Command::Menu),
    (b'0' as i32, false, true, false, Command::Zoom(None)),
    (187, false, true, false, Command::Zoom(Some(1.0))),
    (189, false, true, false, Command::Zoom(Some(-1.0))),
    (120, false, false, false, Command::ToggleReader),
    (122, false, false, false, Command::Fullscreen),
    (123, false, false, false, Command::DevTools),
    (b'I' as i32, true, true, false, Command::DevTools),
    (b'P' as i32, false, true, false, Command::Print),
    (b'O' as i32, false, true, false, Command::OpenFile),
    (b'S' as i32, false, true, false, Command::SaveHtml),
    (b'U' as i32, false, true, false, Command::ViewSource),
];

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

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            let area = display_get_primary().map_or(Rect { x: 0, y: 0, width: 1320, height: 860 }, |display| display.work_area());
            let [width, height] = state(self.id).and_then(|window| window.borrow().initial_size).unwrap_or([1320, 860]);
            let width = width.clamp(540, area.width.max(540));
            let height = height.clamp(360, area.height.max(360));
            Rect { x: area.x + (area.width - width) / 2, y: area.y + (area.height - height) / 2, width, height }
        }

        fn on_window_bounds_changed(&self, native: Option<&mut Window>, bounds: Option<&Rect>) {
            let Some(native) = native else { return };
            set_drag_area(native);
            if let Some(state) = state(self.id) {
                if let Some(chrome) = active_chrome(&state) {
                    chrome.layout_suggestions();
                    chrome.fit_site_panel(native.size().width);
                }
                if let Some(bounds) = bounds {
                    print_dialog::resize(&state, bounds);
                    popup_overlay::resize(&state, bounds);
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
            popup_overlay::attach(&state, window, &mut context);
            set_drag_area(window);
            if let Some(mut icon) = image_create() {
                icon.add_png(1.0, Some(include_bytes!("../../assets/icon.png")));
                window.set_window_icon(Some(&mut icon));
            }
            for (index, (key, shift, ctrl, alt, _)) in SHORTCUTS.iter().enumerate() {
                window.set_accelerator(index as i32 + 1, *key, i32::from(*shift), i32::from(*ctrl), i32::from(*alt), 1);
            }
            refresh_theme(&state);
            show_tabs(&state);
            refresh_bookmarks(&state);
            sidebar_sites::refresh(&state);
            window.show();
            if is_new_tab(&active_saved(&state).url) {
                let tab = active_id(&state);
                state.borrow_mut().pending_address_focus =
                    Some((tab, std::time::Instant::now()));
                enqueue(self.id, Command::FocusAddress);
            }
        }

        fn on_accelerator(&self, _window: Option<&mut Window>, index: i32) -> i32 {
            if let Some((key, shift, ctrl, alt, command)) =
                SHORTCUTS.get(index.saturating_sub(1) as usize)
            {
                if std::env::var_os("SCTERRA_SMOKE_TRACE").is_some() {
                    let anchor = state(self.id)
                        .and_then(|w| active_chrome(&w))
                        .map(|c| c.site_controls_anchor());
                    eprintln!(
                        "[trace] on_accelerator idx={index} key={key} s={shift} c={ctrl} a={alt} anchor={anchor:?}"
                    );
                }
                enqueue(self.id, command.clone());
                return 1;
            }
            0
        }

        fn on_window_closing(&self, _window: Option<&mut Window>) {
            persist_sessions();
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
    let (profile, windows, quitting) = APP.with(|state| {
        let state = state.borrow();
        let app = state.as_ref().expect("application");
        (
            app.profile.clone(),
            app.windows.values().cloned().collect::<Vec<_>>(),
            app.quitting,
        )
    });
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
                    .window
                    .as_ref()
                    .filter(|window| window.is_valid() != 0)
                    .map(|window| {
                        let size = window.size();
                        [size.width, size.height]
                    })
                    .or(state.initial_size),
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

fn enqueue(id: WindowId, action: Command) {
    post_task(ThreadId::UI, Some(&mut Dispatch::new(id, action)));
}

fn show_tabs(window: &BrowserWindow) {
    let ids = {
        let window = window.borrow();
        window
            .split
            .map_or_else(|| vec![window.active], |ids| ids.to_vec())
    };
    for id in &ids {
        attach(window, *id);
    }
    let (chrome, views) = {
        let window = window.borrow();
        let Some(chrome) = window.chrome.clone() else {
            return;
        };
        let views = window
            .tabs
            .iter()
            .filter_map(|tab| Some((tab.id, tab.view.clone()?)))
            .collect::<Vec<_>>();
        (chrome, views)
    };
    for (id, view) in views {
        view.set_visible(i32::from(ids.contains(&id)));
    }
    chrome.root.layout();
    refresh(window, true);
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
    let Some(view) = browser_view_create(
        Some(&mut client),
        Some(&CefString::from(address.as_str())),
        Some(&settings),
        None,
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
                let (changed, restore_address_focus, restore_popup_focus) = {
                    let mut state = window.borrow_mut();
                    let restore_popup = state.popup.is_some();
                    let restore = !restore_popup
                        && state.pending_address_focus.is_some_and(|(t, since)| {
                            t == self.tab
                                && since.elapsed() < std::time::Duration::from_millis(600)
                        })
                        && state.active == self.tab;
                    let split_changed = if state
                        .split
                        .is_some_and(|split| split.contains(&self.tab))
                        && state.active != self.tab
                    {
                        state.active = self.tab;
                        true
                    } else {
                        false
                    };
                    (split_changed, restore, restore_popup)
                };
                if changed {
                    refresh(&window, true);
                }
                if restore_popup_focus {
                    enqueue(self.id, Command::Popup(popup_overlay::Action::RestoreFocus));
                } else if restore_address_focus {
                    enqueue(self.id, Command::RestoreAddressFocus(self.tab));
                }
            }
        }
    }
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

fn refresh(window: &BrowserWindow, location: bool) {
    let (id, chrome, native, profile, labels, active, url, workspace, title, loading, private) = {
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
            state.id,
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
        )
    };
    let Some((vertical, collapsed, sidebar_width, bookmarked, workspaces, flags)) =
        profile.lock().ok().map(|profile| {
            (
                profile.data.settings.vertical_tabs,
                profile.data.settings.sidebar_collapsed,
                profile.data.settings.sidebar_width,
                profile
                    .data
                    .bookmarks
                    .iter()
                    .any(|bookmark| bookmark.url == url),
                profile.data.workspaces.clone(),
                profile.data.settings.flags.clone(),
            )
        })
    else {
        return;
    };
    let browser = active.and_then(|view| view.browser());
    let shown = display_address(&url);
    let location = location.then_some(shown.as_ref());
    chrome.location(
        location,
        &url,
        browser
            .as_ref()
            .is_some_and(|browser| browser.can_go_back() != 0),
        browser
            .as_ref()
            .is_some_and(|browser| browser.can_go_forward() != 0),
        loading,
        bookmarked,
    );
    chrome.tabs(
        id,
        &labels,
        vertical,
        collapsed,
        sidebar_width,
        &workspaces,
        workspace,
        &flags,
    );
    let focus_mode = workspaces
        .iter()
        .find(|ws| ws.id == workspace)
        .is_some_and(|ws| ws.focus);
    if let Ok(profile) = profile.lock() {
        let settings = profile.data.settings.clone();
        let bookmarks = profile.data.library.bookmarks.list();
        let folders = profile.data.library.bookmarks.groups();
        drop(profile);
        chrome.bookmarks(id, &settings, &bookmarks, &folders, focus_mode);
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
    let (native, chrome, profile, system_dark) = {
        let state = window.borrow();
        (
            state.window.clone(),
            state.chrome.clone(),
            state.profile.clone(),
            state.system_dark,
        )
    };
    if let (Some(native), Some(chrome), Ok(profile)) = (native, chrome, profile.lock()) {
        let dark = profile.data.settings.theme.is_dark(system_dark);
        drop(profile);
        chrome.apply_theme(&native, dark);
    }
}

fn refresh_bookmarks(window: &BrowserWindow) {
    let (id, chrome, profile, active_ws) = {
        let window = window.borrow();
        let ws = window
            .tabs
            .iter()
            .find(|t| t.id == window.active)
            .map_or(0, |t| t.saved.workspace);
        (window.id, window.chrome.clone(), window.profile.clone(), ws)
    };
    if let (Some(chrome), Ok(profile)) = (chrome, profile.lock()) {
        let settings = profile.data.settings.clone();
        let bookmarks = profile.data.library.bookmarks.list();
        let folders = profile.data.library.bookmarks.groups();
        let focus_mode = profile
            .data
            .workspaces
            .iter()
            .find(|ws| ws.id == active_ws)
            .is_some_and(|ws| ws.focus);
        drop(profile);
        chrome.bookmarks(id, &settings, &bookmarks, &folders, focus_mode);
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
        let tab = active_id(window);
        window.borrow_mut().pending_address_focus = Some((tab, std::time::Instant::now()));
        if let Some(chrome) = active_chrome(window) {
            chrome.address.request_focus();
        }
    }
}

fn active_id(window: &BrowserWindow) -> TabId {
    window.borrow().active
}

fn focus_page(window: &BrowserWindow) {
    window.borrow_mut().pending_address_focus = None;
    if let Some(view) = active_view(window) {
        view.request_focus();
    }
}

fn activate(window: &BrowserWindow, id: TabId) {
    if active_id(window) != id {
        if let Some(host) = browser(window).and_then(|browser| browser.host()) {
            host.stop_finding(1);
        }
        if let Some(chrome) = active_chrome(window) {
            chrome.show_find(false);
        }
    }
    {
        let mut state = window.borrow_mut();
        state.autofill.dismiss();
        state.address_draft.clear();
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
    focus_page(window);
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
    let (removed, replacement_workspace, chrome) = {
        let mut state = window.borrow_mut();
        let Some(index) = state.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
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
    maybe_forget_closed_site(window, &removed.saved.url);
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
    let (scope, query) = omnibox::scope_from_input(input)
        .map_or((None, input), |(scope, query)| (Some(scope), query));
    let needle = query.trim().to_lowercase();
    let (rows, autofill_sel) = {
        let mut state = window.borrow_mut();
        let profile_arc = state.profile.clone();
        let Ok(profile) = profile_arc.lock() else {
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
        let tab_snapshots = state
            .tabs
            .iter()
            .map(|tab| (tab.id, tab.saved.url.clone(), tab.saved.title.clone()))
            .collect::<Vec<_>>();
        let tabs = tab_snapshots
            .iter()
            .map(|(id, url, title)| OpenTab {
                id: *id,
                url,
                title,
            })
            .collect::<Vec<_>>();
        let active_tab_id = state.active;
        let template = profile.data.settings.search_template.clone();
        let name = SEARCH_ENGINES
            .iter()
            .find(|(_, url)| *url == template)
            .map_or("the web", |(name, _)| *name);
        let keywords = scterra::navigation::default_search_keywords();
        let allow_autofill = complete && scope.is_none() && profile.data.settings.address_autofill;
        let autofill_urls = profile
            .data
            .bookmarks
            .iter()
            .map(|item| item.url.clone())
            .chain(autofill_visits.iter().map(|item| item.url.clone()))
            .chain(tab_snapshots.iter().map(|(_, url, _)| url.clone()))
            .collect::<Vec<_>>();
        let input_utf16 = input.encode_utf16().count();
        let prev_draft = state.address_draft.clone();
        state.address_draft = input.to_owned();
        if allow_autofill {
            state
                .autofill
                .note_input(Some(&prev_draft), input, Some(input_utf16));
        }
        let autofill_sel = state.autofill.update(
            Some(input),
            autofill_urls.iter().map(String::as_str),
            allow_autofill,
            Some((input_utf16, input_utf16)),
        );
        let current_autofill = state.autofill.current().cloned();
        let rows = omnibox::build_suggestions(
            query,
            &Options {
                history: &history,
                bookmarks: &profile.data.bookmarks,
                tabs: &tabs,
                active_tab: Some(active_tab_id),
                engine: (name, &template),
                scope,
                keywords: &keywords,
                autofill: current_autofill.as_ref(),
                ..Options::default()
            },
        )
        .into_iter()
        .filter_map(|row| {
            let kind = row.kind;
            let history_url = match (&kind, &row.action) {
                (omnibox::Kind::History, Action::Navigate(address)) => Some(address.clone()),
                _ => None,
            };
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
                kind,
                label: row.title,
                detail: row.detail.unwrap_or_default(),
                history_url,
                action,
            })
        })
        .collect();
        (rows, autofill_sel)
    };
    if let Some(sel) = autofill_sel
        && let Some(chrome) = active_chrome(window)
        && chrome.address.has_focus() != 0
    {
        chrome
            .address
            .set_text(Some(&CefString::from(sel.text.as_str())));
        chrome.address.select_range(Some(&Range {
            from: sel.from_utf16 as u32,
            to: sel.to_utf16 as u32,
        }));
    }
    set_suggestions(window, rows, None);
}

fn has_autofill(id: WindowId) -> bool {
    state(id).is_some_and(|window| window.borrow().autofill.current().is_some())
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
        state
            .borrow()
            .as_ref()
            .expect("application")
            .windows
            .values()
            .filter(|window| Arc::ptr_eq(&window.borrow().profile, profile))
            .cloned()
            .collect()
    })
}

fn refresh_profile_chrome(profile: &SharedProfile) {
    for window in profile_windows(profile) {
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
            chrome.set_workspace_editor(None, &[]);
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
    if section == "settings" {
        let source = pages::parameter(route, "import");
        if !source.is_empty() {
            if profile.lock().is_ok_and(|profile| !profile.is_private()) {
                let window_id = window.borrow().id;
                bookmark_actions::import_source(window_id, id, source);
            }
            return;
        }
        let toggle = pages::parameter(route, "toggle");
        if !toggle.is_empty() {
            toggle_setting(window, &toggle);
            load_tab(window, id, "sc://settings/");
            return;
        }
        if pages::parameter(route, "play-chime") == "1" {
            play_chime(window);
            load_tab(window, id, "sc://settings/");
            return;
        }
        let chime = pages::parameter(route, "chime");
        if let Some(kind) = scterra::chime::ChimeSound::parse(&chime) {
            if let Ok(mut profile) = profile.lock() {
                profile.data.library.values.set(
                    "focus-chime",
                    serde_json::Value::String(kind.as_str().into()),
                );
                profile.changed();
                flush(&mut profile);
            }
            play_chime(window);
            load_tab(window, id, "sc://settings/");
            return;
        }
        settings_change(window, id, route);
        return;
    }
    if section == "flags" {
        if let Ok(mut profile) = profile.lock() {
            if pages::parameter(route, "reset") == "1" {
                profile.data.settings.flags.clear();
            } else {
                let toggle = pages::parameter(route, "toggle");
                if scterra::fun_flags::valid_flag_id(&toggle) {
                    if let Some(pos) = profile
                        .data
                        .settings
                        .flags
                        .iter()
                        .position(|item| item == &toggle)
                    {
                        profile.data.settings.flags.remove(pos);
                    } else {
                        profile.data.settings.flags.push(toggle);
                    }
                }
            }
            profile.changed();
            flush(&mut profile);
        }
        refresh_profile_chrome(&profile);
        load_tab(window, id, "sc://flags/?changed=1");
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
    // A page not kept goes back with what was typed and why, as the original's warnings.
    let refused = |problem: &str, draft: &str| {
        pages::make_url(settings::PAGE, &[("problem", problem), ("draft", draft)]) + "#browsing"
    };
    let (changed, back) = if key == "home-page" {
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
    drop(locked);
    if changed {
        refresh_profile_chrome(&profile);
    }
    show_again(window, id, &back);
}

fn find(window: &BrowserWindow, text: &str, forward: bool, next: bool) {
    let match_case = {
        let mut state = window.borrow_mut();
        state.find_query = text.into();
        state.find_match_case
    };
    if let Some(host) = browser(window).and_then(|browser| browser.host()) {
        if text.is_empty() {
            host.stop_finding(1);
            if let Some(chrome) = active_chrome(window) {
                chrome.find_result(None);
            }
        } else {
            host.find(
                Some(&CefString::from(text)),
                i32::from(forward),
                i32::from(match_case),
                i32::from(next),
            );
        }
    }
}

fn dispatch(id: WindowId, command: Command) {
    let Some(window) = state(id) else { return };
    match command {
        Command::None => {}
        Command::SidebarSites(action) => sidebar_sites::run(&window, action),
        Command::Popup(action) => popup_overlay::run(&window, action),
        Command::CollapseSidebar => toggle_setting(&window, "sidebar-collapsed"),
        Command::ResizeSidebar(width) => {
            let clamped = width.clamp(
                vertical_tabs::MIN_SIDEBAR_WIDTH,
                vertical_tabs::MAX_SIDEBAR_WIDTH,
            );
            let profile = window.borrow().profile.clone();
            if let Ok(mut profile) = profile.lock()
                && profile.data.settings.sidebar_width != clamped
            {
                profile.data.settings.sidebar_width = clamped;
                profile.changed();
                flush(&mut profile);
            }
            refresh_profile_chrome(&profile);
        }
        Command::SearchTabs => popup_overlay::run(&window, popup_overlay::Action::OpenTabSearch),
        Command::EditWorkspace(target) => {
            let workspaces = window
                .borrow()
                .profile
                .lock()
                .map(|p| p.data.workspaces.clone())
                .unwrap_or_default();
            if let Some(chrome) = active_chrome(&window) {
                chrome.set_workspace_editor(target, &workspaces);
            }
            refresh(&window, false);
        }
        Command::WorkspaceDraft(update, name, from, to) => {
            if let Some(chrome) = active_chrome(&window) {
                chrome.apply_workspace_draft(update, &name, &from, &to);
            }
            refresh(&window, false);
        }
        Command::SaveWorkspace(existing_id, name, from, to) => {
            let (focus, schedule) = active_chrome(&window).map_or((false, None), |chrome| {
                chrome.build_workspace_submission(&name, &from, &to)
            });
            let profile = window.borrow().profile.clone();
            if let Some(ws_id) = existing_id {
                let updated = profile.lock().is_ok_and(|mut profile| {
                    if !profile.update_workspace(ws_id, &name, focus, schedule) {
                        return false;
                    }
                    flush(&mut profile);
                    true
                });
                if let Some(chrome) = active_chrome(&window) {
                    if updated {
                        chrome.set_workspace_editor(None, &[]);
                    } else {
                        chrome.show_workspace_name_error();
                    }
                }
                refresh_profile_chrome(&profile);
            } else {
                let created = profile.lock().ok().and_then(|mut profile| {
                    let id = profile.create_workspace_with_options(&name, focus, schedule)?;
                    flush(&mut profile);
                    Some(id)
                });
                if let Some(created) = created {
                    if let Some(chrome) = active_chrome(&window) {
                        chrome.set_workspace_editor(None, &[]);
                    }
                    switch_workspace(&window, created);
                    refresh_profile_chrome(&profile);
                } else if let Some(chrome) = active_chrome(&window) {
                    chrome.show_workspace_name_error();
                    refresh(&window, false);
                }
            }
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
            let tab = active_id(&window);
            window.borrow_mut().pending_address_focus = Some((tab, std::time::Instant::now()));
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
        Command::NextTab(step) => {
            let workspace = active_workspace(&window);
            let candidate = {
                let state = window.borrow();
                let local = state
                    .tabs
                    .iter()
                    .filter(|tab| tab.saved.workspace == workspace)
                    .collect::<Vec<_>>();
                local
                    .iter()
                    .position(|tab| tab.id == state.active)
                    .map(|index| {
                        local[(index as i32 + step).rem_euclid(local.len() as i32) as usize].id
                    })
            };
            if let Some(candidate) = candidate {
                activate(&window, candidate);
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
            let autofill = {
                let mut state = window.borrow_mut();
                let current = state.autofill.current().cloned();
                state.autofill.dismiss();
                current
            };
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
                chrome.copy_text(&answer);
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
            let current = active_chrome(&window)
                .map(|chrome| CefString::from(&chrome.address.text()).to_string());
            let accepted = window.borrow_mut().autofill.accept(current.as_deref());
            if let Some(text) = accepted {
                dispatch(id, Command::FillAddress(text));
            }
        }
        Command::DeleteSuggestedHistory => {
            let target_url = {
                let state = window.borrow();
                state
                    .selection
                    .and_then(|index| state.suggestions.get(index))
                    .and_then(|row| row.history_url.clone())
            };
            if let Some(target_url) = target_url {
                let profile = window.borrow().profile.clone();
                if let Ok(mut profile) = profile.lock() {
                    let before = profile.data.history.len();
                    profile.data.history.retain(|visit| visit.url != target_url);
                    if profile.data.history.len() != before {
                        profile.changed();
                        flush(&mut profile);
                    }
                }
                if let Some(chrome) = active_chrome(&window) {
                    let current = CefString::from(&chrome.address.text()).to_string();
                    suggest(&window, &current, false);
                }
            }
        }
        Command::TypewriterClack => {
            let enabled = window
                .borrow()
                .profile
                .lock()
                .is_ok_and(|p| p.data.settings.flags.iter().any(|f| f == "clicky-keys"));
            if enabled && let Some(chrome) = active_chrome(&window) {
                chrome.run_sidebar_script(scterra::fun_flags::clack_script());
            }
        }
        Command::FocusAddress => {
            if let Some(chrome) = active_chrome(&window) {
                chrome.address.request_focus();
                chrome.address.select_all(0);
            }
        }
        Command::RestoreAddressFocus(tab) => {
            if active_id(&window) == tab
                && is_new_tab(&active_saved(&window).url)
                && let Some(chrome) = active_chrome(&window)
                && chrome.address.has_focus() == 0
            {
                chrome.address.request_focus();
            }
        }
        Command::CancelAddressEdit => {
            let (had_popup, reverted) = {
                let mut state = window.borrow_mut();
                let had_suggestions = !state.suggestions.is_empty();
                let was_autofilled = state.autofill.dismiss();
                let draft = was_autofilled.then(|| state.address_draft.clone());
                (had_suggestions || was_autofilled, draft)
            };
            if had_popup {
                set_suggestions(&window, Vec::new(), None);
                if let (Some(typed), Some(chrome)) = (reverted, active_chrome(&window)) {
                    chrome
                        .address
                        .set_text(Some(&CefString::from(typed.as_str())));
                    let end = typed.encode_utf16().count() as u32;
                    chrome
                        .address
                        .select_range(Some(&Range { from: end, to: end }));
                }
            } else {
                refresh(&window, true);
                focus_page(&window);
            }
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
            window.borrow_mut().autofill.dismiss();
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
            forget_quit_sites(&window);
            persist_sessions();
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
        Command::StartFind => {
            if let Some(chrome) = active_chrome(&window) {
                chrome.show_find(true);
            }
        }
        Command::FindMatchCase => {
            let (enabled, query) = {
                let mut state = window.borrow_mut();
                state.find_match_case = !state.find_match_case;
                (state.find_match_case, state.find_query.clone())
            };
            if let Some(chrome) = active_chrome(&window) {
                chrome.set_match_case(enabled);
                chrome.find.request_focus();
            }
            find(&window, &query, true, false);
        }
        Command::Find(query) => find(&window, &query, true, false),
        Command::FindNext(forward) => {
            let query = active_chrome(&window).map_or_else(String::new, |chrome| {
                CefString::from(&chrome.find.text()).to_string()
            });
            find(&window, &query, forward, true);
        }
        Command::CloseFind => {
            if let Some(host) = browser(&window).and_then(|browser| browser.host()) {
                host.stop_finding(1);
            }
            if let Some(chrome) = active_chrome(&window) {
                chrome.show_find(false);
            }
            focus_page(&window);
        }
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
        Command::BookmarkFolder(id) => navigate(
            &window,
            &pages::make_url("sc://bookmarks/", &[("folder", &id.to_string())]),
        ),
        Command::Pin => toggle_pin(&window),
        Command::Mute => {
            if let Some(host) = browser(&window).and_then(|browser| browser.host()) {
                host.set_audio_muted(i32::from(host.is_audio_muted() == 0));
            }
        }
        Command::Split => split(&window),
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
    ("Experimental flags", Command::Page("sc://flags/")),
    ("Open file", Command::OpenFile),
    ("Save page as HTML", Command::SaveHtml),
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
    ("Quit", Command::Quit),
];

fn play_chime(window: &BrowserWindow) {
    let kind = window
        .borrow()
        .profile
        .lock()
        .ok()
        .and_then(|profile| {
            profile
                .data
                .library
                .values
                .get("focus-chime")
                .and_then(|value| value.as_str())
                .and_then(scterra::chime::ChimeSound::parse)
        })
        .unwrap_or(scterra::chime::ChimeSound::Chime);
    if let Some(script) = scterra::chime::chime_playback_script(kind, 80.0)
        && let Some(chrome) = active_chrome(window)
    {
        chrome.run_sidebar_script(&script);
    }
}

fn check_scheduled_workspaces(profile: &SharedProfile, windows: &[BrowserWindow]) {
    let now = jiff::Zoned::now();
    let due = profile.lock().ok().and_then(|profile| {
        profile
            .data
            .workspaces
            .iter()
            .find(|ws| {
                ws.schedule
                    .as_ref()
                    .is_some_and(|sched| sched.is_valid() && sched.covers(&now))
            })
            .map(|ws| (ws.id, ws.focus))
    });
    let changed = APP.with(|state| {
        let mut borrow = state.borrow_mut();
        let app = borrow.as_mut()?;
        let next_id = due.map(|(id, _)| id);
        if app.last_scheduled_workspace != next_id {
            app.last_scheduled_workspace = next_id;
            due
        } else {
            None
        }
    });
    if let Some((ws_id, is_focus)) = changed {
        for window in windows {
            if !window.borrow().private {
                switch_workspace(window, ws_id);
                if is_focus {
                    play_chime(window);
                }
            }
        }
    }
}

fn maybe_forget_closed_site(window: &BrowserWindow, closed_url: &str) {
    let Some(site) = scterra::site_tweaks::site_of(closed_url) else {
        return;
    };
    let (profile, context, private) = {
        let state = window.borrow();
        (state.profile.clone(), state.context.clone(), state.private)
    };
    if private {
        return;
    }
    let rule = profile
        .lock()
        .ok()
        .map(|p| popup_overlay::forget_rule_for_site(&p.data.library.values, closed_url))
        .unwrap_or(scterra::site_controls_view::ForgetRule::Keep);
    if rule != scterra::site_controls_view::ForgetRule::Tabs {
        return;
    }
    let still_open = profile_windows(&profile).iter().any(|win| {
        win.borrow().tabs.iter().any(|tab| {
            scterra::site_tweaks::site_of(&tab.saved.url).as_deref() == Some(site.as_str())
        })
    });
    if still_open {
        return;
    }
    if let Ok(mut profile) = profile.lock()
        && !scterra::library::forget_site_history(&mut profile.data.history, &site).is_empty()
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
}

fn forget_quit_sites(window: &BrowserWindow) {
    let (profile, context) = {
        let state = window.borrow();
        (state.profile.clone(), state.context.clone())
    };
    let sites = profile
        .lock()
        .ok()
        .and_then(|p| {
            p.data
                .library
                .values
                .get("site-forget-rules")
                .and_then(|v| v.as_object())
                .map(|obj| {
                    obj.iter()
                        .filter(|(_, mode)| {
                            matches!(mode.as_str(), Some("close" | "quit" | "tabs"))
                        })
                        .map(|(site, _)| site.clone())
                        .collect::<Vec<_>>()
                })
        })
        .unwrap_or_default();
    if sites.is_empty() {
        return;
    }
    if let Ok(mut profile) = profile.lock() {
        let mut removed = 0;
        for site in &sites {
            removed += scterra::library::forget_site_history(&mut profile.data.history, site).len();
        }
        if removed > 0 {
            profile.changed();
            flush(&mut profile);
        }
    }
    if let Some(cookies) = context.cookie_manager(None) {
        for site in &sites {
            for scheme in ["https", "http"] {
                let target = format!("{scheme}://{site}");
                cookies.delete_cookies(Some(&CefString::from(target.as_str())), None, None);
            }
        }
    }
}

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
