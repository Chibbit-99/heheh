use super::*;

/// Shared rule/schedule gate for regular tabs and sidebar main-frame loads.
/// Focus/category classification remains owned by the not-yet-wired focus/AI services.
pub(super) fn blocked_address(profile: &SharedProfile, address: &str) -> Option<String> {
    let profile = profile.lock().ok()?;
    let now = jiff::Zoned::now();
    let reason = scterra::privacy::blocker::block_reason(
        &profile.data.settings.privacy.blocker,
        false,
        address,
        now.weekday().to_sunday_zero_offset() as u8,
        now.hour() as u16 * 60 + now.minute() as u16,
    )?;
    Some(scterra::privacy::blocker::blocked_page_url(
        address, &reason,
    ))
}

wrap_client! {
    pub struct PageClient { window: WindowId, tab: TabId, profile: SharedProfile }

    impl Client {
        fn on_process_message_received(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, source: ProcessId, message: Option<&mut ProcessMessage>) -> i32 {
            super::site_notifications::receive(self.window, self.tab, browser.as_deref(), frame.as_deref(), source, message.as_deref())
        }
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
            Some(NavigationEvents::new(self.window, self.tab, self.profile.clone()))
        }
        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(DownloadEvents::new(self.profile.clone()))
        }
        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(super::permission_actions::PermissionEvents::new(self.window, self.tab))
        }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(PageKeys::new(self.window))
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
            if std::env::var_os("SCB_E2E_FIND").is_some() && scterra::tab_tools::shortcuts::recording_address(&url) {
                eprintln!("SCB_SHORTCUT recording ready");
            }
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

        fn on_favicon_urlchange(&self, browser: Option<&mut Browser>, icon_urls: Option<&mut CefStringList>) {
            let (Some(browser), Some(icon_urls)) = (browser, icon_urls) else { return };
            let raw: *mut sys::_cef_string_list_t = icon_urls.into();
            let Some(icon) = CefStringList::from(raw).into_iter().next() else { return };
            let Some(frame) = browser.main_frame() else { return };
            let page = CefString::from(&frame.url()).to_string();
            site_icons::page_icon(self.window, &page, &icon);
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

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: i32,
        ) -> i32 {
            let Some(message) = message.map(CefString::to_string) else { return 0 };
            if !message.starts_with(super::audible::PREFIX) {
                return 0;
            }
            if let Some((token, on)) = super::audible::parse(&message)
                && let Some(window) = state(self.window)
                && let Some(tab) = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == self.tab)
            {
                tab.audible.report(token, on);
            }
            1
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
            open_page_link(self.window, self.tab, url, disposition, gesture);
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
                super::element_picker::cancel(browser.identifier());
                super::site_styles::forget(browser.identifier());
                super::file_actions::forget(browser.identifier());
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

pub(super) fn open_link(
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

/// The right side of split view, when the left side's links open there.
fn linked_target(window: WindowId, from: TabId) -> Option<TabId> {
    let window = state(window)?;
    let window = window.borrow();
    window
        .split
        .filter(|[left, right]| window.split_linked && *left == from && *right != from)
        .map(|[_, right]| right)
}

/// [`open_link`] for a page's link. One that would open a new tab from the left of a linked
/// split opens on the right instead, as the original's `linkTarget`.
fn open_page_link(
    window: WindowId,
    tab: TabId,
    url: Option<&CefString>,
    disposition: WindowOpenDisposition,
    gesture: i32,
) {
    if gesture != 0
        && disposition == WindowOpenDisposition::NEW_FOREGROUND_TAB
        && let Some(address) = url.map(CefString::to_string).filter(|url| is_web(url))
        && let Some(right) = linked_target(window, tab)
    {
        enqueue(window, Command::OpenLinked(right, address));
        return;
    }
    open_link(window, url, disposition, gesture);
}

/// Whether the page itself is going somewhere, by a link, a form or a script, rather than being
/// sent there by the browser or its history.
fn page_initiated(request: &Request) -> bool {
    let raw = request.transition_type().get_raw();
    let core = raw & TransitionType::SOURCE_MASK.get_raw();
    raw & TransitionType::FORWARD_BACK_FLAG.get_raw() == 0
        && (core == TransitionType::LINK.get_raw() || core == TransitionType::FORM_SUBMIT.get_raw())
}

wrap_request_handler! {
    struct NavigationEvents { window: WindowId, tab: TabId, profile: SharedProfile }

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
            // In linked split view, the left side stays where it is and its links open on the right.
            if frame.is_main() != 0 && redirected == 0 && is_web(&url)
                && is_web(&CefString::from(&frame.url()).to_string())
                && page_initiated(request)
                && let Some(right) = linked_target(self.window, self.tab)
            {
                enqueue(self.window, Command::OpenLinked(right, url));
                return 1;
            }
            if !is_internal(&url) {
                if frame.is_main() != 0
                    && let Some(blocked) = blocked_address(&self.profile, &url)
                {
                    enqueue(self.window, Command::RedirectTab(self.tab, blocked));
                    return 1;
                }
                if frame.is_main() != 0 && is_web(&url)
                    && let Some(window) = state(self.window)
                    && let Ok(profile) = self.profile.lock()
                {
                    let method = CefString::from(&request.method()).to_string();
                    let redirect = window.borrow_mut().privacy.navigation_redirect(
                        &profile.data.settings.privacy, profile.data.settings.strip_tracking,
                        &url, &method, scterra::profile::now_ms(), clean_address,
                    );
                    if let Some(redirect) = redirect {
                        enqueue(self.window, Command::RedirectTab(self.tab, redirect));
                        return 1;
                    }
                }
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

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _navigation: i32,
            _download: i32,
            initiator: Option<&CefString>,
            _disable_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            resource_privacy(&self.profile, frame.as_deref(), request.as_deref(), initiator)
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
            open_page_link(self.window, self.tab, url, disposition, gesture);
            1
        }

        fn on_render_process_terminated(&self, _browser: Option<&mut Browser>, status: TerminationStatus, _code: i32, _error: Option<&CefString>) {
            super::reporting::page_stopped(&self.profile, status);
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
                if loading != 0 {
                    super::permission_actions::forget(&window, self.tab);
                }
                refresh(&window, false);
            }
        }

        fn on_load_start(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition: TransitionType) {
            if frame.is_some_and(|frame| frame.is_main() != 0)
                && let Some(window) = state(self.window)
                && let Some(tab) = window.borrow_mut().tabs.iter_mut().find(|tab| tab.id == self.tab)
            {
                tab.audible.clear();
                tab.document_epoch = tab.document_epoch.saturating_add(1);
                if let Some(browser) = browser {
                    super::element_picker::cancel(browser.identifier());
                    super::site_styles::forget(browser.identifier());
                super::file_actions::forget(browser.identifier());
                }
            }
        }

        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, status: i32) {
            let (Some(window), Some(frame)) = (state(self.window), frame) else { return };

            let url = CefString::from(&frame.url()).to_string();
            if is_web(&url) {
                super::site_notifications::sync_frame(&window, frame);
                // Every frame, as sound often plays in an embedded player.
                frame.execute_java_script(Some(&CefString::from(super::audible::SCRIPT)), None, 0);
            }
            if frame.is_main() == 0 || status == 0 { return; }
            super::find_actions::loaded(&window, self.tab);
            if !is_web(&url) { return; }
            let (profile, title, record) = {
                let mut state = window.borrow_mut();
                let profile = state.profile.clone();
                let Some(tab) = state.tabs.iter_mut().find(|tab| tab.id == self.tab) else { return };
                let record = tab.last_recorded.as_deref() != Some(&url);
                tab.last_recorded = Some(url.clone());
                let title = if tab.saved.title == url { "" } else { &tab.saved.title };
                (profile, title.to_owned(), record)
            };
            if let Ok(mut profile) = profile.lock() {
                // Appearance belongs to this document, not to history dedup:
                // reloading the same address must install a fresh stylesheet.
                super::site_appearance::apply(
                    frame,
                    &url,
                    &profile.data.settings.site_appearance,
                    false,
                );
                if record {
                    profile.record_visit(&url, &title);
                    flush(&mut profile);
                }
            }
            if record { enqueue(self.window, Command::TabUtility(super::tab_utility_actions::Action::Visited(url))); }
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
        fn on_find_result(&self, _browser: Option<&mut Browser>, identifier: i32, count: i32, _rect: Option<&Rect>, ordinal: i32, _finished: i32) {
            if let Some(window) = state(self.window) {
                super::find_actions::result(&window, self.tab, identifier, ordinal, count);
            }
        }
    }
}

wrap_download_handler! {
    struct DownloadEvents { profile: SharedProfile }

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
            callback: Option<&mut DownloadItemCallback>,
        ) {
            if let Some(item) = item {
                downloads::update(&self.profile, item, callback);
            }
        }
    }
}

pub(super) fn resource_privacy(
    profile: &SharedProfile,
    frame: Option<&Frame>,
    request: Option<&Request>,
    initiator: Option<&CefString>,
) -> Option<ResourceRequestHandler> {
    let request = request?;
    let address = CefString::from(&request.url()).to_string();
    if !is_web(&address) {
        return None;
    }
    let page = initiator
        .map(CefString::to_string)
        .filter(|address| is_web(address))
        .or_else(|| frame.map(|frame| CefString::from(&frame.url()).to_string()));
    let profile = profile.lock().ok()?;
    let settings = &profile.data.settings;
    let block = request.resource_type() == ResourceType::IMAGE
        && page.is_some_and(|page| {
            scterra::privacy::service::PrivacyState::blocks_image(&settings.privacy, &page)
        });
    Some(RequestPrivacy::new(settings.global_privacy_control, block))
}

wrap_resource_request_handler! {
    struct RequestPrivacy { signal: bool, block: bool }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            if self.block {
                return ReturnValue::CANCEL;
            }
            if let Some(request) = request {
                if self.signal {
                    request.set_header_by_name(Some(&CefString::from("Sec-GPC")), Some(&CefString::from("1")), 1);
                }
                let address = CefString::from(&request.url()).to_string();
                let referrer = CefString::from(&request.referrer_url()).to_string();
                // Native CEF already exposes its real user agent to both scripts and requests.
                // Only the Web Store's client-hint brand requires a request override.
                let major = (api_version() / 100).to_string();
                for (name, value) in scterra::google_sign_in::request_headers(
                    Vec::new(), &address, &referrer,
                    request.resource_type() == ResourceType::MAIN_FRAME, false, "", &major,
                ) {
                    if name == "sec-ch-ua" {
                        request.set_header_by_name(Some(&CefString::from(name.as_str())), Some(&CefString::from(value.as_str())), 1);
                    }
                }
            }
            ReturnValue::CONTINUE
        }
    }
}

wrap_keyboard_handler! {
    struct PageKeys { window: WindowId }
    impl KeyboardHandler {
        fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut cef::sys::XEvent>, _shortcut: Option<&mut i32>) -> i32 {
            if let Some(event) = event { super::shortcut_actions::released(self.window, event); }
            0
        }
    }
}
