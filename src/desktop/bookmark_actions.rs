use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::{Mutex, OnceLock},
};

use cef::*;
use scterra::{
    internal_pages::{
        bookmarks::{self as bookmarks_page, BookmarksView, Editing, LinkChecks},
        settings::ImportSource,
    },
    library::{self, BrowserData, MAX_BOOKMARK_FILE_BYTES},
    link_check::{LinkCheck, LinkState, apply_offline_safeguard, classify},
    navigation::is_web,
    profile::{Data, now_ms},
};
use url::Url;

use super::{
    BrowserWindow, Command, TabId, WindowId, browser, enqueue, flush, load_tab,
    pages::{make_url, parameter},
    refresh_profile_chrome, state,
};

pub(super) fn bookmark_all_tabs(window: &BrowserWindow) {
    let (profile, pages) = {
        let state = window.borrow();
        (
            state.profile.clone(),
            state
                .tabs
                .iter()
                .map(|tab| (tab.saved.url.clone(), tab.saved.title.clone()))
                .collect::<Vec<_>>(),
        )
    };
    let name = format!("Tabs, {}", jiff::Zoned::now().strftime("%-d %b"));
    let total = pages
        .iter()
        .filter(|(url, _)| is_web(url))
        .map(|(url, _)| url)
        .collect::<HashSet<_>>()
        .len();
    let mut notice = None;
    if let Ok(mut profile) = profile.lock()
        && !profile.is_private()
    {
        profile.update_bookmarks(|bookmarks| {
            let added = bookmarks.bookmark_tabs(
                pages
                    .iter()
                    .map(|(url, title)| (url.as_str(), title.as_str())),
                &name,
                now_ms(),
            );
            notice = Some(match added {
                Some((id, added)) => {
                    let name = bookmarks
                        .groups()
                        .into_iter()
                        .find(|group| group.id == id)
                        .map(|group| group.name)
                        .unwrap_or(name);
                    bookmark_all_notice(total, Some((&name, added)))
                }
                None => bookmark_all_notice(total, None),
            });
        });
        flush(&mut profile);
    }
    refresh_profile_chrome(&profile);
    let chrome = window.borrow().chrome.clone();
    if let Some(notice) = notice
        && let Some(chrome) = chrome
    {
        chrome.notice(&notice);
    }
}

fn bookmark_all_notice(total: usize, added: Option<(&str, usize)>) -> String {
    match added {
        Some((name, added)) => {
            let already = total.saturating_sub(added);
            format!(
                "Bookmarked {added} {} in “{name}”{}",
                if added == 1 { "tab" } else { "tabs" },
                if already > 0 {
                    format!("; {already} already were")
                } else {
                    String::new()
                }
            )
        }
        None if total == 0 => "No web pages are open to bookmark".into(),
        None => "Every open page was already bookmarked".into(),
    }
}

#[cfg(test)]
mod notice_tests {
    use super::bookmark_all_notice;
    #[test]
    fn bookmark_all_result_messages_match_original_zero_duplicate_and_added_cases() {
        assert_eq!(
            bookmark_all_notice(0, None),
            "No web pages are open to bookmark"
        );
        assert_eq!(
            bookmark_all_notice(3, None),
            "Every open page was already bookmarked"
        );
        assert_eq!(
            bookmark_all_notice(1, Some(("Tabs, 3 Dec", 1))),
            "Bookmarked 1 tab in “Tabs, 3 Dec”"
        );
        assert_eq!(
            bookmark_all_notice(5, Some(("Tabs, 3 Dec (2)", 2))),
            "Bookmarked 2 tabs in “Tabs, 3 Dec (2)”; 3 already were"
        );
    }
}

const PAGE: &str = "sc://bookmarks/";
type CheckCache = Vec<(String, Option<Vec<LinkCheck>>)>;
static CHECKS: OnceLock<Mutex<CheckCache>> = OnceLock::new();

fn checks() -> &'static Mutex<CheckCache> {
    CHECKS.get_or_init(|| Mutex::new(Vec::new()))
}

/// The bookmarks, with any still in the flat list of earlier profiles.
pub(super) fn library_bookmarks(data: &Data) -> library::Bookmarks {
    let mut bookmarks = data.library.bookmarks.clone();
    bookmarks.import_many(
        data.bookmarks
            .iter()
            .filter(|bookmark| is_web(&bookmark.url))
            .map(|bookmark| (bookmark.url.as_str(), bookmark.title.as_str())),
        0,
    );
    bookmarks
}

pub(super) fn render(route: &Url, data: &Data, private: bool) -> String {
    let bookmarks = library_bookmarks(data);
    let entries = bookmarks.list();
    let groups = bookmarks.groups();
    let query = parameter(route, "q");
    let token = parameter(route, "check");
    let cached = checks().lock().ok().and_then(|cache| {
        cache
            .iter()
            .find(|(id, _)| *id == token)
            .map(|(_, result)| result.clone())
    });
    let link_checks = match &cached {
        None => LinkChecks::NotRun,
        Some(None) => LinkChecks::Running,
        Some(Some(results)) => LinkChecks::Done(results),
    };
    let id = |name: &str| parameter(route, name).parse::<u64>().ok();
    let edit_title = parameter(route, "title");
    let edit_url = parameter(route, "url");
    let refused = parameter(route, "error") == "address";
    let imported = parameter(route, "count").parse::<usize>().unwrap_or(0);
    let imported_note = format!(
        "Imported {imported} {}, in their folders.",
        if imported == 1 {
            "bookmark"
        } else {
            "bookmarks"
        }
    );
    let note = match parameter(route, "result").as_str() {
        "exported" => Some(("Saved. Any browser can import that file.", false)),
        "no-new" => Some(("Everything in that file was already bookmarked.", false)),
        "invalid" => Some(("That file couldn’t be read or saved.", true)),
        "empty-file" => Some(("There are no bookmarks in that file.", true)),
        "imported" => Some((imported_note.as_str(), false)),
        _ => None,
    };
    bookmarks_page::render(&BookmarksView {
        bookmarks: &entries,
        groups: &groups,
        query: &query,
        editing: id("edit").map(|id| Editing {
            id,
            title: refused.then_some(edit_title.as_str()),
            url: refused.then_some(edit_url.as_str()),
            refused,
        }),
        renaming: id("rename"),
        adding_inside: id("inside"),
        creating: parameter(route, "new") == "1",
        tidy: (parameter(route, "tidy") == "1").then_some((token.as_str(), link_checks)),
        note,
        private,
    })
}

fn start_link_check(window: &BrowserWindow, tab: TabId) {
    let (id, profile, context) = {
        let window = window.borrow();
        (window.id, window.profile.clone(), window.context.clone())
    };
    let urls = {
        let Ok(profile) = profile.lock() else { return };
        if profile.is_private() {
            return;
        }
        let bookmarks = library_bookmarks(&profile.data);
        bookmarks
            .list()
            .into_iter()
            .map(|bookmark| bookmark.url)
            .collect::<Vec<_>>()
    };
    let token = format!("{:032x}", rand::random::<u128>());
    if let Ok(mut cache) = checks().lock() {
        if cache.len() >= 8 {
            cache.remove(0);
        }
        cache.push((token.clone(), None));
    } else {
        return;
    }
    let address = make_url(PAGE, &[("tidy", "1"), ("check", &token)]);
    load_tab(window, tab, &address);
    let mut seen = HashSet::new();
    let queue = urls
        .into_iter()
        .filter(|url| {
            let lower = url.to_ascii_lowercase();
            (lower.starts_with("http://") || lower.starts_with("https://"))
                && seen.insert(url.clone())
        })
        .take(scterra::link_check::MAX_LINKS_CHECKED)
        .map(|url| (url, false))
        .collect();
    let check = Rc::new(RefCell::new(BrowserLinkCheck {
        context,
        queue,
        active: HashMap::new(),
        next: 0,
        results: Vec::new(),
        window: id,
        tab,
        token,
        address,
    }));
    run_checks(&check);
}

struct BrowserLinkCheck {
    context: RequestContext,
    queue: VecDeque<(String, bool)>,
    active: HashMap<u64, Urlrequest>,
    next: u64,
    results: Vec<LinkCheck>,
    window: WindowId,
    tab: TabId,
    token: String,
    address: String,
}

fn run_checks(check: &Rc<RefCell<BrowserLinkCheck>>) {
    loop {
        let next = {
            let mut check = check.borrow_mut();
            if check.active.len() >= 6 {
                return;
            }
            check.queue.pop_front().map(|(url, get)| {
                check.next += 1;
                (check.next, url, get, check.context.clone())
            })
        };
        let Some((id, url, get, mut context)) = next else {
            let mut check = check.borrow_mut();
            if !check.active.is_empty() {
                return;
            }
            apply_offline_safeguard(&mut check.results);
            post_delayed_task(
                ThreadId::UI,
                Some(&mut LinkCheckFinished::new(
                    check.window,
                    check.tab,
                    check.token.clone(),
                    check.address.clone(),
                    check.results.clone(),
                )),
                250,
            );
            return;
        };
        let Some(mut request) = request_create() else {
            check.borrow_mut().results.push(LinkCheck {
                url,
                state: LinkState::Unknown,
                status: None,
            });
            continue;
        };
        request.set_url(Some(&CefString::from(url.as_str())));
        request.set_method(Some(&CefString::from(if get { "GET" } else { "HEAD" })));
        // Omitting ALLOW_STORED_CREDENTIALS prevents sending or saving cookies.
        request.set_flags(sys::cef_urlrequest_flags_t::UR_FLAG_NO_RETRY_ON_5XX.0 as i32);
        let mut client = LinkRequest::new(check.clone(), id, url.clone(), get);
        if let Some(request) =
            urlrequest_create(Some(&mut request), Some(&mut client), Some(&mut context))
        {
            check.borrow_mut().active.insert(id, request);
            post_delayed_task(
                ThreadId::UI,
                Some(&mut LinkTimeout::new(Rc::downgrade(check), id)),
                8_000,
            );
        } else {
            check.borrow_mut().results.push(LinkCheck {
                url,
                state: LinkState::Unknown,
                status: None,
            });
        }
    }
}

wrap_urlrequest_client! {
    struct LinkRequest { check: Rc<RefCell<BrowserLinkCheck>>, id: u64, url: String, get: bool }
    impl UrlrequestClient {
        fn on_download_data(&self, request: Option<&mut Urlrequest>, _data: *const u8, _length: usize) {
            // Only headers are needed; cancel a GET fallback as soon as it starts sending a body.
            if let Some(request) = request { request.cancel(); }
        }
        fn on_request_complete(&self, request: Option<&mut Urlrequest>) {
            let Some(request) = request else { return };
            let status = request.response().and_then(|response| u16::try_from(response.status()).ok()).filter(|status| *status > 0);
            {
                let mut check = self.check.borrow_mut();
                if check.active.remove(&self.id).is_none() { return; }
                if !self.get && status.is_some_and(|status| matches!(status, 403 | 405 | 501)) {
                    check.queue.push_front((self.url.clone(), true));
                } else {
                    check.results.push(classify(self.url.clone(), status, request.request_error() == Errorcode::NAME_NOT_RESOLVED));
                }
            }
            run_checks(&self.check);
        }
    }
}

wrap_task! {
    struct LinkTimeout { check: Weak<RefCell<BrowserLinkCheck>>, id: u64 }
    impl Task {
        fn execute(&self) {
            let request = self.check.upgrade().and_then(|check| check.borrow().active.get(&self.id).cloned());
            if let Some(request) = request { request.cancel(); }
        }
    }
}

wrap_task! {
    struct LinkCheckFinished { window: WindowId, tab: TabId, token: String, address: String, results: Vec<LinkCheck> }
    impl Task {
        fn execute(&self) {
            if let Ok(mut cache) = checks().lock() {
                if let Some((_, result)) = cache.iter_mut().find(|(id, _)| id == &self.token) {
                    *result = Some(self.results.clone());
                } else { return; }
            } else { return; }
            let Some(window) = state(self.window) else { return };
            let still_checking = window.borrow().tabs.iter().find(|tab| tab.id == self.tab).is_some_and(|tab| {
                tab.saved.url == self.address && !tab.loading && tab.allowed_internal.is_none()
            });
            if still_checking { load_tab(&window, self.tab, &self.address); }
        }
    }
}

pub(super) fn change(window: &BrowserWindow, tab: TabId, route: &Url) {
    let profile = window.borrow().profile.clone();
    let action = parameter(route, "action");
    if action == "check-links" {
        start_link_check(window, tab);
        return;
    }
    if action == "remove-dead" {
        let token = parameter(route, "check");
        let dead = checks().lock().ok().and_then(|cache| {
            cache
                .iter()
                .find(|(id, _)| id == &token)
                .and_then(|(_, result)| result.as_ref())
                .map(|results| {
                    results
                        .iter()
                        .filter(|result| result.state == LinkState::Dead)
                        .map(|result| result.url.clone())
                        .collect::<HashSet<_>>()
                })
        });
        let Some(dead) = dead else { return };
        if dead.is_empty() {
            return;
        }
        if let Ok(mut profile) = profile.lock() {
            if profile.is_private() {
                return;
            }
            profile.update_bookmarks(|bookmarks| {
                for bookmark in bookmarks.list() {
                    if dead.contains(&bookmark.url) {
                        bookmarks.remove(bookmark.id);
                    }
                }
            });
            flush(&mut profile);
        }
        refresh_profile_chrome(&profile);
        load_tab(
            window,
            tab,
            &make_url(PAGE, &[("tidy", "1"), ("check", &token)]),
        );
        return;
    }
    if matches!(action.as_str(), "export-html" | "import-html") {
        if profile.lock().is_ok_and(|profile| !profile.is_private()) {
            dialog(window, tab, action == "export-html");
        }
        return;
    }
    // Back to the one page, with the tidy-up still open if it was.
    let mut destination = if parameter(route, "tidy") == "1" {
        let token = parameter(route, "check");
        let mut fields = vec![("tidy", "1")];
        if !token.is_empty() {
            fields.push(("check", token.as_str()));
        }
        make_url(PAGE, &fields)
    } else {
        PAGE.to_owned()
    };
    let mut failed = false;
    let item = parameter(route, "id").parse::<u64>().ok();
    let parent = parameter(route, "folder").parse::<u64>().ok();
    let name: String = parameter(route, "name").trim().chars().take(80).collect();
    if let Ok(mut profile) = profile.lock() {
        if profile.is_private() {
            return;
        }
        profile.update_bookmarks(|bookmarks| match (action.as_str(), item) {
            // A new folder goes inside `id`, or on the bar.
            ("add-group", parent) if !name.is_empty() => {
                bookmarks.add_group(&name, parent);
            }
            ("rename-group", Some(id)) if !name.is_empty() => bookmarks.rename_group(id, &name),
            ("remove-group", Some(id)) => bookmarks.remove_group(id),
            ("move-group", Some(id)) => {
                bookmarks.move_group(id, parent);
            }
            ("remove-copies", _) => {
                let list = bookmarks.list();
                for copy in bookmarks_page::extra_copies(&list) {
                    bookmarks.remove(copy.id);
                }
            }
            ("move-bookmark", Some(id)) => bookmarks.set_group(id, parent),
            ("remove", Some(id)) => bookmarks.remove(id),
            ("edit", Some(id)) => {
                let address = parameter(route, "url");
                let title: String = parameter(route, "title").chars().take(500).collect();
                failed = address.len() > 8192
                    || !is_web(&address)
                    || !bookmarks.edit(id, &title, &address);
            }
            _ => {
                let address = parameter(route, "remove");
                if !address.is_empty() {
                    bookmarks.remove_url(&address);
                }
            }
        });
        flush(&mut profile);
    }
    if failed {
        // The row stays open with what was typed, as the original kept it.
        destination = make_url(
            PAGE,
            &[
                ("edit", &parameter(route, "id")),
                ("title", &parameter(route, "title")),
                ("url", &parameter(route, "url")),
                ("error", "address"),
            ],
        );
    }
    refresh_profile_chrome(&profile);
    load_tab(window, tab, &destination);
}

fn dialog(window: &BrowserWindow, tab: TabId, export: bool) {
    let Some(host) = browser(window).and_then(|browser| browser.host()) else {
        return;
    };
    let id = window.borrow().id;
    let (mode, title, name) = if export {
        (
            FileDialogMode::SAVE,
            "Export bookmarks",
            Some(CefString::from("bookmarks.html")),
        )
    } else {
        (FileDialogMode::OPEN, "Import bookmarks", None)
    };
    host.run_file_dialog(
        mode,
        Some(&CefString::from(title)),
        name.as_ref(),
        None,
        Some(&mut BookmarkFile::new(id, tab, export)),
    );
}

wrap_run_file_dialog_callback! {
    struct BookmarkFile { window: WindowId, tab: TabId, export: bool }

    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, paths: Option<&mut CefStringList>) {
            let Some(paths) = paths else { return };
            let raw: *mut sys::_cef_string_list_t = paths.into();
            let Some(selected) = CefStringList::from(raw).into_iter().next() else { return };
            if self.export {
                enqueue(self.window, Command::ExportBookmarks(self.tab, PathBuf::from(selected)));
            } else {
                let (window, tab) = (self.window, self.tab);
                std::thread::spawn(move || {
                    let result = read_html(Path::new(&selected));
                    enqueue(window, Command::ImportBookmarks(tab, None, result.ok()));
                });
            }
        }
    }
}

fn read_html(path: &Path) -> io::Result<BrowserData> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take((MAX_BOOKMARK_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BOOKMARK_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Bookmarks file is too large",
        ));
    }
    let html = String::from_utf8_lossy(&bytes);
    Ok(BrowserData {
        bookmarks: library::parse_bookmarks_html(&html).map_err(io::Error::other)?,
        history: Vec::new(),
    })
}

pub(super) fn export_file(window: &BrowserWindow, tab: TabId, path: &Path) {
    let profile = window.borrow().profile.clone();
    let html = profile
        .lock()
        .ok()
        .filter(|profile| !profile.is_private())
        .map(|profile| {
            let store = &profile.data.library.bookmarks;
            library::bookmarks_html(&store.list(), &store.groups(), now_ms())
        });
    let Some(html) = html else { return };
    let written = fs::write(path, html).is_ok();
    load_tab(
        window,
        tab,
        &make_url(
            PAGE,
            &[("result", if written { "exported" } else { "invalid" })],
        ),
    );
}

pub(super) fn import_source(window: WindowId, tab: TabId, id: String) {
    std::thread::spawn(move || {
        let locations = import_locations();
        let result = library::read_import_source(&id, &locations);
        enqueue(window, Command::ImportBookmarks(tab, Some(id), result.ok()));
    });
}

pub(super) fn import_locations() -> Vec<library::BrowserLocation> {
    let Some(base) = directories::BaseDirs::new() else {
        return Vec::new();
    };
    library::browser_locations(
        cfg!(target_os = "windows"),
        base.home_dir(),
        std::env::var_os("LOCALAPPDATA").as_deref(),
        std::env::var_os("APPDATA").as_deref(),
    )
}

/// The browsers on this computer to import from, for Settings, with what the last import from one
/// brought when the page comes back from it.
pub(super) fn import_sources(route: &Url) -> Vec<ImportSource> {
    let locations = import_locations();
    library::available_import_sources(&locations)
        .into_iter()
        .map(|location| {
            let result = (parameter(route, "imported") == location.id).then(|| {
                match (
                    parameter(route, "bookmarks").parse::<usize>(),
                    parameter(route, "history").parse::<usize>(),
                ) {
                    (Ok(bookmarks), Ok(history)) => {
                        format!("Added {bookmarks} bookmarks and {history} history entries")
                    }
                    _ => "Could not read this browser profile.".into(),
                }
            });
            ImportSource {
                id: location.id.into(),
                name: location.name.into(),
                result,
            }
        })
        .collect()
}

pub(super) fn import_result(
    id: WindowId,
    tab: TabId,
    source: Option<String>,
    data: Option<BrowserData>,
) {
    let Some(window) = state(id) else { return };
    let profile = window.borrow().profile.clone();
    let imported = if let Ok(mut profile) = profile.lock() {
        if profile.is_private() {
            return;
        }
        data.map(|data| {
            let empty = data.bookmarks.is_empty() && data.history.is_empty();
            let bookmarks = profile.import_bookmarks(data.bookmarks);
            let history = profile.import_visits(data.history);
            flush(&mut profile);
            (bookmarks, history, empty)
        })
    } else {
        return;
    };
    refresh_profile_chrome(&profile);
    let (section, destination) = if let Some(source) = source {
        let mut params = vec![("imported", source)];
        if let Some((bookmarks, history, _)) = imported {
            params.push(("bookmarks", bookmarks.to_string()));
            params.push(("history", history.to_string()));
        }
        (
            "settings",
            make_url(
                "sc://settings/",
                &params
                    .iter()
                    .map(|(name, value)| (*name, value.as_str()))
                    .collect::<Vec<_>>(),
            ) + "#data",
        )
    } else {
        let count = imported
            .map_or(0, |(bookmarks, _, _)| bookmarks)
            .to_string();
        let notice = match imported {
            Some((_, _, true)) => "empty-file",
            Some((0, _, _)) => "no-new",
            Some(_) => "imported",
            None => "invalid",
        };
        (
            "bookmarks",
            make_url(PAGE, &[("result", notice), ("count", &count)]),
        )
    };
    let still_here = window
        .borrow()
        .tabs
        .iter()
        .find(|item| item.id == tab)
        .and_then(|item| Url::parse(&item.saved.url).ok())
        .is_some_and(|url| url.scheme() == "sc" && url.host_str() == Some(section));
    if still_here {
        load_tab(&window, tab, &destination);
    }
}

#[cfg(test)]
mod link_check_tests {
    use super::*;

    #[test]
    fn tidy_results_only_offer_confirmed_dead_bookmarks() {
        let token = "test-check-results";
        let mut data = Data::default();
        data.library.bookmarks.import_many(
            [
                ("https://gone.example/", "Gone"),
                ("https://uncertain.example/", "Uncertain"),
            ],
            0,
        );
        checks().lock().unwrap().push((
            token.into(),
            Some(vec![
                LinkCheck {
                    url: "https://gone.example/".into(),
                    state: LinkState::Dead,
                    status: Some(404),
                },
                LinkCheck {
                    url: "https://uncertain.example/".into(),
                    state: LinkState::Unknown,
                    status: None,
                },
            ]),
        ));
        let route = Url::parse(&format!("{PAGE}?tidy=1&check={token}")).unwrap();
        let html = render(&route, &data, false);
        let gone = &html[html.find("Pages that are gone</h3>").unwrap()..];
        let gone = &gone[..gone.find("</section>").unwrap()];
        assert!(gone.contains("Gone") && gone.contains("Answered 404"));
        assert!(gone.contains("action=remove"));
        assert!(!gone.contains("Uncertain"));
        checks().lock().unwrap().retain(|(key, _)| key != token);
    }
}

/// Inline native folders and measured overflow use the exact same ordering as
/// the bar/library. Menus retain an immutable snapshot until they are closed.
pub(super) fn show_folder_menu(window: &BrowserWindow, folder: Option<u64>, skip: usize) {
    let (id, native, chrome, profile) = {
        let state = window.borrow();
        (
            state.id,
            state.window.clone(),
            state.chrome.clone(),
            state.profile.clone(),
        )
    };
    let (Some(native), Some(chrome)) = (native, chrome) else {
        return;
    };
    let Ok(profile) = profile.lock() else { return };
    let entries = profile.data.library.bookmarks.list();
    let groups = profile.data.library.bookmarks.groups();
    drop(profile);
    if folder.is_some_and(|id| !groups.iter().any(|group| group.id == id)) {
        return;
    }
    let mut builder = FolderMenu {
        entries: &entries,
        groups: &groups,
        actions: Vec::new(),
        seen: HashSet::new(),
    };
    // Build the model before installing the delegate's immutable action list.
    // CEF models permit changing their delegate after creation only via a new
    // model, so share the action list with the construction-time delegate.
    let actions = Rc::new(RefCell::new(Vec::new()));
    let Some(mut menu) = menu_model_create(Some(&mut FolderMenuEvents::new(id, actions.clone())))
    else {
        return;
    };
    builder.fill(&menu, folder, skip, 0);
    menu.add_separator();
    let page = if let Some(id) = folder {
        make_url(PAGE, &[("folder", &id.to_string())])
    } else {
        PAGE.to_owned()
    };
    builder.actions.push(Command::Go(page));
    menu.add_item(
        builder.actions.len() as i32,
        Some(&CefString::from("Open in bookmarks")),
    );
    *actions.borrow_mut() = builder.actions;
    native.show_menu(
        Some(&mut menu),
        Some(&chrome.bookmark_menu_anchor(folder)),
        MenuAnchorPosition::TOPLEFT,
    );
}

struct FolderMenu<'a> {
    entries: &'a [library::LibraryBookmark],
    groups: &'a [library::BookmarkGroup],
    actions: Vec<Command>,
    seen: HashSet<u64>,
}
impl FolderMenu<'_> {
    fn fill(&mut self, menu: &MenuModel, parent: Option<u64>, skip: usize, depth: usize) {
        if depth > 32 || parent.is_some_and(|id| !self.seen.insert(id)) {
            return;
        }
        for item in library::folder_items(self.entries, self.groups, parent)
            .into_iter()
            .skip(skip)
        {
            // Corrupt/cyclic imports and huge folders must not block Chromium.
            // The complete hierarchy remains available via Open in bookmarks.
            if self.actions.len() >= 1000 {
                break;
            }
            match item {
                library::FolderEntry::Bookmark(bookmark) => {
                    self.actions.push(Command::Go(bookmark.url.clone()));
                    let title = if bookmark.title.is_empty() {
                        &bookmark.url
                    } else {
                        &bookmark.title
                    };
                    menu.add_item(
                        self.actions.len() as i32,
                        Some(&CefString::from(title.as_str())),
                    );
                }
                library::FolderEntry::Group(group) => {
                    self.actions.push(Command::None);
                    if let Some(submenu) = menu.add_sub_menu(
                        self.actions.len() as i32,
                        Some(&CefString::from(group.name.as_str())),
                    ) {
                        self.fill(&submenu, Some(group.id), 0, depth + 1);
                    }
                }
            }
        }
    }
}
wrap_menu_model_delegate! {
    struct FolderMenuEvents { window: WindowId, actions: Rc<RefCell<Vec<Command>>> }
    impl MenuModelDelegate {
        fn execute_command(&self, _model: Option<&mut MenuModel>, command: i32, _flags: EventFlags) {
            if let Some(action) = self.actions.borrow().get(command.saturating_sub(1) as usize).cloned() {
                enqueue(self.window, action);
            }
        }
    }
}
