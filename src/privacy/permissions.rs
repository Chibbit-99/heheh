use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SitePermission {
    Camera,
    Microphone,
    Location,
    Notifications,
    Clipboard,
    Midi,
}

impl SitePermission {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Microphone => "microphone",
            Self::Location => "location",
            Self::Notifications => "notifications",
            Self::Clipboard => "clipboard",
            Self::Midi => "midi",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Camera => "use your camera",
            Self::Microphone => "use your microphone",
            Self::Notifications => "show notifications",
            Self::Location => "know your location",
            Self::Clipboard => "read your clipboard",
            Self::Midi => "use MIDI devices",
        }
    }
}

pub const PERMISSION_LABELS: [(SitePermission, &str); 6] = [
    (SitePermission::Camera, SitePermission::Camera.label()),
    (
        SitePermission::Microphone,
        SitePermission::Microphone.label(),
    ),
    (
        SitePermission::Notifications,
        SitePermission::Notifications.label(),
    ),
    (SitePermission::Location, SitePermission::Location.label()),
    (SitePermission::Clipboard, SitePermission::Clipboard.label()),
    (SitePermission::Midi, SitePermission::Midi.label()),
];

pub fn is_app_link_permission(permission: &str) -> bool {
    permission
        .strip_prefix("app:")
        .is_some_and(|scheme| !scheme.is_empty())
}

pub fn web_origin(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

pub fn to_site_permissions(permission: &str, media_types: &[&str]) -> Option<Vec<SitePermission>> {
    use SitePermission::*;
    match permission {
        "media" => {
            let mut wanted = Vec::new();
            if media_types.contains(&"video") {
                wanted.push(Camera);
            }
            if media_types.contains(&"audio") {
                wanted.push(Microphone);
            }
            (!wanted.is_empty()).then_some(wanted)
        }
        "geolocation" => Some(vec![Location]),
        "notifications" => Some(vec![Notifications]),
        "clipboard-read" => Some(vec![Clipboard]),
        "midi" | "midiSysex" => Some(vec![Midi]),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PermissionStore(BTreeMap<String, BTreeMap<String, bool>>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionDecision {
    pub origin: String,
    pub permission: String,
    pub allowed: bool,
}

impl PermissionStore {
    pub fn get(&self, origin: &str, permission: &str) -> Option<bool> {
        self.0.get(origin)?.get(permission).copied()
    }

    pub fn set(&mut self, origin: &str, permission: &str, allowed: bool) {
        if web_origin(origin).as_deref() == Some(origin) {
            self.0
                .entry(origin.into())
                .or_default()
                .insert(permission.into(), allowed);
        }
    }

    pub fn list(&self) -> Vec<PermissionDecision> {
        self.0
            .iter()
            .flat_map(|(origin, decisions)| {
                decisions
                    .iter()
                    .map(|(permission, &allowed)| PermissionDecision {
                        origin: origin.clone(),
                        permission: permission.clone(),
                        allowed,
                    })
            })
            .collect()
    }

    pub fn revoke(&mut self, origin: &str, permission: &str) {
        if let Some(decisions) = self.0.get_mut(origin) {
            decisions.remove(permission);
            if decisions.is_empty() {
                self.0.remove(origin);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuietMode {
    #[default]
    Auto,
    Always,
    Never,
}

pub fn quiet_notification_request(
    mode: QuietMode,
    recent_gesture: bool,
    blocked: usize,
    allowed: usize,
) -> bool {
    match mode {
        QuietMode::Always => true,
        QuietMode::Never => false,
        QuietMode::Auto => !recent_gesture || (blocked >= 3 && blocked > allowed.saturating_mul(2)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionPrompt {
    #[serde(rename = "requestId")]
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<u64>,
    pub origin: String,
    pub permissions: Vec<SitePermission>,
    #[serde(default)]
    pub quiet: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionResult {
    Allow,
    Deny,
    Prompt(u64),
}

#[derive(Default)]
pub struct PermissionQueue {
    pending: VecDeque<PermissionPrompt>,
    next_id: u64,
}

impl PermissionQueue {
    pub fn request(
        &mut self,
        store: &PermissionStore,
        origin: &str,
        tab: Option<u64>,
        wanted: Vec<SitePermission>,
        quiet: QuietMode,
        recent_gesture: bool,
    ) -> PermissionResult {
        if wanted.is_empty() || web_origin(origin).as_deref() != Some(origin) {
            return PermissionResult::Deny;
        }
        if wanted
            .iter()
            .any(|permission| store.get(origin, permission.as_str()) == Some(false))
        {
            return PermissionResult::Deny;
        }
        if wanted
            .iter()
            .all(|permission| store.get(origin, permission.as_str()) == Some(true))
        {
            return PermissionResult::Allow;
        }
        if self.pending.len() >= 128 {
            return PermissionResult::Deny;
        }
        let quiet = if wanted == [SitePermission::Notifications] {
            let (blocked, allowed) = store
                .list()
                .iter()
                .filter(|entry| entry.permission == "notifications")
                .fold((0, 0), |(blocked, allowed), entry| {
                    if entry.allowed {
                        (blocked, allowed + 1)
                    } else {
                        (blocked + 1, allowed)
                    }
                });
            quiet_notification_request(quiet, recent_gesture, blocked, allowed)
        } else {
            false
        };
        self.next_id += 1;
        self.pending.push_back(PermissionPrompt {
            id: self.next_id,
            tab,
            origin: origin.into(),
            permissions: wanted,
            quiet,
        });
        PermissionResult::Prompt(self.next_id)
    }

    pub fn for_active_tab(&self, active: Option<u64>) -> Option<&PermissionPrompt> {
        self.pending.iter().find(|prompt| prompt.tab == active)
    }

    pub fn unquiet(&mut self, id: u64) {
        if let Some(prompt) = self.pending.iter_mut().find(|prompt| prompt.id == id) {
            prompt.quiet = false;
        }
    }

    pub fn decide(
        &mut self,
        store: &mut PermissionStore,
        id: u64,
        allowed: bool,
    ) -> Option<PermissionPrompt> {
        let index = self.pending.iter().position(|entry| entry.id == id)?;
        let prompt = self.pending.remove(index)?;
        for permission in &prompt.permissions {
            store.set(&prompt.origin, permission.as_str(), allowed);
        }
        Some(prompt)
    }

    pub fn forget_tab(&mut self, tab: u64) {
        self.pending.retain(|prompt| prompt.tab != Some(tab));
    }
}
