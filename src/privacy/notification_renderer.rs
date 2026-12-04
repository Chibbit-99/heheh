//! Narrow notification-only V8 bridge. No page-selected channel, URL or tab ID.
use cef::*;
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

pub const MESSAGE: &str = "scTerra.notification";
pub const POLICY: &str = "scTerra.notification.hold";
thread_local! {
    static HOLD: std::cell::RefCell<BTreeMap<i32, Rc<Cell<bool>>>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

pub fn created(browser: &Browser, extra: Option<&DictionaryValue>) {
    let hold = extra.is_some_and(|extra| extra.bool(Some(&CefString::from(POLICY))) != 0);
    HOLD.with(|map| {
        map.borrow_mut()
            .entry(browser.identifier())
            .or_default()
            .set(hold);
    });
    if std::env::var_os("SCB_E2E_FIND").is_some() {
        eprintln!(
            "SCB_NOTIFICATION browser created extra={} held={hold} browser={}",
            extra.is_some(),
            browser.identifier()
        );
    }
}

pub fn destroyed(browser: &Browser) {
    HOLD.with(|map| {
        map.borrow_mut().remove(&browser.identifier());
    });
}

pub fn update(browser: &Browser, source: ProcessId, message: &ProcessMessage) -> i32 {
    if source != ProcessId::BROWSER || CefString::from(&message.name()).to_string() != POLICY {
        return 0;
    }
    if let Some(args) = message.argument_list().filter(|args| args.size() == 1) {
        let held = args.bool(0) != 0;
        HOLD.with(|map| {
            map.borrow_mut()
                .entry(browser.identifier())
                .or_default()
                .set(held);
        });
        if std::env::var_os("SCB_E2E_FIND").is_some() {
            eprintln!("SCB_NOTIFICATION policy applied held={held}");
        }
    }
    1
}

/// Called while the newly created V8 context is entered, before page scripts.
pub fn install(browser: &Browser, frame: &Frame, context: &V8Context) {
    let Some(global) = context.global() else {
        return;
    };
    let hold = HOLD.with(|map| {
        map.borrow_mut()
            .entry(browser.identifier())
            .or_default()
            .clone()
    });
    let Some(mut function) = v8_value_create_function(
        Some(&CefString::from("notification")),
        Some(&mut Report::new(frame.clone(), hold)),
    ) else {
        return;
    };
    let key = CefString::from("__scterraNotificationBridge");
    global.set_value_bykey(
        Some(&key),
        Some(&mut function),
        V8Propertyattribute::default(),
    );
    let script = format!(
        "((bridge) => {{ delete globalThis.__scterraNotificationBridge; return ({})(bridge); }})(globalThis.__scterraNotificationBridge);",
        include_str!("notification_adapter.js")
    );
    let mut result = None;
    let mut exception = None;
    let success = context.eval(
        Some(&CefString::from(script.as_str())),
        None,
        0,
        Some(&mut result),
        Some(&mut exception),
    );
    global.delete_value_bykey(Some(&key));
    if std::env::var_os("SCB_E2E_FIND").is_some() {
        eprintln!(
            "SCB_NOTIFICATION adapter installed={} result={} browser={} held={}",
            success != 0,
            result
                .as_ref()
                .map(|value| CefString::from(&value.string_value()).to_string())
                .unwrap_or_default(),
            browser.identifier(),
            HOLD.with(|map| map
                .borrow()
                .get(&browser.identifier())
                .is_some_and(|hold| hold.get()))
        );
    }
}

wrap_v8_handler! {
    struct Report { frame: Frame, hold: Rc<Cell<bool>> }
    impl V8Handler {
        fn execute(&self, _name: Option<&CefString>, _object: Option<&mut V8Value>, arguments: Option<&[Option<V8Value>]>, retval: Option<&mut Option<V8Value>>, _exception: Option<&mut CefString>) -> i32 {
            if std::env::var_os("SCB_E2E_FIND").is_some() { eprintln!("SCB_NOTIFICATION bridge called held={}", self.hold.get()); }
            let Some(args) = arguments.filter(|args| args.len() == 2) else { return 0 };
            let (Some(title), Some(body)) = (&args[0], &args[1]) else { return 0 };
            if title.is_string() == 0 || body.is_string() == 0 { return 0; }
            let title = CefString::from(&title.string_value()).to_string();
            let body = CefString::from(&body.string_value()).to_string();
            if title.encode_utf16().count() > 500 || body.encode_utf16().count() > 500 { return 0; }
            let Some(mut message) = process_message_create(Some(&CefString::from(MESSAGE))) else { return 0 };
            let Some(args) = message.argument_list() else { return 0 };
            args.set_string(0, Some(&CefString::from(title.as_str())));
            args.set_string(1, Some(&CefString::from(body.as_str())));
            args.set_bool(2, i32::from(self.hold.get()));
            self.frame.send_process_message(ProcessId::BROWSER, Some(&mut message));
            if let Some(retval) = retval { *retval = v8_value_create_bool(i32::from(self.hold.get())); }
            1
        }
    }
}
