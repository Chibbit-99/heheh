//! Presentation model and form state for `WorkspaceEditor.tsx` (Shared scope: VPN excluded).

use crate::tab_tools::schedule::WorkspaceSchedule;

pub const WORKSPACE_POPUP_WIDTH: i32 = 296;
pub const WORKSPACE_POPUP_HEIGHT: i32 = 320;
pub const WORKSPACE_NAME_MAX_LENGTH: usize = 40;

/// Monday first, matching `DAYS` in `WorkspaceEditor.tsx`.
pub const WORKSPACE_DAYS: [(u8, &str, &str); 7] = [
    (1, "M", "Monday"),
    (2, "T", "Tuesday"),
    (3, "W", "Wednesday"),
    (4, "T", "Thursday"),
    (5, "F", "Friday"),
    (6, "S", "Saturday"),
    (0, "S", "Sunday"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayButtonView {
    pub day: u8,
    pub letter: &'static str,
    pub aria_label: &'static str,
    pub pressed: bool,
    pub tab_index: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceSavePayload {
    pub id: Option<u64>,
    pub name: String,
    pub focus: bool,
    pub schedule: Option<WorkspaceSchedule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceEditorDraft {
    pub id: Option<u64>,
    pub name: String,
    pub focus: bool,
    pub scheduled: bool,
    pub schedule: WorkspaceSchedule,
    pub can_remove: bool,
}

impl WorkspaceEditorDraft {
    pub fn new_workspace() -> Self {
        Self {
            id: None,
            name: String::new(),
            focus: false,
            scheduled: false,
            schedule: WorkspaceSchedule::default(),
            can_remove: false,
        }
    }

    pub fn existing(
        id: u64,
        name: impl Into<String>,
        focus: bool,
        schedule: Option<WorkspaceSchedule>,
        can_remove: bool,
    ) -> Self {
        Self {
            id: Some(id),
            name: name.into(),
            focus,
            scheduled: schedule.is_some(),
            schedule: schedule.unwrap_or_default(),
            can_remove,
        }
    }

    pub fn toggle_day(&mut self, day: u8) {
        if day > 6 {
            return;
        }
        if let Some(pos) = self.schedule.days.iter().position(|&other| other == day) {
            self.schedule.days.remove(pos);
        } else {
            self.schedule.days.push(day);
        }
    }

    pub fn set_from(&mut self, from: &str) {
        if !from.is_empty() {
            self.schedule.from = from.into();
        }
    }

    pub fn set_to(&mut self, to: &str) {
        if !to.is_empty() {
            self.schedule.to = to.into();
        }
    }

    pub fn schedule_ready(&self) -> bool {
        !self.scheduled
            || (!self.schedule.days.is_empty()
                && self.schedule.from != self.schedule.to
                && self.schedule.is_valid())
    }

    pub fn can_submit(&self) -> bool {
        !self.name.trim().is_empty() && self.schedule_ready()
    }

    pub fn save_payload(&self) -> Option<WorkspaceSavePayload> {
        self.can_submit().then(|| WorkspaceSavePayload {
            id: self.id,
            name: self.name.clone(),
            focus: self.focus,
            schedule: self.scheduled.then(|| self.schedule.clone()),
        })
    }

    pub fn view(&self) -> WorkspaceEditorView {
        let schedule_tab_index = if self.scheduled { 0 } else { -1 };
        let days = WORKSPACE_DAYS.map(|(day, letter, aria_label)| DayButtonView {
            day,
            letter,
            aria_label,
            pressed: self.schedule.days.contains(&day),
            tab_index: schedule_tab_index,
        });
        WorkspaceEditorView {
            dialog_label: if self.id.is_some() {
                "Edit workspace"
            } else {
                "New workspace"
            },
            name_label: "Workspace name",
            name_placeholder: "Work, study, travel…",
            max_length: WORKSPACE_NAME_MAX_LENGTH,
            name: self.name.clone(),
            focus_checked: self.focus,
            focus_hint: "On while this workspace is open",
            scheduled: self.scheduled,
            schedule_hint: "At these hours, then back after",
            schedule_ready: self.schedule_ready(),
            days,
            from: self.schedule.from.clone(),
            to: self.schedule.to.clone(),
            schedule_tab_index,
            can_remove: self.can_remove,
            submit_label: if self.id.is_some() { "Save" } else { "Create" },
            submit_enabled: self.can_submit(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceEditorView {
    pub dialog_label: &'static str,
    pub name_label: &'static str,
    pub name_placeholder: &'static str,
    pub max_length: usize,
    pub name: String,
    pub focus_checked: bool,
    pub focus_hint: &'static str,
    pub scheduled: bool,
    pub schedule_hint: &'static str,
    pub schedule_ready: bool,
    pub days: [DayButtonView; 7],
    pub from: String,
    pub to: String,
    pub schedule_tab_index: i32,
    pub can_remove: bool,
    pub submit_label: &'static str,
    pub submit_enabled: bool,
}
