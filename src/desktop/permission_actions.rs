//! CEF permission callbacks are resolved from the same profile-backed store
//! shown by Settings. Unknown permission bits fail closed; pending callbacks
//! are cancelled on navigation/close, never carried into another document.
use super::{BrowserWindow, Command, TabId, WindowId, active_chrome, enqueue, flush, state};
use cef::*;
use scterra::privacy::permissions::{
    PermissionQueue, PermissionResult, QuietMode, SitePermission, web_origin,
};
use std::collections::BTreeMap;

#[derive(Clone)]
enum Reply {
    Media(MediaAccessCallback, u32),
    Prompt(PermissionPromptCallback),
}
impl Reply {
    fn finish(self, allow: bool) {
        match self {
            Self::Media(callback, flags) => callback.cont(if allow { flags } else { 0 }),
            Self::Prompt(callback) => callback.cont(if allow {
                PermissionRequestResult::ACCEPT
            } else {
                PermissionRequestResult::DENY
            }),
        }
    }
}
struct Pending {
    tab: TabId,
    engine_id: Option<u64>,
    reply: Reply,
}
#[derive(Default)]
pub(super) struct Permissions {
    queue: PermissionQueue,
    pending: BTreeMap<u64, Pending>,
}

pub(super) fn refresh(window: &BrowserWindow) {
    let prompt = {
        let state = window.borrow();
        state
            .permissions
            .queue
            .for_active_tab(Some(state.active))
            .cloned()
    };
    if let Some(chrome) = active_chrome(window) {
        chrome.permission_prompt(window.borrow().id, prompt.as_ref());
    }
    super::shortcut_actions::install(window);
}

pub(super) fn current_id(window: &BrowserWindow) -> Option<u64> {
    let state = window.borrow();
    state
        .permissions
        .queue
        .for_active_tab(Some(state.active))
        .map(|prompt| prompt.id)
}

fn request(
    window: &BrowserWindow,
    tab: TabId,
    origin: &str,
    wanted: Vec<SitePermission>,
    reply: Reply,
    engine_id: Option<u64>,
) {
    let description = wanted
        .iter()
        .map(|permission| permission.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let Some(origin) = web_origin(origin) else {
        reply.finish(false);
        return;
    };
    let profile = window.borrow().profile.clone();
    let result =
        if let Ok(profile) = profile.lock() {
            let mut state = window.borrow_mut();
            if !state.tabs.iter().any(|item| {
                item.id == tab && web_origin(&item.saved.url).as_deref() == Some(&origin)
            }) {
                PermissionResult::Deny
            } else {
                state.permissions.queue.request(
                    &profile.data.library.permissions,
                    &origin,
                    Some(tab),
                    wanted,
                    QuietMode::Never,
                    false,
                )
            }
        } else {
            PermissionResult::Deny
        };
    match result {
        PermissionResult::Allow => reply.finish(true),
        PermissionResult::Deny => reply.finish(false),
        PermissionResult::Prompt(id) => {
            if std::env::var_os("SCB_E2E_FIND").is_some() {
                eprintln!("SCB_PERMISSION prompt {description}");
            }
            window.borrow_mut().permissions.pending.insert(
                id,
                Pending {
                    tab,
                    engine_id,
                    reply,
                },
            );
            enqueue(window.borrow().id, Command::RefreshPermissions);
        }
    }
}

pub(super) fn answer(window: &BrowserWindow, id: u64, allowed: bool) {
    let profile = window.borrow().profile.clone();
    let reply = {
        let Ok(mut profile) = profile.lock() else {
            return;
        };
        let mut state = window.borrow_mut();
        // A delayed button event must not answer a hidden/background request.
        if state
            .permissions
            .queue
            .for_active_tab(Some(state.active))
            .is_none_or(|prompt| prompt.id != id)
        {
            return;
        }
        let Some(pending) = state.permissions.pending.remove(&id) else {
            return;
        };
        if state
            .permissions
            .queue
            .decide(&mut profile.data.library.permissions, id, allowed)
            .is_none()
        {
            return;
        }
        profile.changed();
        flush(&mut profile);
        pending.reply
    };
    reply.finish(allowed);
    refresh(window);
}

pub(super) fn close(window: &BrowserWindow) {
    let pending = {
        let mut state = window.borrow_mut();
        state.permissions.queue = PermissionQueue::default();
        std::mem::take(&mut state.permissions.pending)
    };
    for (_, pending) in pending {
        pending.reply.finish(false);
    }
}

pub(super) fn forget(window: &BrowserWindow, tab: TabId) {
    let replies = {
        let mut state = window.borrow_mut();
        state.permissions.queue.forget_tab(tab);
        let ids = state
            .permissions
            .pending
            .iter()
            .filter_map(|(&id, pending)| (pending.tab == tab).then_some(id))
            .collect::<Vec<_>>();
        ids.into_iter()
            .filter_map(|id| {
                state
                    .permissions
                    .pending
                    .remove(&id)
                    .map(|pending| pending.reply)
            })
            .collect::<Vec<_>>()
    };
    // CEF may synchronously call back: never resolve while borrowing WindowState.
    for reply in replies {
        reply.finish(false);
    }
    refresh(window);
}

fn decode(flags: u32, choices: &[(u32, SitePermission)]) -> Option<Vec<SitePermission>> {
    let known = choices.iter().fold(0, |known, (flag, _)| known | flag);
    if flags == 0 || flags & !known != 0 {
        return None;
    }
    Some(
        choices
            .iter()
            .filter_map(|(flag, permission)| (flags & flag != 0).then_some(*permission))
            .collect(),
    )
}

wrap_permission_handler! {
    pub(super) struct PermissionEvents { window: WindowId, tab: TabId }
    impl PermissionHandler {
        fn on_request_media_access_permission(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, origin: Option<&CefString>, flags: u32, callback: Option<&mut MediaAccessCallback>) -> i32 {
            let Some(callback) = callback else { return 0 };
            let wanted = decode(flags, &[
                (MediaAccessPermissionTypes::DEVICE_AUDIO_CAPTURE.get_raw(), SitePermission::Microphone),
                (MediaAccessPermissionTypes::DEVICE_VIDEO_CAPTURE.get_raw(), SitePermission::Camera),
            ]);
            if let (Some(window), Some(origin), Some(wanted)) = (state(self.window), origin, wanted) {
                request(&window, self.tab, &origin.to_string(), wanted, Reply::Media(callback.clone(), flags), None);
            } else { callback.cont(0); }
            1
        }
        fn on_show_permission_prompt(&self, _browser: Option<&mut Browser>, prompt_id: u64, origin: Option<&CefString>, flags: u32, callback: Option<&mut PermissionPromptCallback>) -> i32 {
            let Some(callback) = callback else { return 0 };
            let wanted = decode(flags, &[
                (PermissionRequestTypes::CAMERA_STREAM.get_raw(), SitePermission::Camera),
                (PermissionRequestTypes::MIC_STREAM.get_raw(), SitePermission::Microphone),
                (PermissionRequestTypes::GEOLOCATION.get_raw(), SitePermission::Location),
                (PermissionRequestTypes::NOTIFICATIONS.get_raw(), SitePermission::Notifications),
                (PermissionRequestTypes::CLIPBOARD.get_raw(), SitePermission::Clipboard),
                (PermissionRequestTypes::MIDI_SYSEX.get_raw(), SitePermission::Midi),
            ]);
            if let (Some(window), Some(origin), Some(wanted)) = (state(self.window), origin, wanted) {
                request(&window, self.tab, &origin.to_string(), wanted, Reply::Prompt(callback.clone()), Some(prompt_id));
            } else { callback.cont(PermissionRequestResult::DENY); }
            1
        }
        fn on_dismiss_permission_prompt(&self, _browser: Option<&mut Browser>, prompt_id: u64, _result: PermissionRequestResult) {
            if let Some(window) = state(self.window) {
                let mut state = window.borrow_mut();
                let id = state.permissions.pending.iter().find_map(|(&id, pending)| (pending.tab == self.tab && pending.engine_id == Some(prompt_id)).then_some(id));
                if let Some(id) = id {
                    state.permissions.pending.remove(&id);
                    state.permissions.queue.cancel(id);
                }
                drop(state);
                enqueue(self.window, Command::RefreshPermissions);
            }
        }
    }
}

pub(super) fn render(data: &scterra::profile::Data) -> String {
    use std::fmt::Write;
    let mut body = String::from(
        "<p>Saved decisions for this profile. Revoking a decision makes the site ask again.</p><ul>",
    );
    for (index, decision) in data.library.permissions.list().into_iter().enumerate() {
        let change = super::pages::make_url(
            "sc://permissions/change",
            &[
                ("origin", &decision.origin),
                ("permission", &decision.permission),
            ],
        );
        let _ = write!(
            body,
            "<li><strong>{}</strong> · {} · {} <a href=\"{}\"{}>Revoke</a></li>",
            super::pages::escape(&decision.origin),
            super::pages::escape(&decision.permission),
            if decision.allowed {
                "Allowed"
            } else {
                "Blocked"
            },
            super::pages::escape(&change),
            if index == 0 { " accesskey=\"r\"" } else { "" }
        );
    }
    body.push_str("</ul>");
    body
}

pub(super) fn revoke(window: &BrowserWindow, tab: TabId, route: &url::Url) {
    let origin = super::pages::parameter(route, "origin");
    let permission = super::pages::parameter(route, "permission");
    let profile = window.borrow().profile.clone();
    if let Ok(mut profile) = profile.lock() {
        profile
            .data
            .library
            .permissions
            .revoke(&origin, &permission);
        profile.changed();
        flush(&mut profile);
    }
    // Chromium may cache an accepted general prompt independently of our
    // repository. Revocation must clear that origin's native grant as well.
    let context = window.borrow().context.clone();
    let types: &[ContentSettingTypes] = match permission.as_str() {
        "camera" => &[ContentSettingTypes::MEDIASTREAM_CAMERA],
        "microphone" => &[ContentSettingTypes::MEDIASTREAM_MIC],
        "location" => &[ContentSettingTypes::GEOLOCATION],
        "notifications" => &[ContentSettingTypes::NOTIFICATIONS],
        "clipboard" => &[ContentSettingTypes::CLIPBOARD_READ_WRITE],
        "midi" => &[ContentSettingTypes::MIDI, ContentSettingTypes::MIDI_SYSEX],
        _ => &[],
    };
    if web_origin(&origin).as_deref() == Some(&origin) {
        for content_type in types {
            context.set_content_setting(
                Some(&CefString::from(origin.as_str())),
                Some(&CefString::from(origin.as_str())),
                *content_type,
                ContentSettingValues::DEFAULT,
            );
        }
    }
    super::load_tab(window, tab, "sc://permissions/");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permission_masks_reject_unknown_and_empty_bits() {
        let choices = [(1, SitePermission::Camera), (2, SitePermission::Microphone)];
        assert_eq!(
            decode(3, &choices),
            Some(vec![SitePermission::Camera, SitePermission::Microphone])
        );
        assert_eq!(decode(5, &choices), None);
        assert_eq!(decode(0, &choices), None);
    }
}
