//! Author-origin inspector sheets support @import without weakening a site's
//! Content-Security-Policy. Updates are serialized/coalesced per document so
//! overlapping edits never leave an untracked second sheet behind. Main-frame
//! load/close callbacks invalidate documents; fragment/history navigation does
//! not replace the document and must retain its tracked sheet.
use cef::*;
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

#[derive(Clone, Copy)]
enum Stage {
    Clear,
    Frame,
    Dom,
    Enable,
    Create,
    Write,
}
struct Styles {
    browser: Browser,
    retired: bool,
    registration: Option<Registration>,
    message: i32,
    stage: Stage,
    frame: String,
    sheet: Option<String>,
    desired: String,
    writing: String,
    applied: String,
    running: bool,
    revision: u64,
}
type Operation = Rc<RefCell<Styles>>;
thread_local! { static SHEETS: RefCell<BTreeMap<i32, Operation>> = const { RefCell::new(BTreeMap::new()) }; }

pub(super) fn apply(frame: &Frame, css: &str) -> bool {
    let Some(browser) = frame.browser() else {
        return false;
    };
    let id = browser.identifier();
    let existing = SHEETS.with(|sheets| sheets.borrow().get(&id).cloned());
    let operation =
        if let Some(operation) = existing.filter(|operation| !operation.borrow().retired) {
            operation.borrow_mut().desired = css.into();
            operation
        } else {
            let Some(host) = browser.host() else {
                return false;
            };
            let operation = Rc::new(RefCell::new(Styles {
                browser,
                retired: false,
                registration: None,
                message: 0,
                stage: Stage::Frame,
                frame: String::new(),
                sheet: None,
                desired: css.into(),
                writing: String::new(),
                applied: String::new(),
                running: false,
                revision: 0,
            }));
            let Some(registration) = host.add_dev_tools_message_observer(Some(
                &mut StyleEvents::new(Rc::downgrade(&operation)),
            )) else {
                return false;
            };
            operation.borrow_mut().registration = Some(registration);
            SHEETS.with(|sheets| sheets.borrow_mut().insert(id, operation.clone()));
            operation
        };
    begin(&operation);
    true
}

pub(super) fn forget(id: i32) {
    let operation = SHEETS.with(|sheets| sheets.borrow().get(&id).cloned());
    if let Some(operation) = operation {
        retire(&operation);
    }
}

fn current(operation: &Operation) -> bool {
    let styles = operation.borrow();
    !styles.retired
        && styles.browser.is_valid() != 0
        && SHEETS.with(|sheets| {
            sheets
                .borrow()
                .get(&styles.browser.identifier())
                .is_some_and(|registered| Rc::ptr_eq(registered, operation))
        })
}
fn retire(operation: &Operation) {
    let id = {
        let mut styles = operation.borrow_mut();
        styles.retired = true;
        styles.message = 0;
        styles.browser.identifier()
    };
    post_task(
        ThreadId::UI,
        Some(&mut RetireSheet::new(id, Rc::downgrade(operation))),
    );
}
wrap_task! {
    struct RetireSheet { id: i32, operation: Weak<RefCell<Styles>> }
    impl Task {
        fn execute(&self) {
            let retired = SHEETS.with(|sheets| {
                let mut sheets = sheets.borrow_mut();
                if self.operation.upgrade().is_some_and(|operation| sheets.get(&self.id).is_some_and(|registered| Rc::ptr_eq(registered, &operation))) { sheets.remove(&self.id) } else { None }
            });
            drop(retired);
        }
    }
}
wrap_task! {
    struct StyleTimeout { operation: Weak<RefCell<Styles>>, revision: u64 }
    impl Task {
        fn execute(&self) {
            if let Some(operation) = self.operation.upgrade()
                && operation.borrow().running && operation.borrow().revision == self.revision
            { eprintln!("Could not apply site appearance before the timeout"); retire(&operation); }
        }
    }
}
fn begin(operation: &Operation) {
    if !current(operation) {
        retire(operation);
        return;
    }
    let (sheet, revision) = {
        let mut styles = operation.borrow_mut();
        if styles.running || styles.desired == styles.applied {
            return;
        }
        styles.running = true;
        styles.writing = styles.desired.clone();
        styles.revision = styles.revision.saturating_add(1);
        (styles.sheet.clone(), styles.revision)
    };
    post_delayed_task(
        ThreadId::UI,
        Some(&mut StyleTimeout::new(Rc::downgrade(operation), revision)),
        20_000,
    );
    if let Some(sheet) = sheet {
        write(operation, Stage::Clear, &sheet, "");
    } else {
        send(operation, Stage::Frame, "Page.getFrameTree", None);
    }
}
fn complete(operation: &Operation) {
    {
        let mut styles = operation.borrow_mut();
        styles.running = false;
        styles.applied = styles.writing.clone();
    }
    begin(operation);
}
fn send(operation: &Operation, stage: Stage, method: &str, params: Option<&mut DictionaryValue>) {
    if !current(operation) {
        retire(operation);
        return;
    }
    let host = operation.borrow().browser.host();
    let Some(host) = host else {
        retire(operation);
        return;
    };
    let id = host.execute_dev_tools_method(0, Some(&CefString::from(method)), params);
    if id == 0 {
        retire(operation);
        return;
    }
    let mut styles = operation.borrow_mut();
    styles.stage = stage;
    styles.message = id;
}
fn write(operation: &Operation, stage: Stage, sheet: &str, css: &str) {
    let Some(mut params) = dictionary_value_create() else {
        retire(operation);
        return;
    };
    params.set_string(
        Some(&CefString::from("styleSheetId")),
        Some(&CefString::from(sheet)),
    );
    params.set_string(Some(&CefString::from("text")), Some(&CefString::from(css)));
    send(operation, stage, "CSS.setStyleSheetText", Some(&mut params));
}
wrap_dev_tools_message_observer! {
    struct StyleEvents { operation: Weak<RefCell<Styles>> }
    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(&self, _browser: Option<&mut Browser>, id: i32, success: i32, data: Option<&[u8]>) {
            let Some(operation) = self.operation.upgrade() else { return };
            let (message, stage) = { let styles = operation.borrow(); (styles.message, styles.stage) };
            if id != message || id == 0 { return; }
            if success == 0 || !current(&operation) { retire(&operation); return; }
            let Some(value) = data.filter(|data| data.len() <= 512 * 1024).and_then(|data| serde_json::from_slice::<Value>(data).ok()) else { retire(&operation); return };
            match stage {
                Stage::Clear => {
                    operation.borrow_mut().sheet = None;
                    if operation.borrow().writing.is_empty() { complete(&operation); }
                    else { send(&operation, Stage::Frame, "Page.getFrameTree", None); }
                }
                Stage::Frame => {
                    let Some(frame) = value.pointer("/frameTree/frame/id").and_then(Value::as_str) else { retire(&operation); return };
                    operation.borrow_mut().frame = frame.into();
                    send(&operation, Stage::Dom, "DOM.enable", None);
                }
                Stage::Dom => send(&operation, Stage::Enable, "CSS.enable", None),
                Stage::Enable => {
                    let Some(mut params) = dictionary_value_create() else { retire(&operation); return };
                    params.set_string(Some(&CefString::from("frameId")), Some(&CefString::from(operation.borrow().frame.as_str())));
                    send(&operation, Stage::Create, "CSS.createStyleSheet", Some(&mut params));
                }
                Stage::Create => {
                    let Some(sheet) = value.get("styleSheetId").and_then(Value::as_str) else { retire(&operation); return };
                    operation.borrow_mut().sheet = Some(sheet.into());
                    let css = operation.borrow().writing.clone();
                    write(&operation, Stage::Write, sheet, &css);
                }
                Stage::Write => complete(&operation),
            }
        }
    }
}

// Drain native reference-counted observers before cef::shutdown, even if the
// last window stopped the message loop before a deferred retirement task ran.
pub(super) fn shutdown() {
    SHEETS.with(|operations| {
        let retired = std::mem::take(&mut *operations.borrow_mut());
        drop(retired);
    });
}
