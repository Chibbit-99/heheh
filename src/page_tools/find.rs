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
    request_id: Option<i32>,
    ordinal: Option<i32>,
    total: Option<i32>,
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
        if self.text != text {
            self.ordinal = None;
            self.total = None;
        }
        self.text = text;
        if self.text.is_empty() {
            self.result = None;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.result = None;
        self.request_id = None;
        self.ordinal = None;
        self.total = None;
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

    /// CEF sends partial updates: -1 means "unchanged", not zero. Ordinal and
    /// total may arrive in separate callbacks, including the final callback.
    pub fn receive(&mut self, tab: TabId, request: i32, ordinal: i32, count: i32) -> bool {
        if !self.open || self.text.is_empty() || self.active != Some(tab) {
            return false;
        }
        if self.request_id.is_some_and(|latest| request < latest) {
            return false;
        }
        if self.request_id != Some(request) {
            self.request_id = Some(request);
            self.ordinal = None;
            self.total = None;
        }
        if ordinal >= 0 {
            self.ordinal = Some(ordinal);
        }
        if count >= 0 {
            self.total = Some(count);
        }
        let Some(total) = self.total else {
            return false;
        };
        let active = if total == 0 {
            0
        } else {
            let Some(active) = self.ordinal.filter(|active| *active > 0) else {
                return false;
            };
            active.min(total)
        };
        self.result = Some((active, total));
        true
    }
}
