use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use cef::*;
use scterra::{
    navigation::is_web,
    omnibox::{self, Scope},
    page_tools::find::FindRequest,
    tab_text::find_tab_text,
    tab_tools::tabs::{MIN_TAB_TEXT_QUERY, TabTextMatch},
};

use super::{
    BrowserWindow, Command, TabId, WindowId, activate, active_chrome, browser, enqueue, focus_page,
    state, suggest,
};

#[derive(Default)]
pub(super) struct TextSearch {
    input: String,
    revision: u64,
    pending: usize,
    collecting: bool,
    pub(super) hits: BTreeMap<TabId, TabTextMatch>,
}

impl TextSearch {
    pub(super) fn collecting(&self) -> bool {
        self.collecting
    }
}

fn host(window: &BrowserWindow, tab: TabId) -> Option<BrowserHost> {
    let view = window
        .borrow()
        .tabs
        .iter()
        .find(|item| item.id == tab)?
        .view
        .clone()?;
    view.browser()?.host()
}

/// Called for every active-tab change, including closing a tab and workspace switches.
/// Consumes a pending request only after its target becomes the active tab.
pub(super) fn tab_changed(window: &BrowserWindow) -> bool {
    let (previous, active, pending) = {
        let mut state = window.borrow_mut();
        let previous = state.find_bar.active();
        let active = state.active;
        let pending = state.find_bar.activate(active);
        (previous, active, pending)
    };
    if previous != Some(active) {
        if let Some(host) = previous.and_then(|tab| host(window, tab)) {
            host.stop_finding(1);
        }
        if let Some(chrome) = active_chrome(window) {
            chrome.show_find(false);
        }
        trace(window, "tab");
    }
    pending
}

pub(super) fn show(window: &BrowserWindow, search: bool) {
    let text = {
        let mut state = window.borrow_mut();
        state.find_bar.open_with(None);
        state.find_bar.text.clone()
    };
    if let Some(chrome) = active_chrome(window) {
        chrome.find.set_text(Some(&CefString::from(text.as_str())));
        chrome.show_find(true);
    }
    trace(window, "open");
    if search && !text.is_empty() {
        query(window, &text, true, false);
    }
}

pub(super) fn open_in_tab(window: &BrowserWindow, tab: TabId, text: String) {
    let immediate = {
        let mut state = window.borrow_mut();
        if !state.tabs.iter().any(|item| item.id == tab) {
            return;
        }
        state.find_bar.request(FindRequest { tab, text })
    };
    if immediate {
        show(window, true);
    } else {
        activate(window, tab);
    }
}

pub(super) fn close(window: &BrowserWindow) {
    // Invalidate results before calling CEF: StopFinding may itself cause a callback.
    window.borrow_mut().find_bar.close();
    if let Some(host) = browser(window).and_then(|browser| browser.host()) {
        host.stop_finding(1);
    }
    if let Some(chrome) = active_chrome(window) {
        chrome.show_find(false);
    }
    trace(window, "close");
    focus_page(window);
}

pub(super) fn query(window: &BrowserWindow, text: &str, forward: bool, next: bool) {
    let match_case = {
        let mut state = window.borrow_mut();
        state.find_bar.set_text(text.into());
        state.find_bar.match_case
    };
    if let Some(chrome) = active_chrome(window) {
        chrome.find_result(window.borrow().find_bar.result);
    }
    if let Some(host) = browser(window).and_then(|browser| browser.host()) {
        if text.is_empty() {
            host.stop_finding(1);
        } else {
            // CEF 158 forwards the last flag to Chromium's `find_match`.
            // Passing false performs a count-only search (ordinal stays zero),
            // even for a new query. Reset the session explicitly for a new
            // search, then request an active match for both initial/next calls.
            if !next {
                host.stop_finding(1);
            }
            host.find(
                Some(&CefString::from(text)),
                i32::from(forward),
                i32::from(match_case),
                1,
            );
        }
    }
}

pub(super) fn result(
    window: &BrowserWindow,
    tab: TabId,
    identifier: i32,
    ordinal: i32,
    count: i32,
) {
    let counts = {
        let mut state = window.borrow_mut();
        if std::env::var_os("SCB_E2E_FIND").is_some() {
            eprintln!(
                "SCB_FIND callback id={identifier} raw_ordinal={ordinal} raw_count={count} active={} open={} has_query={}",
                state.find_bar.active() == Some(tab),
                state.find_bar.open,
                !state.find_bar.text.is_empty()
            );
        }
        if !state.find_bar.receive(tab, identifier, ordinal, count) {
            return;
        }
        state.find_bar.result
    };
    if let Some(chrome) = active_chrome(window) {
        chrome.find_result(counts);
    }
    trace(window, "result");
}

pub(super) fn loaded(window: &BrowserWindow, tab: TabId) {
    if window.borrow().active == tab {
        trace(window, "loaded");
    }
    let query = {
        let state = window.borrow();
        (state.active == tab && state.find_bar.open).then(|| state.find_bar.text.clone())
    };
    if let Some(text) = query.filter(|text| !text.is_empty()) {
        self::query(window, &text, true, false);
    }
}

/// Only counts and control state are logged, never the query or page text.
/// This opt-in diagnostic lets the X11 smoke test assert the real CEF result.
fn trace(window: &BrowserWindow, event: &str) {
    if std::env::var_os("SCB_E2E_FIND").is_none() {
        return;
    }
    let state = window.borrow();
    let (ordinal, total) = state.find_bar.result.unwrap_or((-1, -1));
    let (visible, label, can_move) = state
        .chrome
        .as_ref()
        .map_or((false, String::new(), false), |chrome| {
            chrome.find_feedback()
        });
    eprintln!(
        "SCB_FIND {event} visible={visible} case={} ordinal={ordinal} total={total} move={can_move} label={label}",
        state.find_bar.match_case
    );
}

/// Body text is read only for explicit tab searches, from at most 60 already
/// loaded tabs in this window. It is never persisted or sent to a server.
pub(super) fn search_changed(window: &BrowserWindow, input: &str) {
    let (id, revision) = {
        let mut state = window.borrow_mut();
        if state.text_search.input == input {
            return;
        }
        state.text_search.input = input.into();
        state.text_search.revision = state.text_search.revision.wrapping_add(1);
        state.text_search.hits.clear();
        state.text_search.collecting = false;
        (state.id, state.text_search.revision)
    };
    if let Some((Scope::Tabs, query)) = omnibox::scope_from_input(input)
        && query.trim().encode_utf16().count() >= MIN_TAB_TEXT_QUERY
    {
        post_delayed_task(ThreadId::UI, Some(&mut ReadTabText::new(id, revision)), 150);
    }
}

#[derive(Clone)]
pub(super) struct TextReply {
    tab: TabId,
    url: String,
    revision: u64,
    hit: Option<TabTextMatch>,
}

pub(super) fn text_reply(window: &BrowserWindow, reply: TextReply) {
    let finished = {
        let mut state = window.borrow_mut();
        if state.text_search.revision != reply.revision || !state.text_search.collecting {
            return;
        }
        if state
            .tabs
            .iter()
            .any(|tab| tab.id == reply.tab && tab.saved.url == reply.url)
            && let Some(hit) = reply.hit
        {
            state.text_search.hits.insert(reply.tab, hit);
        }
        state.text_search.pending = state.text_search.pending.saturating_sub(1);
        state.text_search.pending == 0
    };
    if finished {
        publish(window, reply.revision);
    }
}

fn publish(window: &BrowserWindow, revision: u64) {
    let input = {
        let mut state = window.borrow_mut();
        if state.text_search.revision != revision || !state.text_search.collecting {
            return;
        }
        state.text_search.collecting = false;
        state.text_search.input.clone()
    };
    if active_chrome(window).is_none_or(|chrome| chrome.address.has_focus() == 0) {
        return;
    }
    // Present one stable, ordered result list, not one update per answering tab.
    suggest(window, &input, false);
    if std::env::var_os("SCB_E2E_FIND").is_some() {
        eprintln!("SCB_TAB_TEXT ready");
    }
}

wrap_task! {
    struct FinishTabText { window: WindowId, revision: u64 }
    impl Task {
        fn execute(&self) {
            if let Some(window) = state(self.window) { publish(&window, self.revision); }
        }
    }
}

wrap_task! {
    struct ReadTabText { window: WindowId, revision: u64 }

    impl Task {
        fn execute(&self) {
            let Some(window) = state(self.window) else { return };
            if active_chrome(&window).is_none_or(|chrome| chrome.address.has_focus() == 0) {
                return;
            }
            let (query, frames) = {
                let state = window.borrow();
                if state.text_search.revision != self.revision { return };
                let Some((Scope::Tabs, query)) = omnibox::scope_from_input(&state.text_search.input) else { return };
                let frames = state.tabs.iter().filter(|tab| is_web(&tab.saved.url) || tab.saved.url.starts_with("file:"))
                    .filter_map(|tab| Some((tab.id, tab.saved.url.clone(), tab.view.as_ref()?.browser()?.main_frame()?)))
                    .take(60).collect::<Vec<_>>();
                (query.to_owned(), frames)
            };
            {
                let mut state = window.borrow_mut();
                state.text_search.pending = frames.len();
                state.text_search.collecting = true;
            }
            post_delayed_task(ThreadId::UI, Some(&mut FinishTabText::new(self.window, self.revision)), 800);
            let deadline = Instant::now() + Duration::from_millis(800);
            for (tab, url, frame) in frames {
                frame.text(Some(&mut PageText::new(self.window, tab, url, self.revision, query.clone(), deadline)));
            }
        }
    }
}

wrap_string_visitor! {
    struct PageText { window: WindowId, tab: TabId, url: String, revision: u64, query: String, deadline: Instant }

    impl CefStringVisitor {
        fn visit(&self, text: Option<&CefString>) {
            if Instant::now() > self.deadline { return };
            let hit = text.and_then(|text| find_tab_text(self.tab, &text.to_string(), &self.query));
            enqueue(self.window, Command::TabTextResult(TextReply { tab: self.tab, url: self.url.clone(), revision: self.revision, hit }));
        }
    }
}
