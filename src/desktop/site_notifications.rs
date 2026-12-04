//! Native notification-only IPC, memory-only inbox and menu.
use super::{
    BrowserWindow, Command, TabId, WindowId, enqueue, flush, refresh_profile_chrome, state,
};
use cef::*;
use scterra::{
    privacy::{
        notification_renderer::{MESSAGE, POLICY},
        site_notifications::{notification_label, permitted_notification_source},
    },
    profile::now_ms,
};

#[derive(Clone)]
pub(super) enum Action {
    Show,
    Clear,
    ToggleQuiet,
    Open(u64),
}

pub(super) fn extra(window: &BrowserWindow) -> Option<DictionaryValue> {
    let extra = dictionary_value_create()?;
    let hold = window
        .borrow()
        .profile
        .lock()
        .is_ok_and(|profile| profile.data.settings.hold_notifications);
    extra.set_bool(Some(&CefString::from(POLICY)), i32::from(hold));
    Some(extra)
}

pub(super) fn sync_frame(window: &BrowserWindow, frame: &Frame) {
    let held = window
        .borrow()
        .profile
        .lock()
        .is_ok_and(|profile| profile.data.settings.hold_notifications);
    if let Some(mut message) = process_message_create(Some(&CefString::from(POLICY)))
        && let Some(args) = message.argument_list()
    {
        args.set_bool(0, i32::from(held));
        frame.send_process_message(ProcessId::RENDERER, Some(&mut message));
    }
}

pub(super) fn sync(window: &BrowserWindow) {
    let hold = window
        .borrow()
        .profile
        .lock()
        .is_ok_and(|profile| profile.data.settings.hold_notifications);
    for tab in &window.borrow().tabs {
        if let Some(frame) = tab
            .view
            .as_ref()
            .and_then(|view| view.browser())
            .and_then(|browser| browser.main_frame())
            && let Some(mut message) = process_message_create(Some(&CefString::from(POLICY)))
            && let Some(args) = message.argument_list()
        {
            args.set_bool(0, i32::from(hold));
            frame.send_process_message(ProcessId::RENDERER, Some(&mut message));
        }
    }
}

pub(super) fn receive(
    window: WindowId,
    tab: TabId,
    browser: Option<&Browser>,
    frame: Option<&Frame>,
    source: ProcessId,
    message: Option<&ProcessMessage>,
) -> i32 {
    let Some(message) = message else { return 0 };
    if CefString::from(&message.name()).to_string() != MESSAGE {
        return 0;
    }
    if source != ProcessId::RENDERER {
        return 1;
    }
    let (Some(window), Some(browser), Some(frame), Some(args)) =
        (state(window), browser, frame, message.argument_list())
    else {
        return 1;
    };
    if args.size() != 3
        || args.get_type(0) != ValueType::STRING
        || args.get_type(1) != ValueType::STRING
        || args.get_type(2) != ValueType::BOOL
    {
        return 1;
    }
    let address = CefString::from(&frame.url()).to_string();
    let title = CefString::from(&args.string(0)).to_string();
    let body = CefString::from(&args.string(1)).to_string();
    if title.encode_utf16().count() > 500 || body.encode_utf16().count() > 500 {
        return 1;
    }
    let profile = window.borrow().profile.clone();
    if !profile.lock().is_ok_and(|profile| {
        permitted_notification_source(&address, &profile.data.library.permissions)
    }) {
        return 1;
    }

    let state = window.borrow();
    if !state.tabs.iter().any(|item| {
        item.id == tab
            && item
                .view
                .as_ref()
                .and_then(|view| view.browser())
                .is_some_and(|owned| owned.identifier() == browser.identifier())
    }) {
        return 1;
    }
    // The held bit describes what the synchronous renderer returned to this
    // call, even if a policy update is in flight. It grants no privilege.
    state.notifications.borrow_mut().record(
        (state.id, tab),
        &address,
        &title,
        &body,
        args.bool(2) != 0,
        now_ms(),
    );
    if std::env::var_os("SCB_E2E_FIND").is_some() {
        eprintln!(
            "SCB_NOTIFICATION received count={} held={}",
            state.notifications.borrow().all().count(),
            args.bool(2) != 0
        );
    }
    1
}

pub(super) fn act(window: &BrowserWindow, action: Action) {
    match action {
        Action::Clear => window.borrow().notifications.borrow_mut().clear(),
        Action::ToggleQuiet => {
            let profile = window.borrow().profile.clone();
            if let Ok(mut profile) = profile.lock() {
                profile.data.settings.hold_notifications =
                    !profile.data.settings.hold_notifications;
                profile.changed();
                flush(&mut profile);
            }
            refresh_profile_chrome(&profile);
        }
        Action::Open(id) => {
            let target = window.borrow().notifications.borrow().target(id);
            if let Some((window_id, tab)) = target
                && let Some(target) = state(window_id)
                && target.borrow().tabs.iter().any(|item| item.id == tab)
            {
                enqueue(window_id, Command::Activate(tab));
                if let Some(native) = target.borrow().window.as_ref() {
                    native.activate();
                }
            }
        }
        Action::Show => show(window),
    }
}

fn show(window: &BrowserWindow) {
    let (id, native, chrome, entries) = {
        let state = window.borrow();
        state.notifications.borrow_mut().mark_read();
        let entries = state
            .notifications
            .borrow()
            .all()
            .cloned()
            .collect::<Vec<_>>();
        (
            state.id,
            state.window.clone(),
            state.chrome.clone(),
            entries,
        )
    };
    let (Some(native), Some(chrome)) = (native, chrome) else {
        return;
    };
    let mut actions = vec![Action::ToggleQuiet, Action::Clear];
    actions.extend(entries.iter().map(|one| Action::Open(one.id)));
    let Some(mut menu) = menu_model_create(Some(&mut Events::new(id, actions))) else {
        return;
    };
    let hold = window
        .borrow()
        .profile
        .lock()
        .is_ok_and(|profile| profile.data.settings.hold_notifications);
    menu.add_check_item(1, Some(&CefString::from("Do not disturb")));
    menu.set_checked(1, i32::from(hold));
    menu.add_item(2, Some(&CefString::from("Clear notifications")));
    menu.set_enabled(2, i32::from(!entries.is_empty()));
    menu.add_separator();
    if entries.is_empty() {
        menu.add_item(0, Some(&CefString::from("No site notifications")));
        menu.set_enabled(0, 0);
    }
    for (index, one) in entries.iter().enumerate() {
        let command = index as i32 + 3;
        menu.add_item(
            command,
            Some(&CefString::from(notification_label(one, now_ms()).as_str())),
        );
        menu.set_enabled(command, i32::from(one.tab_id.is_some()));
    }
    if std::env::var_os("SCB_E2E_FIND").is_some() {
        eprintln!(
            "SCB_NOTIFICATION menu count={} unread={} detached={}",
            entries.len(),
            window.borrow().notifications.borrow().unread(),
            entries.iter().filter(|one| one.tab_id.is_none()).count()
        );
    }
    let bounds = chrome.address.bounds_in_screen();
    native.show_menu(
        Some(&mut menu),
        Some(&Point {
            x: bounds.x + bounds.width,
            y: bounds.y + bounds.height,
        }),
        MenuAnchorPosition::TOPRIGHT,
    );
}

wrap_menu_model_delegate! {
    struct Events { window: WindowId, actions: Vec<Action> }
    impl MenuModelDelegate {
        fn execute_command(&self, _menu: Option<&mut MenuModel>, command: i32, _flags: EventFlags) {
            if let Some(action) = usize::try_from(command - 1).ok().and_then(|index| self.actions.get(index)) {
                enqueue(self.window, Command::Notifications(action.clone()));
            }
        }
    }
}
