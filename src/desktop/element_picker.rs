//! The original closed-shadow-root picker, executed in an isolated JavaScript
//! world. Page scripts cannot forge its result or access its local state.
use super::*;
use cef::*;
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

const SCRIPT: &str = include_str!("element_picker.js");
#[derive(Clone, Copy)]
enum Stage {
    Frame,
    World,
    Pick,
}
struct Picker {
    browser: Browser,
    window: WindowId,
    tab: TabId,
    epoch: u64,
    address: String,
    registration: Option<Registration>,
    message: i32,
    stage: Stage,
    world: i32,
}
type Operation = Rc<RefCell<Picker>>;
thread_local! { static PICKERS: RefCell<BTreeMap<i32, Operation>> = const { RefCell::new(BTreeMap::new()) }; }

pub(super) fn start(window: &BrowserWindow) {
    let Some(browser) = browser(window) else {
        return;
    };
    let id = browser.identifier();
    if PICKERS.with(|pickers| pickers.borrow().contains_key(&id)) {
        return;
    }
    let (window_id, tab_id, epoch, address) = {
        let state = window.borrow();
        let Some(tab) = state
            .tabs
            .iter()
            .find(|tab| tab.id == state.active && is_web(&tab.saved.url))
        else {
            return;
        };
        (state.id, tab.id, tab.document_epoch, tab.saved.url.clone())
    };
    let Some(host) = browser.host() else { return };
    let operation = Rc::new(RefCell::new(Picker {
        browser,
        window: window_id,
        tab: tab_id,
        epoch,
        address,
        registration: None,
        message: 0,
        stage: Stage::Frame,
        world: 0,
    }));
    let Some(registration) = host
        .add_dev_tools_message_observer(Some(&mut PickerEvents::new(Rc::downgrade(&operation))))
    else {
        return;
    };
    operation.borrow_mut().registration = Some(registration);
    PICKERS.with(|pickers| pickers.borrow_mut().insert(id, operation.clone()));
    focus_page(window);
    send(&operation, Stage::Frame, "Page.getFrameTree", None);
    post_delayed_task(
        ThreadId::UI,
        Some(&mut PickerTimeout::new(Rc::downgrade(&operation))),
        120_000,
    );
}

pub(super) fn cancel(browser_id: i32) {
    let operation = PICKERS.with(|pickers| pickers.borrow().get(&browser_id).cloned());
    if let Some(operation) = operation {
        finish(&operation);
    }
}

fn current(operation: &Operation) -> bool {
    let picker = operation.borrow();
    picker.browser.is_valid() != 0
        && state(picker.window).is_some_and(|window| {
            window.borrow().tabs.iter().any(|tab| {
                tab.id == picker.tab
                    && tab.document_epoch == picker.epoch
                    && tab.saved.url == picker.address
            })
        })
}

fn finish(operation: &Operation) {
    post_task(
        ThreadId::UI,
        Some(&mut FinishPicker::new(
            operation.borrow().browser.identifier(),
            Rc::downgrade(operation),
        )),
    );
}
wrap_task! {
    struct FinishPicker { id: i32, operation: Weak<RefCell<Picker>> }
    impl Task {
        fn execute(&self) {
            PICKERS.with(|pickers| {
                let mut pickers = pickers.borrow_mut();
                if self.operation.upgrade().is_some_and(|operation| pickers.get(&self.id).is_some_and(|current| Rc::ptr_eq(current, &operation))) {
                    pickers.remove(&self.id);
                }
            });
        }
    }
}
wrap_task! {
    struct PickerTimeout { operation: Weak<RefCell<Picker>> }
    impl Task {
        fn execute(&self) {
            if let Some(operation) = self.operation.upgrade() {
                let picker = operation.borrow();
                if picker.world != 0 && picker.browser.is_valid() != 0
                    && let Some(mut params) = dictionary_value_create()
                    && let Some(host) = picker.browser.host()
                {
                    params.set_int(Some(&CefString::from("contextId")), picker.world);
                    params.set_string(Some(&CefString::from("expression")), Some(&CefString::from("window.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape'}))")));
                    host.execute_dev_tools_method(0, Some(&CefString::from("Runtime.evaluate")), Some(&mut params));
                }
                drop(picker);
                finish(&operation);
            }
        }
    }
}
fn send(operation: &Operation, stage: Stage, method: &str, params: Option<&mut DictionaryValue>) {
    if !current(operation) {
        finish(operation);
        return;
    }
    let host = operation.borrow().browser.host();
    let Some(host) = host else {
        finish(operation);
        return;
    };
    let message = host.execute_dev_tools_method(0, Some(&CefString::from(method)), params);
    if message == 0 {
        finish(operation);
        return;
    }
    let mut picker = operation.borrow_mut();
    picker.message = message;
    picker.stage = stage;
}
wrap_dev_tools_message_observer! {
    struct PickerEvents { operation: Weak<RefCell<Picker>> }
    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(&self, _browser: Option<&mut Browser>, id: i32, success: i32, data: Option<&[u8]>) {
            let Some(operation) = self.operation.upgrade() else { return };
            let (message, stage) = { let picker = operation.borrow(); (picker.message, picker.stage) };
            if id != message { return; }
            if success == 0 || !current(&operation) { finish(&operation); return; }
            let Some(value) = data.filter(|data| data.len() <= 128 * 1024).and_then(|data| serde_json::from_slice::<Value>(data).ok()) else { finish(&operation); return };
            match stage {
                Stage::Frame => {
                    let Some(frame) = value.pointer("/frameTree/frame/id").and_then(Value::as_str) else { finish(&operation); return };
                    let Some(mut params) = dictionary_value_create() else { finish(&operation); return };
                    params.set_string(Some(&CefString::from("frameId")), Some(&CefString::from(frame)));
                    params.set_string(Some(&CefString::from("worldName")), Some(&CefString::from("scTerra element picker")));
                    send(&operation, Stage::World, "Page.createIsolatedWorld", Some(&mut params));
                }
                Stage::World => {
                    let Some(world) = value.get("executionContextId").and_then(Value::as_i64).and_then(|world| i32::try_from(world).ok()) else { finish(&operation); return };
                    operation.borrow_mut().world = world;
                    let Some(mut params) = dictionary_value_create() else { finish(&operation); return };
                    params.set_int(Some(&CefString::from("contextId")), world);
                    params.set_string(Some(&CefString::from("expression")), Some(&CefString::from(SCRIPT)));
                    params.set_bool(Some(&CefString::from("returnByValue")), 1);
                    params.set_bool(Some(&CefString::from("awaitPromise")), 1);
                    params.set_bool(Some(&CefString::from("userGesture")), 1);
                    send(&operation, Stage::Pick, "Runtime.evaluate", Some(&mut params));
                    if std::env::var_os("SCB_E2E_FIND").is_some() { eprintln!("SCB_PICK ready"); }
                }
                Stage::Pick => {
                    if let Some(selector) = value.pointer("/result/value").and_then(Value::as_str).filter(|selector| scterra::site_tweaks::is_safe_selector(selector)) {
                        let picker = operation.borrow();
                        enqueue(picker.window, Command::PickedElement(picker.tab, picker.epoch, picker.address.clone(), selector.into()));
                    }
                    finish(&operation);
                }
            }
        }
    }
}

// Drain native reference-counted observers before cef::shutdown, even if the
// last window stopped the message loop before a deferred retirement task ran.
pub(super) fn shutdown() {
    PICKERS.with(|operations| {
        let retired = std::mem::take(&mut *operations.borrow_mut());
        drop(retired);
    });
}
