use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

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
    let filename = format!("{}.htm", page_file_name(&page.title, &page.url));
    let mut filters = CefStringList::new();
    filters.append("Web page, HTML only|.htm");
    host.run_file_dialog(
        FileDialogMode::SAVE,
        Some(&CefString::from("Save page")),
        Some(&CefString::from(filename.as_str())),
        Some(&mut filters),
        Some(&mut SaveFile::new(id, tab, page.url)),
    );
}

wrap_run_file_dialog_callback! {
    struct SaveFile { window: WindowId, tab: TabId, address: String }

    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, paths: Option<&mut CefStringList>) {
            let (Some(window), Some(path)) = (state(self.window), selected_path(paths)) else { return };
            if !path.is_absolute() || path.extension().and_then(|extension| extension.to_str())
                .is_none_or(|extension| !extension.eq_ignore_ascii_case("htm") && !extension.eq_ignore_ascii_case("html"))
            {
                return;
            }
            let view = window.borrow().tabs.iter()
                .find(|tab| tab.id == self.tab && tab.saved.url == self.address)
                .and_then(|tab| tab.view.clone());
            if let Some(frame) = view.and_then(|view| view.browser()).and_then(|browser| browser.main_frame()) {
                frame.source(Some(&mut SaveSource::new(path)));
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
