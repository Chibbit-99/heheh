//! Isolated state and presentation metadata for a tab-group header.

use std::time::Duration;

pub const FOLD_DELAY: Duration = Duration::from_millis(220);
pub const FOLDED_ICONS: usize = 3;
pub const MAX_NAME_UTF16: usize = 60;
pub const RENAME_LABEL: &str = "Group name";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FinishRename {
    Save,
    Cancel,
}

#[derive(Debug)]
struct Rename {
    original: String,
    draft: String,
}

#[derive(Debug, Default)]
pub struct Header {
    pending_click: Option<Duration>,
    rename: Option<Rename>,
}

impl Header {
    /// Queue a fold for a single click, including keyboard activation (detail 0).
    /// A second click cancels it; the double-click handler separately starts rename.
    pub fn click(&mut self, now: Duration, detail: u32) -> bool {
        self.pending_click = (detail <= 1 && self.rename.is_none()).then_some(now);
        self.pending_click.is_some()
    }

    /// Returns true once when the pending click matures. Use the same monotonic clock as click.
    pub fn poll_fold(&mut self, now: Duration) -> bool {
        let ready = self
            .pending_click
            .and_then(|started| now.checked_sub(started))
            .is_some_and(|elapsed| elapsed >= FOLD_DELAY);
        if ready {
            self.pending_click = None;
        }
        ready
    }

    /// Called for a double-click or when the context menu chooses Rename.
    pub fn begin_rename(&mut self, name: &str) {
        self.pending_click = None;
        self.rename = Some(Rename {
            original: name.to_owned(),
            draft: name.to_owned(),
        });
    }

    pub fn draft(&self) -> Option<&str> {
        self.rename.as_ref().map(|rename| rename.draft.as_str())
    }

    pub fn set_draft(&mut self, draft: &str) {
        if let Some(rename) = &mut self.rename {
            let mut units = 0;
            let end = draft
                .char_indices()
                .find_map(|(offset, ch)| {
                    units += ch.len_utf16();
                    (units > MAX_NAME_UTF16).then_some(offset)
                })
                .unwrap_or(draft.len());
            rename.draft = draft[..end].to_owned();
        }
    }

    /// Save on Enter or blur, cancel on Escape. Emit at most one changed, non-blank name.
    pub fn finish_rename(&mut self, action: FinishRename) -> Option<String> {
        let rename = self.rename.take()?;
        // Match JavaScript trim for Unicode whitespace, including BOM and excluding NEL.
        let draft = rename
            .draft
            .trim_matches(|ch: char| ch == '\u{feff}' || (ch != '\u{0085}' && ch.is_whitespace()));
        (action == FinishRename::Save && !draft.is_empty() && draft != rename.original)
            .then(|| draft.to_owned())
    }
}

/// Exact-name toggling preserves the order of other collapsed groups.
pub fn toggle_collapsed(names: &mut Vec<String>, name: &str) {
    if names.iter().any(|other| other == name) {
        names.retain(|other| other != name);
    } else {
        names.push(name.to_owned());
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Presentation {
    pub expanded: bool,
    pub aria_label: String,
    pub tooltip: String,
    pub preview_count: usize,
    pub preview_overflow: bool,
}

pub fn presentation(name: &str, count: usize, collapsed: bool) -> Presentation {
    let noun = if count == 1 { "tab" } else { "tabs" };
    Presentation {
        expanded: !collapsed,
        aria_label: format!("{name} group, {count} {noun}"),
        tooltip: if collapsed {
            format!("{name}: {count} {noun}")
        } else {
            name.to_owned()
        },
        preview_count: if collapsed {
            count.min(FOLDED_ICONS)
        } else {
            0
        },
        preview_overflow: collapsed && count > FOLDED_ICONS,
    }
}
