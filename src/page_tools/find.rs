//! Window-local find-bar state, matching the original FindBar's lifetime.
//! Text and match-case survive close/tab changes; visibility and counts do not.
use crate::tab_tools::tabs::TabId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindRequest {
    pub tab: TabId,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindBar {
    active: Option<TabId>,
    pub open: bool,
    pub text: String,
    pub match_case: bool,
    pub result: Option<(i32, i32)>,
    pending: Option<FindRequest>,
}

impl FindBar {
    pub fn active(&self) -> Option<TabId> {
        self.active
    }

    pub fn pending_for(&self, tab: TabId) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|request| request.tab == tab)
    }

    /// Returns true when a waiting cross-tab request should start a new search.
    pub fn activate(&mut self, tab: TabId) -> bool {
        if self.active != Some(tab) {
            self.active = Some(tab);
            self.close();
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|request| request.tab == tab)
        {
            let request = self.pending.take().unwrap();
            self.open_with(Some(request.text));
            true
        } else {
            false
        }
    }

    pub fn request(&mut self, request: FindRequest) -> bool {
        if self.active == Some(request.tab) {
            self.open_with(Some(request.text));
            true
        } else {
            self.pending = Some(request);
            false
        }
    }

    pub fn open_with(&mut self, text: Option<String>) {
        self.open = true;
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.set_text(text);
        }
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        if self.text.is_empty() {
            self.result = None;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.result = None;
    }

    pub fn forget(&mut self, tab: TabId) {
        if self
            .pending
            .as_ref()
            .is_some_and(|request| request.tab == tab)
        {
            self.pending = None;
        }
    }

    /// CEF may deliver results after StopFinding or for a now-background tab.
    pub fn receive(&mut self, tab: TabId, ordinal: i32, count: i32) -> bool {
        if !self.open || self.text.is_empty() || self.active != Some(tab) {
            return false;
        }
        self.result = Some((ordinal.max(0), count.max(0)));
        true
    }
}
