use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::{self, Write},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
};

use base64::Engine;
use cef::*;
use scterra::{navigation::is_web, page_tools::save::page_file_name};
use url::Url;

use super::{BrowserWindow, Command, TabId, WindowId, active_saved, browser, enqueue, state};

pub fn open(window: &BrowserWindow) {
    let Some(host) = browser(window).and_then(|browser| browser.host()) else {
        return;
    };
    let id = window.borrow().id;
    host.run_file_dialog(
        FileDialogMode::OPEN,
        Some(&CefString::from("Open file")),
        None,
        None,
        Some(&mut OpenFile::new(id)),
    );
}

wrap_run_file_dialog_callback! {
    struct OpenFile { window: WindowId }

    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, paths: Option<&mut CefStringList>) {
            let Some(path) = selected_path(paths) else { return };
            if path.is_file() && let Ok(address) = Url::from_file_path(&path) {
                enqueue(self.window, Command::Go(address.into()));
            }
        }
    }
}

pub(super) fn selected_path(paths: Option<&mut CefStringList>) -> Option<PathBuf> {
    let raw: *mut sys::_cef_string_list_t = paths?.into();
    CefStringList::from(raw)
        .into_iter()
        .next()
        .map(PathBuf::from)
}

pub fn save_html(window: &BrowserWindow) {
    choose_save(window, false);
}
pub fn save_mhtml(window: &BrowserWindow) {
    choose_save(window, true);
}

/// Capture the rendered viewport, not HTML source or an unauthenticated re-fetch.
/// The screenshot is kept only at the path explicitly chosen by the user.
pub fn screenshot(window: &BrowserWindow) {
    let page = active_saved(window);
    if !is_web(&page.url) {
        return;
    }
    let Some(host) = browser(window).and_then(|browser| browser.host()) else {
        return;
    };
    let (id, tab) = {
        let window = window.borrow();
        (window.id, window.active)
    };
    let filename = format!("{}.png", page_file_name(&page.title, &page.url));
    let mut filters = CefStringList::new();
    filters.append("PNG image|.png");
    host.run_file_dialog(
        FileDialogMode::SAVE,
        Some(&CefString::from("Save screenshot")),
        Some(&CefString::from(filename.as_str())),
        Some(&mut filters),
        Some(&mut ScreenshotFile::new(id, tab, page.url)),
    );
}
wrap_run_file_dialog_callback! {
    struct ScreenshotFile { window: WindowId, tab: TabId, address: String }
    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, paths: Option<&mut CefStringList>) {
            let (Some(window), Some(path)) = (state(self.window), selected_path(paths)) else { return };
            if !path.is_absolute() || !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("png")) { return; }
            let view = window.borrow().tabs.iter()
                .find(|tab| tab.id == self.tab && tab.saved.url == self.address)
                .and_then(|tab| tab.view.clone());
            if let Some(browser) = view.and_then(|view| view.browser()) {
                capture(browser, self.address.clone(), path, Capture::Png);
            }
        }
    }
}

fn choose_save(window: &BrowserWindow, mhtml: bool) {
    let page = active_saved(window);
    if !is_web(&page.url) {
        return;
    }
    let Some(host) = browser(window).and_then(|browser| browser.host()) else {
        return;
    };
    let (id, tab) = {
        let window = window.borrow();
        (window.id, window.active)
    };
    let filename = format!(
        "{}.{}",
        page_file_name(&page.title, &page.url),
        if mhtml { "mhtml" } else { "html" }
    );
    let filename = directories::UserDirs::new()
        .and_then(|dirs| dirs.download_dir().map(|path| path.join(&filename)))
        .unwrap_or_else(|| PathBuf::from(filename));
    let mut filters = CefStringList::new();
    if mhtml {
        filters.append("Web archive, single file|.mhtml;.mht");
        filters.append("Web page, complete|.html");
    } else {
        filters.append("Web page, complete|.html");
        filters.append("Web archive, single file|.mhtml;.mht");
    }
    filters.append("Web page, HTML only|.htm");
    host.run_file_dialog(
        FileDialogMode::SAVE,
        Some(&CefString::from("Save page")),
        Some(&CefString::from(filename.to_string_lossy().as_ref())),
        Some(&mut filters),
        Some(&mut SaveFile::new(id, tab, page.url)),
    );
}

wrap_run_file_dialog_callback! {
    struct SaveFile { window: WindowId, tab: TabId, address: String }

    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, paths: Option<&mut CefStringList>) {
            let (Some(window), Some(path)) = (state(self.window), selected_path(paths)) else { return };
            if !path.is_absolute() { return; }
            let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_ascii_lowercase();
            if std::env::var_os("SCB_E2E_FIND").is_some() { eprintln!("SCB_SAVE chosen format={extension}"); }
            if !matches!(extension.as_str(), "htm" | "html" | "mht" | "mhtml") { return; }
            let view = window.borrow().tabs.iter()
                .find(|tab| tab.id == self.tab && tab.saved.url == self.address)
                .and_then(|tab| tab.view.clone());
            if let Some(browser) = view.and_then(|view| view.browser()) {
                if matches!(extension.as_str(), "mht" | "mhtml") {
                    capture_snapshot(browser, self.address.clone(), path);
                } else if extension == "html" {
                    capture(browser, self.address.clone(), path, Capture::HtmlComplete);
                } else if let Some(frame) = browser.main_frame() {
                    frame.source(Some(&mut SaveSource::new(path)));
                }
            }
        }
    }
}

wrap_string_visitor! {
    struct SaveSource { path: PathBuf }

    impl CefStringVisitor {
        fn visit(&self, source: Option<&CefString>) {
            let Some(source) = source.map(CefString::to_string).filter(|source| !source.is_empty()) else {
                return;
            };
            let path = self.path.clone();
            std::thread::spawn(move || {
                if let Err(error) = write_html(&path, &source) {
                    eprintln!("Could not save this page: {error}");
                }
            });
        }
    }
}

fn write_html(path: &Path, source: &str) -> io::Result<()> {
    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut output = tempfile::NamedTempFile::new_in(directory)?;
    output.write_all(b"\xef\xbb\xbf")?;
    output.write_all(source.as_bytes())?;
    output.persist(path)?;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Capture {
    Png,
    Mhtml,
    HtmlComplete,
}

struct Snapshot {
    browser: Browser,
    address: String,
    path: PathBuf,
    message: i32,
    _registration: Option<Registration>,
    kind: Capture,
}
type SnapshotOperation = Rc<RefCell<Snapshot>>;
thread_local! {
    static SNAPSHOTS: RefCell<BTreeMap<i32, SnapshotOperation>> = const { RefCell::new(BTreeMap::new()) };
}

fn capture_snapshot(browser: Browser, address: String, path: PathBuf) {
    capture(browser, address, path, Capture::Mhtml);
}
fn capture(browser: Browser, address: String, path: PathBuf, kind: Capture) {
    let png = kind == Capture::Png;
    let id = browser.identifier();
    if SNAPSHOTS.with(|operations| operations.borrow().contains_key(&id)) {
        return;
    }
    let Some(host) = browser.host() else { return };
    let operation = Rc::new(RefCell::new(Snapshot {
        browser,
        address,
        path,
        message: 0,
        _registration: None,
        kind,
    }));
    let Some(registration) = host.add_dev_tools_message_observer(Some(&mut SnapshotObserver::new(
        Rc::downgrade(&operation),
    ))) else {
        return;
    };
    operation.borrow_mut()._registration = Some(registration);
    SNAPSHOTS.with(|operations| {
        operations.borrow_mut().insert(id, operation.clone());
    });
    let Some(mut params) = dictionary_value_create() else {
        finish_snapshot(&operation);
        return;
    };
    params.set_string(
        Some(&CefString::from("format")),
        Some(&CefString::from(if png { "png" } else { "mhtml" })),
    );
    if png {
        params.set_bool(Some(&CefString::from("captureBeyondViewport")), 0);
    }
    let message = host.execute_dev_tools_method(
        0,
        Some(&CefString::from(if png {
            "Page.captureScreenshot"
        } else {
            "Page.captureSnapshot"
        })),
        Some(&mut params),
    );
    operation.borrow_mut().message = message;
    if std::env::var_os("SCB_E2E_FIND").is_some() {
        eprintln!("SCB_SAVE capture message={message}");
    }
    if message == 0 {
        finish_snapshot(&operation);
        return;
    }
    post_delayed_task(
        ThreadId::UI,
        Some(&mut SnapshotTimeout::new(Rc::downgrade(&operation))),
        30_000,
    );
}

fn finish_snapshot(operation: &SnapshotOperation) {
    let id = {
        let mut snapshot = operation.borrow_mut();
        snapshot.message = 0; // Ignore duplicate results or navigation-raced responses.
        snapshot.browser.identifier()
    };
    // Releasing an observer from inside its own callback can re-enter CEF.
    post_task(
        ThreadId::UI,
        Some(&mut FinishSnapshot::new(id, Rc::downgrade(operation))),
    );
}

pub(super) fn forget(id: i32) {
    let operation = SNAPSHOTS.with(|operations| operations.borrow().get(&id).cloned());
    if let Some(operation) = operation {
        finish_snapshot(&operation);
    }
}
wrap_task! {
    struct FinishSnapshot { id: i32, operation: Weak<RefCell<Snapshot>> }
    impl Task {
        fn execute(&self) {
            let Some(operation) = self.operation.upgrade() else { return };
            let retired = SNAPSHOTS.with(|operations| {
                let mut operations = operations.borrow_mut();
                if operations.get(&self.id).is_some_and(|current| Rc::ptr_eq(current, &operation)) {
                    operations.remove(&self.id)
                } else { None }
            });
            // No map borrow is held if native observer disposal re-enters us.
            drop(retired);
        }
    }
}
wrap_task! {
    struct SnapshotTimeout { operation: Weak<RefCell<Snapshot>> }
    impl Task {
        fn execute(&self) {
            if let Some(operation) = self.operation.upgrade() { finish_snapshot(&operation); }
        }
    }
}
wrap_dev_tools_message_observer! {
    struct SnapshotObserver { operation: Weak<RefCell<Snapshot>> }
    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(&self, _browser: Option<&mut Browser>, id: i32, success: i32, data: Option<&[u8]>) {
            let Some(operation) = self.operation.upgrade() else { return };
            if operation.borrow().message != id || id == 0 { return; }
            finish_snapshot(&operation);
            let operation = operation.borrow();
            if std::env::var_os("SCB_E2E_FIND").is_some() { eprintln!("SCB_SAVE result success={success} bytes={}", data.map_or(0, |data| data.len())); }
            if success == 0 || operation.browser.is_valid() == 0
                || operation.browser.main_frame().is_none_or(|frame| CefString::from(&frame.url()).to_string() != operation.address)
            { return; }
            // Snapshot results contain embedded subresources; cap before parsing.
            let Some(data) = data.filter(|data| data.len() <= 128 * 1024 * 1024) else { return };
            let Ok(value) = serde_json::from_slice::<serde_json::Value>(data) else { return };
            let Some(snapshot) = value.get("data").and_then(serde_json::Value::as_str).filter(|value| !value.is_empty()) else { return };
            let path = operation.path.clone();
            let complete = operation.kind == Capture::HtmlComplete;
            let snapshot = if operation.kind == Capture::Png {
                let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(snapshot) else { return };
                if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") { return; }
                bytes
            } else { snapshot.as_bytes().to_vec() };
            std::thread::spawn(move || {
                let result = (|| -> io::Result<()> {
                    if complete {
                        return scterra::page_tools::complete_save::write_complete(&path, std::str::from_utf8(&snapshot).map_err(|_| io::ErrorKind::InvalidData)?).map(|_| ());
                    }
                    let directory = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
                    let mut output = tempfile::NamedTempFile::new_in(directory)?;
                    output.write_all(&snapshot)?;
                    output.as_file().sync_all()?;
                    output.persist(path)?;
                    Ok(())
                })();
                if std::env::var_os("SCB_E2E_FIND").is_some() { eprintln!("SCB_SAVE write success={}", result.is_ok()); }
                if let Err(error) = result { eprintln!("Could not save captured page: {error}"); }
            });
        }
    }
}

pub(super) fn shutdown() {
    SNAPSHOTS.with(|operations| {
        let retired = std::mem::take(&mut *operations.borrow_mut());
        drop(retired);
    });
}
