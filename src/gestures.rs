use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GestureAction {
    Back,
    Forward,
    Top,
    Bottom,
    Reload,
    Close,
    NewTab,
    Reopen,
}

impl GestureAction {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Reload => "reload",
            Self::Close => "close",
            Self::NewTab => "new-tab",
            Self::Reopen => "reopen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GestureDefinition {
    pub action: GestureAction,
    pub label: &'static str,
    pub path: &'static str,
}

impl GestureDefinition {
    const fn new(action: GestureAction, label: &'static str, path: &'static str) -> Self {
        Self {
            action,
            label,
            path,
        }
    }
}

/// Drawn directions in their original order, for recognition and Settings.
pub const GESTURE_ACTIONS: [GestureDefinition; 8] = [
    GestureDefinition::new(GestureAction::Back, "Back", "L"),
    GestureDefinition::new(GestureAction::Forward, "Forward", "R"),
    GestureDefinition::new(GestureAction::Top, "Scroll to the top", "U"),
    GestureDefinition::new(GestureAction::Bottom, "Scroll to the bottom", "D"),
    GestureDefinition::new(GestureAction::Reload, "Reload", "UD"),
    GestureDefinition::new(GestureAction::Close, "Close tab", "DR"),
    GestureDefinition::new(GestureAction::NewTab, "New tab", "DU"),
    GestureDefinition::new(GestureAction::Reopen, "Reopen closed tab", "UL"),
];

pub fn gesture_from(path: &str) -> Option<GestureAction> {
    GESTURE_ACTIONS
        .iter()
        .find(|entry| entry.path == path)
        .map(|entry| entry.action)
}

pub fn is_gesture_action(value: &str) -> bool {
    GESTURE_ACTIONS
        .iter()
        .any(|entry| entry.action.id() == value)
}

pub fn gesture_arrows(path: &str) -> String {
    let mut arrows = String::new();
    for (index, direction) in path.chars().enumerate() {
        if index != 0 {
            arrows.push(' ');
        }
        arrows.push(match direction {
            'L' => '←',
            'R' => '→',
            'U' => '↑',
            'D' => '↓',
            unknown => unknown,
        });
    }
    arrows
}

/// The original page-preload switch schema. It does not install input hooks
/// or apply any browser policy on its own.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PagePrefs {
    pub global_privacy_control: bool,
    pub mouse_gestures: bool,
    pub middle_click_scroll: bool,
    pub protected_content: bool,
    pub block_autoplay: bool,
}
