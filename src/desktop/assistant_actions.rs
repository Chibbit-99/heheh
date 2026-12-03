//! Desktop entry points for the assistant actions owned by this rewrite slice.

use super::{BrowserWindow, active_saved, browser};
use cef::*;
use scterra::{assistant::google_translate::cef_transport, navigation::is_web};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    rc::{Rc, Weak},
};

const COLLECT: &str = r#"(() => {
  if (window.__scbOriginal) {
    for (const [node, text] of window.__scbOriginal) node.textContent = text;
    window.__scbOriginal = null;
    return null;
  }
  const skip = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'CODE', 'PRE', 'TEXTAREA']);
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode() && nodes.length < 2000) {
    const node = walker.currentNode;
    if (node.textContent.trim().length > 1 && /\p{L}/u.test(node.textContent) && !skip.has(node.parentElement?.tagName)) nodes.push(node);
  }
  window.__scbNodes = nodes;
  window.__scbOriginal = new Map();
  return nodes.map(node => node.textContent.trim());
})()"#;

#[derive(Clone, Copy)]
enum Stage {
    FrameTree,
    World,
    Collect,
    Apply,
    Clear,
}
struct Batch {
    start: usize,
    texts: Vec<String>,
}
struct Translation {
    browser: Browser,
    context: RequestContext,
    address: String,
    language: String,
    registration: Option<Registration>,
    request: Option<Urlrequest>,
    message_id: i32,
    stage: Stage,
    world: i32,
    pending: VecDeque<Batch>,
    completed: usize,
}
type Operation = Rc<RefCell<Translation>>;
thread_local! { static TRANSLATIONS: RefCell<BTreeMap<i32, Operation>> = const { RefCell::new(BTreeMap::new()) }; }

/// Translate the active page with Google's on-demand service, or restore its original text.
pub(super) fn translate(window: &BrowserWindow, language: &str) {
    let address = active_saved(window).url;
    if !is_web(&address) {
        return;
    }
    let Some(browser) = browser(window) else {
        return;
    };
    let Some(host) = browser.host() else { return };
    let id = browser.identifier();
    if TRANSLATIONS.with(|operations| operations.borrow().contains_key(&id)) {
        return;
    }
    let operation = Rc::new(RefCell::new(Translation {
        browser: browser.clone(),
        context: window.borrow().context.clone(),
        address,
        language: language.into(),
        registration: None,
        request: None,
        message_id: 0,
        stage: Stage::FrameTree,
        world: 0,
        pending: VecDeque::new(),
        completed: 0,
    }));
    let Some(registration) = host.add_dev_tools_message_observer(Some(
        &mut TranslateObserver::new(Rc::downgrade(&operation)),
    )) else {
        return;
    };
    operation.borrow_mut().registration = Some(registration);
    TRANSLATIONS.with(|operations| {
        operations.borrow_mut().insert(id, operation.clone());
    });
    send(&operation, Stage::FrameTree, "Page.getFrameTree", None);
    post_delayed_task(
        ThreadId::UI,
        Some(&mut TranslateTimeout::new(Rc::downgrade(&operation))),
        120_000,
    );
}

fn current(operation: &Operation) -> bool {
    let operation = operation.borrow();
    operation.browser.is_valid() != 0
        && operation
            .browser
            .main_frame()
            .is_some_and(|frame| CefString::from(&frame.url()).to_string() == operation.address)
}

fn finish(operation: &Operation) {
    let id = operation.borrow().browser.identifier();
    // Release the DevTools observer after its current callback returns.
    post_task(ThreadId::UI, Some(&mut FinishTranslation::new(id)));
}
wrap_task! {
    struct FinishTranslation { id: i32 }
    impl Task { fn execute(&self) { TRANSLATIONS.with(|operations| { operations.borrow_mut().remove(&self.id); }); } }
}
wrap_task! {
    struct TranslateTimeout { operation: Weak<RefCell<Translation>> }
    impl Task { fn execute(&self) { if let Some(operation) = self.operation.upgrade() { finish(&operation); } } }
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
    let id = host.execute_dev_tools_method(0, Some(&CefString::from(method)), params);
    if id == 0 {
        finish(operation);
        return;
    }
    let mut operation = operation.borrow_mut();
    operation.message_id = id;
    operation.stage = stage;
}

fn evaluate(operation: &Operation, stage: Stage, expression: &str) {
    let Some(mut params) = dictionary_value_create() else {
        finish(operation);
        return;
    };
    params.set_string(
        Some(&CefString::from("expression")),
        Some(&CefString::from(expression)),
    );
    params.set_int(
        Some(&CefString::from("contextId")),
        operation.borrow().world,
    );
    params.set_bool(Some(&CefString::from("returnByValue")), 1);
    send(operation, stage, "Runtime.evaluate", Some(&mut params));
}

fn batches(texts: Vec<String>) -> VecDeque<Batch> {
    let mut result = VecDeque::new();
    let mut batch = Vec::new();
    let mut size = 0;
    let mut start = 0;
    for (index, text) in texts.into_iter().enumerate() {
        let length = text.encode_utf16().count();
        if !batch.is_empty() && (size + length > 4_500 || batch.len() >= 120) {
            result.push_back(Batch {
                start,
                texts: std::mem::take(&mut batch),
            });
            size = 0;
            start = index;
        }
        size += length;
        batch.push(text);
    }
    if !batch.is_empty() {
        result.push_back(Batch {
            start,
            texts: batch,
        });
    }
    result.truncate(25);
    result
}

fn next_batch(operation: &Operation) {
    if !current(operation) {
        finish(operation);
        return;
    }
    let batch = operation.borrow_mut().pending.pop_front();
    let Some(batch) = batch else {
        if operation.borrow().completed == 0 {
            evaluate(operation, Stage::Clear, "window.__scbOriginal = null");
        } else {
            finish(operation);
        }
        return;
    };
    let (mut context, language) = {
        let operation = operation.borrow();
        (operation.context.clone(), operation.language.clone())
    };
    let weak = Rc::downgrade(operation);
    let start = batch.start;
    match cef_transport::translate(&mut context, &batch.texts, &language, move |result| {
        let Some(operation) = weak.upgrade() else {
            return;
        };
        operation.borrow_mut().request = None;
        if !current(&operation) {
            finish(&operation);
            return;
        }
        if let Ok(Some(texts)) = result {
            let Ok(texts) = serde_json::to_string(&texts) else {
                next_batch(&operation);
                return;
            };
            let expression = format!(
                "((start,texts)=>{{texts.forEach((text,index)=>{{const node=window.__scbNodes[start+index];window.__scbOriginal.set(node,node.textContent);node.textContent=text;}})}})({start},{texts})"
            );
            evaluate(&operation, Stage::Apply, &expression);
        } else {
            next_batch(&operation);
        }
    }) {
        Ok(request) => operation.borrow_mut().request = Some(request),
        Err(_) => next_batch(operation),
    }
}

wrap_dev_tools_message_observer! {
    struct TranslateObserver { operation: Weak<RefCell<Translation>> }
    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(&self, _browser: Option<&mut Browser>, id: i32, success: i32, data: Option<&[u8]>) {
            let Some(operation) = self.operation.upgrade() else { return };
            let (expected, stage) = { let operation = operation.borrow(); (operation.message_id, operation.stage) };
            if id != expected { return; }
            if success == 0 || !current(&operation) { finish(&operation); return; }
            let Some(value) = data.and_then(|data| serde_json::from_slice::<Value>(data).ok()) else { finish(&operation); return };
            match stage {
                Stage::FrameTree => {
                    let Some(frame) = value.pointer("/frameTree/frame/id").and_then(Value::as_str) else { finish(&operation); return };
                    let Some(mut params) = dictionary_value_create() else { finish(&operation); return };
                    params.set_string(Some(&CefString::from("frameId")), Some(&CefString::from(frame)));
                    params.set_string(Some(&CefString::from("worldName")), Some(&CefString::from("scTerraTranslate")));
                    send(&operation, Stage::World, "Page.createIsolatedWorld", Some(&mut params));
                }
                Stage::World => {
                    let Some(world) = value.get("executionContextId").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()) else { finish(&operation); return };
                    operation.borrow_mut().world = world;
                    evaluate(&operation, Stage::Collect, COLLECT);
                }
                Stage::Collect => {
                    if value.get("exceptionDetails").is_some() { finish(&operation); return; }
                    let Some(result) = value.pointer("/result/value") else { finish(&operation); return };
                    if result.is_null() { finish(&operation); return; }
                    let Some(texts) = result.as_array().and_then(|items| items.iter().map(|item| item.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>()) else { finish(&operation); return };
                    operation.borrow_mut().pending = batches(texts);
                    next_batch(&operation);
                }
                Stage::Apply => {
                    if value.get("exceptionDetails").is_none() { operation.borrow_mut().completed += 1; }
                    next_batch(&operation);
                }
                Stage::Clear => finish(&operation),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::batches;

    #[test]
    fn google_batches_keep_order_and_apply_original_limits() {
        let texts = vec!["x".repeat(2_300), "y".repeat(2_300), "z".into()];
        let groups = batches(texts);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].start, 0);
        assert_eq!(groups[1].start, 1);
        assert_eq!(groups[1].texts[1], "z");
        let groups = batches(vec!["a".into(); 241]);
        assert_eq!(
            groups
                .iter()
                .map(|batch| batch.texts.len())
                .collect::<Vec<_>>(),
            [120, 120, 1]
        );
        assert_eq!(batches(vec!["😀".repeat(2_251); 26]).len(), 25);
    }
}
