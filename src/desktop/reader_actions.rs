use cef::*;
use scterra::{navigation::is_web, page_tools::reader::ReaderArticle};
use url::Url;

use super::{
    BrowserWindow, Command, SharedProfile, TabId, WindowId, active_saved, browser, enqueue, flush,
    load_tab, pages, profile_windows, show_again,
};

pub fn toggle(window: &BrowserWindow) {
    let tab = window.borrow().active;
    let address = active_saved(window).url;
    let Ok(url) = Url::parse(&address) else {
        return;
    };
    if url.scheme() == pages::SCHEME && url.host_str() == Some("reader") {
        let original = pages::parameter(&url, "url");
        if is_web(&original) {
            load_tab(window, tab, &original);
        }
        return;
    }
    if let Some(frame) = browser(window).and_then(|browser| browser.main_frame())
        && is_web(&address)
    {
        let id = window.borrow().id;
        frame.source(Some(&mut ArticleSource::new(id, tab, address)));
    }
}

pub fn show(window: &BrowserWindow, tab: TabId, article: ReaderArticle) {
    if !window
        .borrow()
        .tabs
        .iter()
        .any(|current| current.id == tab && current.saved.url == article.url)
    {
        return;
    }
    let profile = window.borrow().profile.clone();
    let page = profile
        .lock()
        .ok()
        .and_then(|mut profile| profile.reader_articles.store(article));
    if let Some(page) = page {
        load_tab(window, tab, page.as_str());
    }
}

pub(super) fn change(window: &BrowserWindow, _id: TabId, route: &Url) {
    let profile: SharedProfile = window.borrow().profile.clone();
    let changed = profile.lock().is_ok_and(|mut profile| {
        if !profile
            .data
            .settings
            .reader_style
            .apply_query(route.query_pairs())
        {
            return false;
        }
        profile.changed();
        flush(&mut profile);
        true
    });
    if changed {
        for other in profile_windows(&profile) {
            refresh_window(&other);
        }
    }
}

pub(super) fn refresh_window(window: &BrowserWindow) {
    let reader_tabs: Vec<(TabId, String)> = window
        .borrow()
        .tabs
        .iter()
        .filter(|tab| scterra::navigation::is_reader(&tab.saved.url))
        .map(|tab| (tab.id, tab.saved.url.clone()))
        .collect();
    for (tab_id, url) in reader_tabs {
        show_again(window, tab_id, &url);
    }
}

wrap_string_visitor! {
    struct ArticleSource { window: WindowId, tab: TabId, address: String }

    impl CefStringVisitor {
        fn visit(&self, source: Option<&CefString>) {
            let Some(source) = source.map(CefString::to_string) else { return };
            if source.len() > 2 * 1024 * 1024 {
                return;
            }
            let (window, tab, address) = (self.window, self.tab, self.address.clone());
            std::thread::spawn(move || {
                let Ok(url) = Url::parse(&address) else { return };
                let Ok(article) = readability::extractor::extract(&mut source.as_bytes(), &url) else { return };
                if article.text.split_whitespace().count() < 20 {
                    return;
                }
                enqueue(window, Command::ReaderArticle(tab, ReaderArticle {
                    title: article.title,
                    byline: None,
                    html: article.content,
                    url: address,
                }));
            });
        }
    }
}
