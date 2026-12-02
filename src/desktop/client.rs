use super::*;
use scterra::profile::{Download, DownloadStatus};

wrap_client! {
    pub struct PageClient { window: WindowId, tab: TabId }

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(DisplayEvents::new(self.window, self.tab))
        }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(LifespanEvents::new(self.window, self.tab))
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(LoadEvents::new(self.window, self.tab))
        }
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(NavigationEvents::new(self.window, self.tab))
        }
        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(DownloadEvents::new(self.window))
        }
        fn find_handler(&self) -> Option<FindHandler> {
            Some(FindEvents::new(self.window, self.tab))
        }
    }
}

wrap_client! {
    pub struct ToolsClient;
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(LifespanEvents::new(0, 0))
        }
    }
}

wrap_display_handler! {
    struct DisplayEvents { window: WindowId, tab: TabId }

    impl DisplayHandler {
        fn on_address_change(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            let (Some(window), Some(url)) = (state(self.window), url) else { return };
            if frame.is_none_or(|frame| frame.is_main() == 0) {
                return;
            }
            let url = url.to_string();
            {
                let mut state = window.borrow_mut();
                let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == self.tab) else { return };
                if tab.saved.url != url {
                    tab.saved.url.clone_from(&url);
                    tab.saved.title = if is_new_tab(&url) { "New tab".into() } else { url };
                }
            }
            let editing = active_chrome(&window).is_some_and(|chrome| chrome.address.has_focus() != 0);
            refresh(&window, active_id(&window) == self.tab && !editing);
            persist_sessions();
        }

        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            let (Some(window), Some(title)) = (state(self.window), title) else { return };
            let title: String = title.to_string().chars().take(512).collect();
            if title.trim().is_empty() {
                return;
            }
            let (profile, address) = {
                let mut state = window.borrow_mut();
                let profile = state.profile.clone();
                let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == self.tab) else { return };
                tab.saved.title.clone_from(&title);
                (profile, tab.saved.url.clone())
            };
            if let Ok(mut profile) = profile.lock() {
                profile.retitle_visit(&address, &title);
            }
            refresh(&window, false);
            persist_sessions();
        }

        fn on_fullscreen_mode_change(&self, _browser: Option<&mut Browser>, fullscreen: i32) {
            if let Some(state) = state(self.window).filter(|window| active_id(window) == self.tab) {
                let window = state.borrow().window.clone();
                if let Some(window) = window {
                    window.set_fullscreen(fullscreen);
                }
                if let Some(chrome) = active_chrome(&state) {
                    chrome.show_toolbar(fullscreen == 0);
                }
            }
        }
    }
}

wrap_life_span_handler! {
    pub struct LifespanEvents { window: WindowId, tab: TabId }

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: i32,
            url: Option<&CefString>,
            _frame_name: Option<&CefString>,
            disposition: WindowOpenDisposition,
            gesture: i32,
            _features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra: Option<&mut Option<DictionaryValue>>,
            _no_js_access: Option<&mut i32>,
        ) -> i32 {
            open_link(self.window, url, disposition, gesture);
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return };
            APP.with(|app| {
                if let Some(app) = app.borrow_mut().as_mut() {
                    app.browsers.insert(browser.identifier());
                }
            });
            let zoom = state(self.window).and_then(|window| {
                window.borrow().tabs.iter().find(|tab| tab.id == self.tab).map(|tab| tab.saved.zoom)
            });
            if let (Some(zoom), Some(host)) = (zoom, browser.host()) {
                host.set_zoom_level(zoom);
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                APP.with(|app| {
                    if let Some(app) = app.borrow_mut().as_mut() {
                        app.browsers.remove(&browser.identifier());
                    }
                });
            }
            maybe_quit();
        }
    }
}

fn open_link(
    window: WindowId,
    url: Option<&CefString>,
    disposition: WindowOpenDisposition,
    gesture: i32,
) {
    if gesture != 0
        && let Some(url) = url
    {
        let url = url.to_string();
        if is_web(&url) {
            enqueue(
                window,
                Command::OpenLink(
                    url,
                    disposition != WindowOpenDisposition::NEW_BACKGROUND_TAB,
                ),
            );
        }
    }
}

wrap_request_handler! {
    struct NavigationEvents { window: WindowId, tab: TabId }

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            gesture: i32,
            redirected: i32,
        ) -> i32 {
            let (Some(frame), Some(request)) = (frame, request) else { return 0 };
            let url = CefString::from(&request.url()).to_string();
            if !is_internal(&url) {
                if frame.is_main() != 0
                    && let Some(window) = state(self.window)
                    && let Some(tab) = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == self.tab)
                {
                    tab.allowed_internal = None;
                    tab.failed = false;
                }
                return 0;
            }
            if frame.is_main() == 0 || redirected != 0 {
                return 1;
            }
            let Some(window) = state(self.window) else { return 1 };
            let Ok(route) = Url::parse(&url) else { return 1 };
            let current = CefString::from(&frame.url()).to_string();
            let source = Url::parse(&current).ok().filter(|source| source.scheme() == pages::SCHEME);

            if route.path() == "/change" || (route.host_str() == Some("newtab") && route.path() == "/search") {
                if gesture != 0 && source.as_ref().is_some_and(|source| source.host_str() == route.host_str()) {
                    enqueue(self.window, Command::InternalAction(self.tab, route));
                }
                return 1;
            }
            let expected = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == self.tab)
                .and_then(|tab| tab.allowed_internal.take());
            let explicit = expected.is_some_and(|expected| expected.trim_end_matches('/') == url.trim_end_matches('/'));
            let in_history = request.transition_type().get_raw() & TransitionType::FORWARD_BACK_FLAG.get_raw() != 0;
            i32::from(!(explicit || source.is_some() || in_history))
        }

        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            url: Option<&CefString>,
            disposition: WindowOpenDisposition,
            gesture: i32,
        ) -> i32 {
            if disposition == WindowOpenDisposition::CURRENT_TAB {
                return 0;
            }
            open_link(self.window, url, disposition, gesture);
            1
        }

        fn on_render_process_terminated(&self, _browser: Option<&mut Browser>, _status: TerminationStatus, _code: i32, _error: Option<&CefString>) {
            if let Some(window) = state(self.window) {
                let url = window.borrow().tabs.iter().find(|tab| tab.id == self.tab).map(|tab| tab.saved.url.clone());
                if let Some(url) = url {
                    enqueue(self.window, Command::TabError(self.tab, url, "The page process stopped. Reload the page to try again.".into()));
                }
            }
        }
    }
}

wrap_load_handler! {
    struct LoadEvents { window: WindowId, tab: TabId }

    impl LoadHandler {
        fn on_loading_state_change(&self, _browser: Option<&mut Browser>, loading: i32, _back: i32, _forward: i32) {
            if let Some(window) = state(self.window) {
                if let Some(tab) = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == self.tab) {
                    tab.loading = loading != 0;
                    if loading != 0 {
                        tab.last_recorded = None;
                    }
                }
                refresh(&window, false);
            }
        }

        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, status: i32) {
            let (Some(window), Some(frame)) = (state(self.window), frame) else { return };
            if frame.is_main() == 0 || status == 0 {
                return;
            }
            let url = CefString::from(&frame.url()).to_string();
            if !is_web(&url) {
                return;
            }
            let (profile, title) = {
                let mut state = window.borrow_mut();
                let profile = state.profile.clone();
                let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == self.tab) else { return };
                if tab.last_recorded.as_deref() == Some(&url) {
                    return;
                }
                tab.last_recorded = Some(url.clone());
                let title = if tab.saved.title == url { "" } else { &tab.saved.title };
                (profile, title.to_owned())
            };
            if let Ok(mut profile) = profile.lock() {
                profile.record_visit(&url, &title);
                flush(&mut profile);
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error: Errorcode,
            reason: Option<&CefString>,
            url: Option<&CefString>,
        ) {
            if frame.is_some_and(|frame| frame.is_main() != 0)
                && error != Errorcode::ABORTED
                && let Some(url) = url
            {
                let reason = reason.map_or_else(|| "Navigation failed".into(), CefString::to_string);
                enqueue(self.window, Command::TabError(self.tab, url.to_string(), reason));
            }
        }
    }
}

wrap_find_handler! {
    struct FindEvents { window: WindowId, tab: TabId }

    impl FindHandler {
        fn on_find_result(&self, _browser: Option<&mut Browser>, _identifier: i32, count: i32, _rect: Option<&Rect>, ordinal: i32, finished: i32) {
            if finished != 0
                && let Some(window) = state(self.window)
                && active_id(&window) == self.tab
                && let Some(chrome) = active_chrome(&window)
            {
                chrome.find_result(Some((ordinal.max(0), count.max(0))));
            }
        }
    }
}

wrap_download_handler! {
    struct DownloadEvents { window: WindowId }

    impl DownloadHandler {
        fn can_download(&self, _browser: Option<&mut Browser>, _url: Option<&CefString>, _method: Option<&CefString>) -> i32 { 1 }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            _item: Option<&mut DownloadItem>,
            name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            let Some(callback) = callback else { return 0 };
            let name = name.map_or_else(|| "download".to_owned(), CefString::to_string);
            let name = name.rsplit(['/', '\\']).next().filter(|name| !matches!(*name, "" | "." | "..")).unwrap_or("download");
            callback.cont(Some(&CefString::from(name)), 1);
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            item: Option<&mut DownloadItem>,
            _callback: Option<&mut DownloadItemCallback>,
        ) {
            let (Some(window), Some(item)) = (state(self.window), item) else { return };
            if item.is_valid() == 0 {
                return;
            }
            let path = CefString::from(&item.full_path()).to_string();
            if path.is_empty() {
                return;
            }
            let name = std::path::Path::new(&path).file_name().and_then(|file| file.to_str()).unwrap_or("Download").to_owned();
            let status = if item.is_complete() != 0 {
                DownloadStatus::Complete
            } else if item.is_canceled() != 0 {
                DownloadStatus::Cancelled
            } else if item.is_interrupted() != 0 {
                DownloadStatus::Interrupted
            } else {
                DownloadStatus::Running
            };
            let download = Download {
                id: item.id(),
                url: CefString::from(&item.url()).to_string(),
                name,
                path,
                received: u64::try_from(item.received_bytes()).unwrap_or_default(),
                total: u64::try_from(item.total_bytes()).ok(),
                status,
            };
            let profile = window.borrow().profile.clone();
            if let Ok(mut profile) = profile.lock() {
                if profile.is_private() {
                    return;
                }
                let index = APP.with(|app| {
                    let mut app = app.borrow_mut();
                    *app.as_mut().expect("application").download_positions.entry(download.id).or_insert(profile.data.downloads.len())
                });
                if let Some(existing) = profile.data.downloads.get_mut(index) {
                    *existing = download;
                } else {
                    profile.data.downloads.push(download);
                }
                profile.changed();
                if status != DownloadStatus::Running {
                    flush(&mut profile);
                }
            }
        }
    }
}
