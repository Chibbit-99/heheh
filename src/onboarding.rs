//! The onboarding checklist, state transitions and profile-backed storage.
//! The caller decides when onboarding runs; there is no desktop wiring here.

use std::io;

use serde::Serialize;
use serde_json::Value;

use crate::profile::Profile;

pub const SHOW_KEY: &str = "onboarding:show";
pub const DONE_KEY: &str = "onboarding:done";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GettingStartedId {
    Assistant,
    Brief,
    Split,
    Palette,
    Customise,
}

impl GettingStartedId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Assistant => "assistant",
            Self::Brief => "brief",
            Self::Split => "split",
            Self::Palette => "palette",
            Self::Customise => "customise",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        GETTING_STARTED
            .iter()
            .map(|item| item.id)
            .find(|id| id.as_str() == value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChecklistItem {
    pub id: GettingStartedId,
    pub title: &'static str,
    pub detail: &'static str,
    pub action: &'static str,
    pub shortcut: Option<&'static str>,
}

pub const GETTING_STARTED: [ChecklistItem; 5] = [
    ChecklistItem {
        id: GettingStartedId::Assistant,
        title: "Ask about any page",
        detail: "The assistant reads the page beside you and answers questions about it.",
        action: "Open the assistant",
        shortcut: Some("Ctrl Shift A"),
    },
    ChecklistItem {
        id: GettingStartedId::Brief,
        title: "Get a brief every morning",
        detail: "scAI researches a topic at a time you pick, like the latest AI news at 8:00.",
        action: "Set one up",
        shortcut: None,
    },
    ChecklistItem {
        id: GettingStartedId::Split,
        title: "Two tabs side by side",
        detail: "Split view puts two pages next to each other, with a divider to drag.",
        action: "Try split view",
        shortcut: None,
    },
    ChecklistItem {
        id: GettingStartedId::Palette,
        title: "Do anything from the keyboard",
        detail: "The command palette finds tabs, settings and actions as you type.",
        action: "Open the palette",
        shortcut: Some("Ctrl K"),
    },
    ChecklistItem {
        id: GettingStartedId::Customise,
        title: "Make this page yours",
        detail: "Add widgets like notes, a calendar or your reading list, and a picture.",
        action: "Customise",
        shortcut: None,
    },
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OnboardingState {
    pub show: bool,
    pub done: Vec<GettingStartedId>,
}

/// Only a stored boolean true shows the checklist. A malformed saved list
/// reads as empty; unknown entries are omitted without reordering valid ones.
pub fn onboarding_state(show: Option<&Value>, done: Option<&Value>) -> OnboardingState {
    let show = show.and_then(Value::as_bool) == Some(true);
    let done = done
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str().and_then(GettingStartedId::parse))
        .collect();
    OnboardingState { show, done }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnboardingWrite {
    Shown(bool),
    Done(Vec<GettingStartedId>),
}

impl OnboardingWrite {
    pub fn into_key_value(self) -> (&'static str, Value) {
        match self {
            Self::Shown(show) => (SHOW_KEY, Value::Bool(show)),
            Self::Done(ids) => (
                DONE_KEY,
                Value::Array(
                    ids.into_iter()
                        .map(|id| Value::String(id.as_str().to_owned()))
                        .collect(),
                ),
            ),
        }
    }
}

/// Run at the end of first-run onboarding, not every startup. Respect any
/// existing value, including false or null, rather than showing the list again.
pub fn begin_onboarding(saved_show: Option<&Value>) -> Option<OnboardingWrite> {
    saved_show.is_none().then_some(OnboardingWrite::Shown(true))
}

pub fn set_onboarding_shown(show: bool) -> OnboardingWrite {
    OnboardingWrite::Shown(show)
}

pub fn mark_onboarding_done(
    saved_done: Option<&Value>,
    id: GettingStartedId,
) -> Option<OnboardingWrite> {
    let mut done = onboarding_state(None, saved_done).done;
    if done.contains(&id) {
        return None;
    }
    done.push(id);
    Some(OnboardingWrite::Done(done))
}

/// Key/value adapter for the onboarding checklist in a caller-supplied profile.
/// An explicit mutation uses the profile's normal flush boundary; private
/// profiles keep their values in memory.
pub struct Onboarding<'a> {
    profile: &'a mut Profile,
}

impl<'a> Onboarding<'a> {
    pub fn new(profile: &'a mut Profile) -> Self {
        Self { profile }
    }

    pub fn state(&self) -> OnboardingState {
        let values = &self.profile.data.library.values;
        onboarding_state(values.get(SHOW_KEY), values.get(DONE_KEY))
    }

    /// Returns true if a new visibility choice was saved.
    pub fn begin(&mut self) -> io::Result<bool> {
        let write = begin_onboarding(self.profile.data.library.values.get(SHOW_KEY));
        self.save_if_changed(write)
    }

    pub fn set_shown(&mut self, show: bool) -> io::Result<()> {
        self.save(set_onboarding_shown(show))
    }

    /// Returns true if the checklist item was newly recorded.
    pub fn mark(&mut self, id: GettingStartedId) -> io::Result<bool> {
        let write = mark_onboarding_done(self.profile.data.library.values.get(DONE_KEY), id);
        self.save_if_changed(write)
    }

    fn save_if_changed(&mut self, write: Option<OnboardingWrite>) -> io::Result<bool> {
        let Some(write) = write else {
            return Ok(false);
        };
        self.save(write)?;
        Ok(true)
    }

    fn save(&mut self, write: OnboardingWrite) -> io::Result<()> {
        let (key, value) = write.into_key_value();
        let values = &mut self.profile.data.library.values;
        let previous = values.get(key).cloned();
        values.set(key, value);
        self.profile.changed();
        if let Err(error) = self.profile.flush() {
            // Keep failed changes from making a retry look like a no-op.
            let values = &mut self.profile.data.library.values;
            if let Some(previous) = previous {
                values.set(key, previous);
            } else {
                values.delete(key);
            }
            return Err(error);
        }
        Ok(())
    }
}
