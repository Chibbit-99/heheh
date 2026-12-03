use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    fmt::Write,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::{Mutex, OnceLock},
    time::Instant,
};

use cef::*;
use scterra::{
    library::{self, BookmarkGroup, BrowserData, LibraryBookmark, MAX_BOOKMARK_FILE_BYTES},
    link_check::{LinkCheck, LinkState, apply_offline_safeguard, classify},
    navigation::is_web,
    profile::{Data, now_ms},
};
use url::Url;

use super::{
    BrowserWindow, Command, TabId, WindowId, browser, enqueue, flush, load_tab,
    pages::{escape, make_url, parameter},
    refresh_profile_chrome, state,
};

const PAGE: &str = "sc://bookmarks/";
const CHANGE: &str = "sc://bookmarks/change";
type CheckCache = Vec<(String, Option<Vec<LinkCheck>>)>;
static CHECKS: OnceLock<Mutex<CheckCache>> = OnceLock::new();
static DEAD_CONFIRMATIONS: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();

fn checks() -> &'static Mutex<CheckCache> {
    CHECKS.get_or_init(|| Mutex::new(Vec::new()))
}

fn confirmations() -> &'static Mutex<HashMap<String, Instant>> {
    DEAD_CONFIRMATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn action(name: &str, fields: &[(&str, &str)]) -> String {
    let mut params = vec![("action", name)];
    params.extend_from_slice(fields);
    make_url(CHANGE, &params)
}

pub(super) fn render(route: &Url, data: &Data, private: bool) -> String {
    let mut bookmarks = data.library.bookmarks.clone();
    bookmarks.import_many(
        data.bookmarks
            .iter()
            .filter(|bookmark| is_web(&bookmark.url))
            .map(|bookmark| (bookmark.url.as_str(), bookmark.title.as_str())),
        0,
    );
    let entries = bookmarks.list();
    let groups = bookmarks.groups();
    let tree = library::folder_tree(&groups);
    let query = parameter(route, "q");
    let query_lower = query.to_lowercase();
    let words = query_lower.split_whitespace().collect::<Vec<_>>();
    let mut out = format!(
        "<form action=\"{PAGE}\" method=\"get\"><input aria-label=\"Search bookmarks\" name=\"q\" placeholder=\"Search bookmarks\" value=\"{}\"><button>Search</button></form>",
        escape(&query)
    );
    out.push_str("<div class=\"shortcuts bookmark-tools\">");
    if !private {
        for (name, label) in [
            ("import-html", "Import a bookmarks file"),
            ("export-html", "Export as a file"),
        ] {
            let _ = write!(
                out,
                "<a href=\"{}\">{label}</a>",
                escape(&action(name, &[]))
            );
        }
        if !entries.is_empty() {
            let _ = write!(out, "<a href=\"{PAGE}?tidy=1\">Tidy up</a>");
        }
    }
    out.push_str("</div>");
    if !private {
        out.push_str("<details class=\"bookmark-tools\"><summary>New folder</summary>");
        folder_form(&mut out, "add-group", None, "", "Add folder");
        out.push_str("</details>");
    }
    let (notice, label) = match parameter(route, "result").as_str() {
        "exported" => (true, "Saved. Any browser can import that file."),
        "no-new" => (true, "Everything in that file was already bookmarked."),
        "invalid" => (true, "Could not read or save the bookmarks file."),
        "invalid-edit" => (true, "Check the address."),
        "empty-file" => (true, "No bookmarks were found in that file."),
        "imported" => (true, "Imported bookmarks in their folders."),
        _ => (false, ""),
    };
    if notice {
        let _ = write!(out, "<p role=\"status\">{label}</p>");
    }
    if entries.is_empty() && groups.is_empty() {
        out.push_str("<h2>No bookmarks yet</h2><p>Press Ctrl+D on a page to add a bookmark, or import bookmarks from a file.</p>");
        return out;
    }
    if parameter(route, "tidy") == "1" {
        out.push_str("<h2>Duplicate bookmarks</h2>");
        let duplicates = library::duplicate_bookmarks(&entries);
        if duplicates.is_empty() {
            out.push_str("<p>No duplicates found.</p>");
        }
        for group in duplicates {
            out.push_str("<ul>");
            for entry in group {
                row(&mut out, entry, "", &tree, private, false);
            }
            out.push_str("</ul>");
        }
        if !private {
            render_link_checks(&mut out, route, &entries, &tree);
        }
    }
    if !words.is_empty() {
        out.push_str("<ul>");
        let mut found = false;
        for bookmark in &entries {
            let path = tree
                .iter()
                .find(|(group, _, _)| Some(group.id) == bookmark.group_id)
                .map_or("", |(_, _, path)| path.as_str());
            let text = format!("{} {} {path}", bookmark.title, bookmark.url).to_lowercase();
            if words.iter().all(|word| text.contains(word)) {
                row(
                    &mut out,
                    bookmark,
                    path,
                    &tree,
                    private,
                    parameter(route, "edit").parse() == Ok(bookmark.id),
                );
                found = true;
            }
        }
        out.push_str("</ul>");
        if !found {
            out.push_str("<p>No matching bookmarks.</p>");
        }
        return out;
    }
    let group_id = parameter(route, "folder")
        .parse()
        .ok()
        .filter(|id| groups.iter().any(|group| group.id == *id));
    let current = group_id.and_then(|id| tree.iter().find(|(group, _, _)| group.id == id));
    if let Some((group, _, path)) = current {
        let _ = write!(
            out,
            "<p><a href=\"{PAGE}\">Bookmarks bar</a> / {}</p>",
            escape(path)
        );
        if !private {
            out.push_str("<details class=\"bookmark-tools\"><summary>Manage folder</summary>");
            folder_form(&mut out, "add-group", group_id, "", "Add folder inside");
            folder_form(&mut out, "rename-group", group_id, &group.name, "Rename");
            move_form(&mut out, "move-group", group.id, group.parent_id, &tree);
            let url = action("remove-group", &[("id", &group.id.to_string())]);
            let _ = write!(
                out,
                "<a href=\"{}\">Delete folder</a><p>What's inside moves up a level.</p>",
                escape(&url)
            );
            out.push_str("</details>");
        }
    } else {
        out.push_str("<h2>Bookmarks bar</h2>");
    }
    let items = library::folder_items(&entries, &groups, group_id);
    if items.is_empty() {
        out.push_str("<p>Empty. Move a bookmark here with its folder button.</p>");
    } else {
        out.push_str("<ul>");
        for item in items {
            match item {
                library::FolderEntry::Bookmark(bookmark) => row(
                    &mut out,
                    bookmark,
                    "",
                    &tree,
                    private,
                    parameter(route, "edit").parse() == Ok(bookmark.id),
                ),
                library::FolderEntry::Group(group) => {
                    let url = make_url(PAGE, &[("folder", &group.id.to_string())]);
                    let _ = write!(
                        out,
                        "<li><a href=\"{}\">▸ {}</a></li>",
                        escape(&url),
                        escape(&group.name)
                    );
                }
            }
        }
        out.push_str("</ul>");
    }
    out
}

fn render_link_checks(
    out: &mut String,
    route: &Url,
    entries: &[LibraryBookmark],
    tree: &[(&BookmarkGroup, usize, String)],
) {
    out.push_str("<h2>Pages that are gone</h2><p>Nothing is removed until you press Remove. Checking asks each site without your sign-ins.</p>");
    let token = parameter(route, "check");
    let result = checks().lock().ok().and_then(|cache| {
        cache
            .iter()
            .find(|(id, _)| *id == token)
            .map(|(_, result)| result.clone())
    });
    match result {
        None => {
            let url = action("check-links", &[]);
            let _ = write!(
                out,
                "<a href=\"{}\">Check {} links</a>",
                escape(&url),
                entries.len()
            );
        }
        Some(None) => {
            let refresh = make_url(PAGE, &[("tidy", "1"), ("check", &token)]);
            let _ = write!(
                out,
                "<p role=\"status\">Checking… <a href=\"{}\">Refresh results</a></p>",
                escape(&refresh)
            );
        }
        Some(Some(results)) => {
            let unknown = results
                .iter()
                .filter(|result| result.state == LinkState::Unknown)
                .count();
            let dead: Vec<_> = entries
                .iter()
                .filter(|entry| {
                    results
                        .iter()
                        .any(|result| result.state == LinkState::Dead && result.url == entry.url)
                })
                .collect();
            if dead.is_empty() {
                let _ = write!(
                    out,
                    "<p role=\"status\">No gone pages found. {unknown} did not give a definite answer and were left alone.</p>"
                );
            } else {
                if dead.len() > 1 {
                    let armed = confirmations()
                        .lock()
                        .ok()
                        .is_some_and(|mut confirmations| {
                            confirmations.retain(|_, started| {
                                started.elapsed() < scterra::confirm_button::CONFIRM_WINDOW
                            });
                            confirmations.contains_key(&token)
                        });
                    let label = if armed {
                        format!("Remove {}?", dead.len())
                    } else {
                        format!("Remove all {}", dead.len())
                    };
                    let url = action("remove-dead", &[("check", &token)]);
                    let _ = write!(out, "<a href=\"{}\">{label}</a>", escape(&url));
                }
                out.push_str("<ul aria-label=\"Pages that are gone\">");
                for bookmark in dead {
                    row(out, bookmark, "", tree, false, false);
                }
                out.push_str("</ul>");
                if unknown > 0 {
                    let noun = if unknown == 1 { "page" } else { "pages" };
                    let _ = write!(
                        out,
                        "<p>{unknown} {noun} did not give a definite answer and were left alone.</p>"
                    );
                }
            }
        }
    }
}

fn row(
    out: &mut String,
    bookmark: &LibraryBookmark,
    path: &str,
    tree: &[(&BookmarkGroup, usize, String)],
    private: bool,
    edit: bool,
) {
    if !is_web(&bookmark.url) {
        return;
    }
    let title = if bookmark.title.trim().is_empty() {
        &bookmark.url
    } else {
        &bookmark.title
    };
    let id = bookmark.id.to_string();
    if edit && !private {
        let _ = write!(
            out,
            "<li><form action=\"{CHANGE}\" method=\"get\"><input type=\"hidden\" name=\"action\" value=\"edit\"><input type=\"hidden\" name=\"id\" value=\"{id}\"><input aria-label=\"Bookmark name\" name=\"title\" value=\"{}\" maxlength=\"500\"><input aria-label=\"Bookmark address\" name=\"url\" value=\"{}\" maxlength=\"8192\" required><button>Save</button></form></li>",
            escape(&bookmark.title),
            escape(&bookmark.url)
        );
        return;
    }
    let display_address = scterra::navigation::display_address(&bookmark.url);
    let suffix = if path.is_empty() {
        String::new()
    } else {
        format!(" · {}", escape(path))
    };
    let _ = write!(
        out,
        "<li class=\"bookmark-row\"><div><a href=\"{}\">{}</a><small>{}{suffix}</small></div>",
        escape(&bookmark.url),
        escape(title),
        escape(&display_address)
    );
    if !private {
        let remove = action("remove", &[("id", &id)]);
        let folder = bookmark.group_id.map(|id| id.to_string());
        let mut params = vec![("edit", id.as_str())];
        if let Some(folder) = &folder {
            params.push(("folder", folder));
        }
        let edit = make_url(PAGE, &params);
        let _ = write!(
            out,
            "<div class=\"bookmark-row-actions\"><a href=\"{}\">Edit</a> <a href=\"{}\">Remove</a>",
            escape(&edit),
            escape(&remove)
        );
        if !tree.is_empty() {
            out.push_str("<details><summary>Move to folder</summary>");
            move_form(out, "move-bookmark", bookmark.id, bookmark.group_id, tree);
            out.push_str("</details>");
        }
        out.push_str("</div>");
    }
    out.push_str("</li>");
}

fn folder_form(out: &mut String, action: &str, id: Option<u64>, name: &str, label: &str) {
    let id = id.map(|id| id.to_string()).unwrap_or_default();
    let _ = write!(
        out,
        "<form action=\"{CHANGE}\" method=\"get\"><input type=\"hidden\" name=\"action\" value=\"{action}\"><input type=\"hidden\" name=\"id\" value=\"{id}\"><input aria-label=\"Folder name\" name=\"name\" value=\"{}\" placeholder=\"Folder name\" maxlength=\"80\" required><button>{label}</button></form>",
        escape(name)
    );
}

fn move_form(
    out: &mut String,
    action: &str,
    id: u64,
    selected: Option<u64>,
    tree: &[(&BookmarkGroup, usize, String)],
) {
    let mut allowed = true;
    let _ = write!(
        out,
        "<form action=\"{CHANGE}\" method=\"get\"><input type=\"hidden\" name=\"action\" value=\"{action}\"><input type=\"hidden\" name=\"id\" value=\"{id}\"><select name=\"folder\" aria-label=\"Destination folder\"><option value=\"\">Bookmarks bar</option>"
    );
    let mut excluded_depth = None;
    for (group, depth, path) in tree {
        if action == "move-group" && group.id == id {
            excluded_depth = Some(*depth);
            allowed = false;
        } else if excluded_depth.is_some_and(|limit| *depth <= limit) {
            excluded_depth = None;
            allowed = true;
        }
        if allowed {
            let selected = if selected == Some(group.id) {
                " selected"
            } else {
                ""
            };
            let _ = write!(
                out,
                "<option value=\"{}\"{selected}>{}</option>",
                group.id,
                escape(path)
            );
        }
    }
    out.push_str("</select><button>Move</button></form>");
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
        let mut bookmarks = profile.data.library.bookmarks.clone();
        bookmarks.import_many(
            profile
                .data
                .bookmarks
                .iter()
                .filter(|bookmark| is_web(&bookmark.url))
                .map(|bookmark| (bookmark.url.as_str(), bookmark.title.as_str())),
            0,
        );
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
        let confirmed = if let Ok(mut confirmations) = confirmations().lock() {
            confirmations
                .retain(|_, started| started.elapsed() < scterra::confirm_button::CONFIRM_WINDOW);
            if confirmations.remove(&token).is_some() {
                true
            } else {
                confirmations.insert(token.clone(), Instant::now());
                false
            }
        } else {
            return;
        };
        if confirmed {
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
        }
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
    let mut destination = PAGE.to_owned();
    let mut failed = false;
    let item = parameter(route, "id").parse::<u64>().ok();
    let parent = parameter(route, "folder").parse::<u64>().ok();
    let name: String = parameter(route, "name").trim().chars().take(80).collect();
    if let Ok(mut profile) = profile.lock() {
        if profile.is_private() {
            return;
        }
        profile.update_bookmarks(|bookmarks| match (action.as_str(), item) {
            ("add-group", parent) if !name.is_empty() => {
                if let Some(group) = bookmarks.add_group(&name, parent) {
                    destination = make_url(PAGE, &[("folder", &group.to_string())]);
                }
            }
            ("rename-group", Some(id)) if !name.is_empty() => {
                bookmarks.rename_group(id, &name);
                destination = make_url(PAGE, &[("folder", &id.to_string())]);
            }
            ("remove-group", Some(id)) => bookmarks.remove_group(id),
            ("move-group", Some(id)) => {
                bookmarks.move_group(id, parent);
                destination = make_url(PAGE, &[("folder", &id.to_string())]);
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
        destination = make_url(PAGE, &[("result", "invalid-edit")]);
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

pub(super) fn render_import(route: &Url) -> String {
    let mut out = String::from("<h2>Import from another browser</h2><ul>");
    let locations = import_locations();
    let available = library::available_import_sources(&locations);
    if available.is_empty() {
        out.push_str("<li>No other browsers found on this computer</li>");
    }
    for location in available {
        let url = make_url("sc://settings/change", &[("import", location.id)]);
        let details = if parameter(route, "imported") == location.id {
            match (
                parameter(route, "bookmarks").parse::<usize>(),
                parameter(route, "history").parse::<usize>(),
            ) {
                (Ok(bookmarks), Ok(history)) => {
                    format!("Added {bookmarks} bookmarks and {history} history entries")
                }
                _ => "Could not read this browser profile.".into(),
            }
        } else {
            "Bookmarks and history. Passwords are not imported.".into()
        };
        let _ = write!(
            out,
            "<li><div><strong>{}</strong><small>{}</small></div><a href=\"{}\">Import</a></li>",
            escape(location.name),
            escape(&details),
            escape(&url)
        );
    }
    out.push_str("</ul>");
    out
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
            ),
        )
    } else {
        let notice = match imported {
            Some((_, _, true)) => "empty-file",
            Some((0, 0, _)) => "no-new",
            Some(_) => "imported",
            None => "invalid",
        };
        ("bookmarks", make_url(PAGE, &[("result", notice)]))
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
        let entries = [
            LibraryBookmark {
                id: 1,
                url: "https://gone.example/".into(),
                title: "Gone".into(),
                created_at: 0,
                group_id: None,
                position: 0,
                icon: None,
            },
            LibraryBookmark {
                id: 2,
                url: "https://uncertain.example/".into(),
                title: "Uncertain".into(),
                created_at: 0,
                group_id: None,
                position: 1,
                icon: None,
            },
        ];
        checks().lock().unwrap().push((
            token.into(),
            Some(vec![
                LinkCheck {
                    url: entries[0].url.clone(),
                    state: LinkState::Dead,
                    status: Some(404),
                },
                LinkCheck {
                    url: entries[1].url.clone(),
                    state: LinkState::Unknown,
                    status: None,
                },
            ]),
        ));
        let route = Url::parse(&format!("{PAGE}?tidy=1&check={token}")).unwrap();
        let mut html = String::new();
        render_link_checks(&mut html, &route, &entries, &[]);
        assert!(html.contains("Gone"));
        assert!(html.contains("action=remove"));
        assert!(!html.contains("Uncertain"));
        assert!(html.contains("1 page did not give a definite answer"));
        checks().lock().unwrap().retain(|(key, _)| key != token);
    }
}
