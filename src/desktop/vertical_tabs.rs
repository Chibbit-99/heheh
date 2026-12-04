use std::{
    cell::{Cell, RefCell},
    fmt::Write,
};

use base64::Engine;
use cef::*;
use scterra::{
    navigation::is_new_tab,
    profile::Workspace,
    resize_handle::{Edge, ResizeHandle},
    tab_tools::schedule::WorkspaceSchedule,
    workspace_editor_view::{WORKSPACE_DAYS, WorkspaceEditorDraft},
};
use url::Url;

use super::{Command, WindowId, active_chrome, chrome::TabLabel, client, enqueue, pages, state};

pub(super) const ACTION_HOST: &str = "sc-sidebar.invalid";
pub(super) const MIN_SIDEBAR_WIDTH: i32 = 168;
pub(super) const MAX_SIDEBAR_WIDTH: i32 = 380;
pub(super) const DEFAULT_SIDEBAR_WIDTH: i32 = 240;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkspaceEditor {
    New,
    Existing(u64),
}

#[derive(Clone)]
pub(super) enum DraftUpdate {
    ToggleFocus,
    ToggleSchedule,
    ToggleDay(u8),
    Times,
}

pub struct SidebarView {
    pub view: BrowserView,
    markup: RefCell<String>,
    flags: RefCell<Vec<String>>,
    pub(super) editing: Cell<Option<WorkspaceEditor>>,
    pub(super) draft: RefCell<Option<WorkspaceEditorDraft>>,
    pub(super) invalid_workspace_name: Cell<bool>,
}

impl SidebarView {
    pub fn create(window: WindowId, context: &mut RequestContext) -> Option<Self> {
        let css = pages::styles();
        let sidebar = include_str!("vertical_tabs.css");
        let html = format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; font-src data:; base-uri 'none'; form-action https://sc-sidebar.invalid\"><style>{css}{sidebar}</style></head><body></body></html>"
        );
        let encoded = base64::engine::general_purpose::STANDARD.encode(html);
        let address = format!("data:text/html;base64,{encoded}");
        let url = CefString::from(address.as_str());
        let mut client = SidebarClient::new(window, address);
        let view = browser_view_create(
            Some(&mut client),
            Some(&url),
            Some(&BrowserSettings::default()),
            None,
            Some(context),
            Some(&mut SidebarDelegate::new()),
        )?;
        view.set_prefer_accelerators(1);
        Some(Self {
            view,
            markup: RefCell::new(String::new()),
            flags: RefCell::new(Vec::new()),
            editing: Cell::new(None),
            draft: RefCell::new(None),
            invalid_workspace_name: Cell::new(false),
        })
    }

    pub(super) fn set_editor(&self, target: Option<WorkspaceEditor>, workspaces: &[Workspace]) {
        self.editing.set(target);
        self.invalid_workspace_name.set(false);
        let next = target.and_then(|editor| match editor {
            WorkspaceEditor::New => Some(WorkspaceEditorDraft::new_workspace()),
            WorkspaceEditor::Existing(id) => workspaces.iter().find(|ws| ws.id == id).map(|ws| {
                WorkspaceEditorDraft::existing(
                    ws.id,
                    ws.name.clone(),
                    ws.focus,
                    ws.schedule.clone(),
                    ws.id != 0,
                )
            }),
        });
        self.draft.replace(next);
    }

    pub(super) fn apply_draft_update(
        &self,
        update: DraftUpdate,
        name: Option<&str>,
        from: Option<&str>,
        to: Option<&str>,
    ) {
        let mut borrow = self.draft.borrow_mut();
        let Some(draft) = borrow.as_mut() else {
            return;
        };
        if let Some(name) = name {
            draft.name = name.into();
        }
        if let Some(from) = from.filter(|val| !val.is_empty()) {
            draft.set_from(from);
        }
        if let Some(to) = to.filter(|val| !val.is_empty()) {
            draft.set_to(to);
        }
        match update {
            DraftUpdate::ToggleFocus => draft.focus = !draft.focus,
            DraftUpdate::ToggleSchedule => draft.scheduled = !draft.scheduled,
            DraftUpdate::ToggleDay(day) => draft.toggle_day(day),
            DraftUpdate::Times => {}
        }
        self.invalid_workspace_name.set(false);
    }

    pub(super) fn build_submission(
        &self,
        name: &str,
        from: &str,
        to: &str,
    ) -> (bool, Option<WorkspaceSchedule>) {
        let mut borrow = self.draft.borrow_mut();
        if let Some(draft) = borrow.as_mut() {
            draft.name = name.into();
            if !from.is_empty() {
                draft.set_from(from);
            }
            if !to.is_empty() {
                draft.set_to(to);
            }
            if let Some(payload) = draft.save_payload() {
                (payload.focus, payload.schedule)
            } else {
                (draft.focus, draft.scheduled.then(|| draft.schedule.clone()))
            }
        } else {
            (false, None)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &self,
        tabs: &[TabLabel],
        collapsed: bool,
        sidebar_width: i32,
        dark: bool,
        workspaces: &[Workspace],
        active: u64,
        flags: &[String],
    ) {
        let draft = self.draft.borrow().clone();
        let markup = markup(
            tabs,
            collapsed,
            sidebar_width,
            dark,
            workspaces,
            active,
            self.editing.get(),
            draft.as_ref(),
            self.invalid_workspace_name.get(),
        );
        let flags_changed = *self.flags.borrow() != flags;
        if flags_changed {
            self.flags.replace(flags.to_vec());
        }
        if *self.markup.borrow() == markup && !flags_changed {
            return;
        }
        self.markup.replace(markup);
        self.paint();
    }

    pub fn run_script(&self, code: &str) {
        if code.is_empty() {
            return;
        }
        let Some(frame) = self.view.browser().and_then(|browser| browser.main_frame()) else {
            return;
        };
        if !CefString::from(&frame.url())
            .to_string()
            .starts_with("data:text/html;base64,")
        {
            return;
        }
        frame.execute_java_script(Some(&CefString::from(code)), None, 0);
    }

    pub fn paint(&self) {
        let Some(frame) = self.view.browser().and_then(|browser| browser.main_frame()) else {
            return;
        };
        // This view only hosts the built-in sidebar document. Every displayed string is escaped.
        if !CefString::from(&frame.url())
            .to_string()
            .starts_with("data:text/html;base64,")
        {
            return;
        }
        let Ok(html) = serde_json::to_string(&*self.markup.borrow()) else {
            return;
        };
        let flags_borrow = self.flags.borrow();
        let flag_refs = flags_borrow.iter().map(String::as_str).collect::<Vec<_>>();
        let fun_script = scterra::fun_flags::apply_fun_flags_script(&flag_refs);
        let paint = paint_script(&html, &fun_script);
        let script = CefString::from(paint.as_str());
        frame.execute_java_script(Some(&script), None, 0);
    }
}

/// Draws the sidebar's markup in its document. A repaint that arrives while a button is held down
/// waits until the press ends and its click has fired: replacing the body under the pointer would
/// drop the click, as a tab finishing loading could do to the press on Collapse.
fn paint_script(html: &str, fun_script: &str) -> String {
    PAINT_SCRIPT
        .replace("__ACTION_HOST__", ACTION_HOST)
        .replace("__MIN_W__", &MIN_SIDEBAR_WIDTH.to_string())
        .replace("__MAX_W__", &MAX_SIDEBAR_WIDTH.to_string())
        .replace("__DEF_W__", &DEFAULT_SIDEBAR_WIDTH.to_string())
        .replace("__FUN_SCRIPT__", fun_script)
        .replace("__MARKUP__", html)
}

const PAINT_SCRIPT: &str = r#"{
  const sidebar = (window.__scSidebar ??= (() => {
    const state = { pressing: false, pending: null, lastSepTap: 0 };
    state.apply = (html) => {
      const previous = document.getElementById('workspace-name');
      const draft = previous?.value;
      const target = previous?.form?.action;
      const focused = document.activeElement === previous;
      const activeWsAction = document.activeElement?.getAttribute?.('data-ws-action');
      const activeWsDay = document.activeElement?.getAttribute?.('data-ws-day');
      const activeId = document.activeElement?.id;
      const focusedSep = document.activeElement?.getAttribute?.('role') === 'separator';
      document.body.innerHTML = html;
      const editor = document.getElementById('workspace-name');
      if (editor) {
        if (draft !== undefined && target === editor.form.action) {
          editor.value = draft;
          if (focused) editor.focus();
          else if (activeWsAction) document.querySelector(`[data-ws-action="${activeWsAction}"]`)?.focus();
          else if (activeWsDay) document.querySelector(`[data-ws-day="${activeWsDay}"]`)?.focus();
          else if (activeId) document.getElementById(activeId)?.focus();
        } else {
          editor.focus();
          editor.select();
        }
        const form = editor.form;
        const syncParams = (extra) => {
          const p = new URLSearchParams(extra);
          p.set('name', editor.value);
          const fromEl = document.getElementById('ws-from');
          const toEl = document.getElementById('ws-to');
          if (fromEl) p.set('from', fromEl.value);
          if (toEl) p.set('to', toEl.value);
          location.replace('https://__ACTION_HOST__/workspace-draft?' + p.toString());
        };
        form?.addEventListener('click', (e) => {
          const t = e.target;
          if (!(t instanceof Element)) return;
          const act = t.closest('[data-ws-action]');
          if (act) { e.preventDefault(); syncParams({ toggle: act.getAttribute('data-ws-action') }); return; }
          const day = t.closest('[data-ws-day]');
          if (day) { e.preventDefault(); syncParams({ day: day.getAttribute('data-ws-day') }); return; }
          if (!t.closest('input,button,a,label')) editor.focus();
        });
        document.getElementById('ws-from')?.addEventListener('change', () => syncParams({}));
        document.getElementById('ws-to')?.addEventListener('change', () => syncParams({}));
      }
      const sep = document.querySelector('[role="separator"]');
      if (sep) {
        if (focusedSep) sep.focus();
        const clamp = (n) => Math.max(__MIN_W__, Math.min(__MAX_W__, Math.round(n)));
        sep.addEventListener('keydown', (e) => {
          const cur = Number(sep.getAttribute('aria-valuenow')) || __DEF_W__;
          if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
            e.preventDefault();
            const next = clamp(cur + (e.key === 'ArrowRight' ? 16 : -16));
            sep.setAttribute('aria-valuenow', String(next));
            location.replace('https://__ACTION_HOST__/resize/' + next);
          }
        });
        sep.addEventListener('dblclick', (e) => {
          e.preventDefault();
          location.replace('https://__ACTION_HOST__/resize/__DEF_W__');
        });
        sep.addEventListener('pointerdown', (e) => {
          if (e.button !== 0) return;
          const now = Date.now();
          if (now - state.lastSepTap < 400) {
            state.lastSepTap = 0;
            location.replace('https://__ACTION_HOST__/resize/__DEF_W__');
            return;
          }
          state.lastSepTap = now;
          sep.focus();
          const startX = e.screenX;
          const startW = Number(sep.getAttribute('aria-valuenow')) || __DEF_W__;
          let lastW = startW;
          let captured = false;
          const onMove = (ev) => {
            if (!captured && Math.abs(ev.screenX - startX) >= 2) {
              captured = true;
              sep.setPointerCapture(e.pointerId);
            }
            if (!captured) return;
            const next = clamp(startW + (ev.screenX - startX));
            if (next !== lastW) {
              lastW = next;
              location.replace('https://__ACTION_HOST__/resize/' + next);
            }
          };
          const onEnd = () => {
            sep.removeEventListener('pointermove', onMove);
            sep.removeEventListener('pointerup', onEnd);
            sep.removeEventListener('pointercancel', onEnd);
          };
          sep.addEventListener('pointermove', onMove);
          sep.addEventListener('pointerup', onEnd);
          sep.addEventListener('pointercancel', onEnd);
        });
      }
    };
    addEventListener('pointerdown', (e) => {
      if (!(e.target instanceof Element) || !e.target.closest('[role="separator"]')) {
        state.pressing = true;
      }
    }, true);
    const release = () => setTimeout(() => {
      state.pressing = false;
      if (state.pending !== null) {
        const next = state.pending;
        state.pending = null;
        state.apply(next);
      }
    }, 0);
    addEventListener('pointerup', release, true);
    addEventListener('pointercancel', release, true);
    addEventListener('blur', release);
    return state;
  })());
  const html = __MARKUP__;
  if (sidebar.pressing) sidebar.pending = html;
  else sidebar.apply(html);
  __FUN_SCRIPT__
}"#;

fn icon(paths: &str) -> String {
    format!(
        "<svg aria-hidden=\"true\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{paths}</svg>"
    )
}

// SVG icon paths from the original renderer's Lucide icon set.
const GLOBE: &str = r#"<circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 0 20 15.3 15.3 0 0 1 0-20"/>"#;
const HOUSE: &str =
    r#"<path d="m3 10 9-7 9 7v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M9 21v-6h6v6"/>"#;
const CLOSE: &str = r#"<path d="m18 6-12 12M6 6l12 12"/>"#;
const PLUS: &str = r#"<path d="M12 5v14M5 12h14"/>"#;
const SEARCH: &str = r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#;
const COLLAPSE: &str =
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18m7-6-3-3 3-3"/>"#;
const EXPAND: &str =
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18m5-6 3-3-3-3"/>"#;
const PIN: &str = r#"<path d="M16 9V4l1-1H7l1 1v5c0 2-2 3-3 4v2h14v-2c-1-1-3-2-3-4zM12 15v7"/>"#;
const LOADING: &str = r#"<path d="M21 12a9 9 0 1 1-9-9"/>"#;

#[allow(clippy::too_many_arguments)]
fn markup(
    tabs: &[TabLabel],
    collapsed: bool,
    sidebar_width: i32,
    dark: bool,
    workspaces: &[Workspace],
    active: u64,
    editing: Option<WorkspaceEditor>,
    draft: Option<&WorkspaceEditorDraft>,
    invalid_name: bool,
) -> String {
    let theme = if dark { "dark" } else { "light" };
    let state = if collapsed { " collapsed" } else { "" };
    let mut result = format!(
        "<aside class=\"sidebar{state}\" data-theme=\"{theme}\" aria-label=\"Sidebar\"><div class=\"tab-list\" role=\"tablist\" aria-orientation=\"vertical\" aria-label=\"Tabs\">"
    );
    for tab in tabs {
        let title = pages::escape(&tab.title);
        let url = pages::escape(&tab.url);
        let id = tab.id;
        let class = if tab.split { "row split" } else { "row" };
        let selected = tab.active;
        let mark = if tab.loading {
            LOADING
        } else if tab.pinned {
            PIN
        } else if is_new_tab(&tab.url) {
            HOUSE
        } else {
            GLOBE
        };
        let _ = write!(
            result,
            "<div class=\"{class}\" data-selected=\"{selected}\"><a role=\"tab\" aria-selected=\"{selected}\" aria-label=\"{title}\" title=\"{title} · {url}\" href=\"https://{ACTION_HOST}/activate/{id}\">{}<span class=\"title\">{title}</span></a>",
            icon(mark)
        );
        if !tab.pinned {
            let _ = write!(
                result,
                "<a class=\"tab-close\" href=\"https://{ACTION_HOST}/close/{id}\" aria-label=\"Close {title}\" title=\"Close {title}\">{}</a>",
                icon(CLOSE)
            );
        }
        result.push_str("</div>");
    }
    let (toggle, toggle_label) = if collapsed {
        (EXPAND, "Expand tabs")
    } else {
        (COLLAPSE, "Collapse tabs")
    };
    let _ = write!(
        result,
        "<a class=\"new-tab\" href=\"https://{ACTION_HOST}/new\" aria-label=\"New tab\" title=\"New tab\">{}<span class=\"title\">New tab</span></a></div>",
        icon(PLUS)
    );
    let fallback_draft;
    let resolved_draft = match (editing, draft) {
        (Some(_), Some(existing)) => Some(existing),
        (Some(WorkspaceEditor::New), None) => {
            fallback_draft = WorkspaceEditorDraft::new_workspace();
            Some(&fallback_draft)
        }
        (Some(WorkspaceEditor::Existing(id)), None) => {
            if let Some(ws) = workspaces.iter().find(|ws| ws.id == id) {
                fallback_draft = WorkspaceEditorDraft::existing(
                    ws.id,
                    ws.name.clone(),
                    ws.focus,
                    ws.schedule.clone(),
                    ws.id != 0,
                );
                Some(&fallback_draft)
            } else {
                None
            }
        }
        (None, _) => None,
    };
    if let Some(draft) = resolved_draft {
        let view = draft.view();
        let title = view.dialog_label;
        let action = view.submit_label;
        let route = match draft.id {
            Some(id) => format!("workspace-save/{id}"),
            None => "workspace-save".to_owned(),
        };
        let name = pages::escape(&draft.name);
        let remove = if draft.can_remove {
            let id = draft.id.unwrap_or_default();
            format!(
                r#"<a class="workspace-remove" href="https://{ACTION_HOST}/workspace-remove/{id}">Remove</a>"#
            )
        } else {
            String::new()
        };
        let error = if invalid_name {
            r#"<small role="alert">Enter a valid, unique workspace name.</small>"#
        } else {
            ""
        };
        let focus_checked = draft.focus;
        let sched_checked = draft.scheduled;
        let mut schedule_fields = String::new();
        if draft.scheduled {
            let mut days_html = String::new();
            for (day, short, day_name) in WORKSPACE_DAYS {
                let pressed = draft.schedule.days.contains(&day);
                let _ = write!(
                    days_html,
                    r#"<button type="button" class="ws-day" data-ws-day="{day}" aria-pressed="{pressed}" aria-label="{day_name}" title="{day_name}">{short}</button>"#,
                );
            }
            let from = pages::escape(&draft.schedule.from);
            let to = pages::escape(&draft.schedule.to);
            let _ = write!(
                schedule_fields,
                r#"<div class="ws-schedule"><div class="ws-days" role="group" aria-label="Days">{days_html}</div><div class="ws-times"><label><span>From</span><input id="ws-from" type="time" name="from" aria-label="From" value="{from}"></label><label><span>To</span><input id="ws-to" type="time" name="to" aria-label="To" value="{to}"></label></div></div>"#
            );
        }
        let _ = write!(
            result,
            r#"<form role="dialog" aria-label="{title}" class="workspace-editor" method="get" action="https://{ACTION_HOST}/{route}"><label for="workspace-name">{title}</label><input id="workspace-name" name="name" aria-label="Workspace name" placeholder="Work, study, travel…" value="{name}" maxlength="40" required>{error}<div class="ws-toggle-row"><div class="ws-toggle-copy"><span>Focus Mode</span><small>Hide bookmarks bar &amp; sidebar icons</small></div><button type="button" role="switch" class="ws-switch" data-ws-action="focus" aria-checked="{focus_checked}" aria-label="Focus Mode in this workspace"></button></div><div class="ws-toggle-row"><div class="ws-toggle-copy"><span>Switch to it by itself</span><small>During set hours on selected days</small></div><button type="button" role="switch" class="ws-switch" data-ws-action="schedule" aria-checked="{sched_checked}" aria-label="Switch to this workspace on a schedule"></button></div>{schedule_fields}<div class="ws-actions">{remove}<a href="https://{ACTION_HOST}/workspace-cancel">Cancel</a><button type="submit">{action}</button></div></form>"#
        );
    }
    result.push_str(
        "<div class=\"sidebar-footer\"><div class=\"workspaces\" aria-label=\"Workspaces\">",
    );
    let single = workspaces.len() == 1 && !collapsed;
    for workspace in workspaces {
        let name = pages::escape(&workspace.name);
        let letter = workspace
            .name
            .chars()
            .next()
            .map_or_else(String::new, |letter| letter.to_uppercase().to_string());
        let label = if single {
            format!("<span class=\"workspace-dot\"></span>{name}")
        } else {
            pages::escape(&letter)
        };
        let pressed = workspace.id == active;
        let id = workspace.id;
        let _ = write!(
            result,
            "<a class=\"workspace-choice\" href=\"https://{ACTION_HOST}/workspace/{id}\" aria-label=\"{name}\" title=\"{name}\" aria-current=\"{pressed}\">{label}</a>"
        );
    }
    let _ = write!(
        result,
        "<a href=\"https://{ACTION_HOST}/workspace-new\" aria-label=\"New workspace\" title=\"New workspace\">{}</a></div><a href=\"https://{ACTION_HOST}/search\" aria-label=\"Search tabs\" title=\"Search tabs (Ctrl+Shift+E)\">{}</a><a href=\"https://{ACTION_HOST}/collapse\" aria-label=\"{toggle_label}\" title=\"{toggle_label}\">{}</a></div>",
        icon(PLUS),
        icon(SEARCH),
        icon(toggle)
    );
    if !collapsed
        && let Some(handle) = ResizeHandle::new(
            Edge::Right,
            f64::from(sidebar_width.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH)),
            f64::from(MIN_SIDEBAR_WIDTH),
            f64::from(MAX_SIDEBAR_WIDTH),
            true,
        )
    {
        let sep = handle.separator_view("Resize sidebar");
        let _ = write!(
            result,
            r#"<div role="{}" class="resize-handle resize-end {}" aria-label="{}" aria-orientation="{}" aria-valuenow="{}" aria-valuemin="{}" aria-valuemax="{}" tabindex="{}" title="{}"></div>"#,
            sep.role,
            sep.edge.position_class(),
            pages::escape(&sep.aria_label),
            sep.aria_orientation,
            sep.aria_valuenow,
            sep.aria_valuemin,
            sep.aria_valuemax,
            sep.tabindex,
            pages::escape(sep.title.unwrap_or_default()),
        );
    }
    result.push_str("</aside>");

    result
}

wrap_browser_view_delegate! {
    struct SidebarDelegate {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

wrap_client! {
    struct SidebarClient { window: WindowId, address: String }
    impl Client {
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(SidebarKeys::new(self.window))
        }
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(super::tab_utility_actions::SidebarContextMenu::new(self.window))
        }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(client::LifespanEvents::new(0, 0))
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(SidebarLoad::new(self.window))
        }
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(SidebarActions::new(self.window, self.address.clone()))
        }
    }
}

wrap_keyboard_handler! {
    struct SidebarKeys { window: WindowId }

    impl KeyboardHandler {
        fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut sys::XEvent>, _shortcut: Option<&mut i32>) -> i32 {
            let Some(event) = event.filter(|e| e.type_ == KeyEventType::RAWKEYDOWN) else {
                return 0;
            };
            if super::popup_overlay::handle_key_code(self.window, event.windows_key_code) {
                return 1;
            }
            if event.windows_key_code == 27
                && state(self.window).and_then(|window| active_chrome(&window)).is_some_and(|chrome| chrome.workspace_editor().is_some())
            {
                enqueue(self.window, Command::EditWorkspace(None));
                return 1;
            }
            if event.modifiers == 0
                && matches!(event.windows_key_code, 37 | 39)
                && let Some(window) = state(self.window)
                && active_chrome(&window).is_some_and(|chrome| chrome.workspace_editor().is_none())
            {
                let step = if event.windows_key_code == 39 { 16 } else { -16 };
                let next = window
                    .borrow()
                    .profile
                    .lock()
                    .ok()
                    .filter(|p| !p.data.settings.sidebar_collapsed)
                    .map(|p| (p.data.settings.sidebar_width + step).clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH));
                if let Some(width) = next {
                    enqueue(self.window, Command::ResizeSidebar(width));
                    return 1;
                }
            }
            0
        }
    }
}

wrap_load_handler! {
    struct SidebarLoad { window: WindowId }
    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            if frame.is_some_and(|frame| frame.is_main() != 0)
                && let Some(window) = state(self.window)
                && let Some(chrome) = active_chrome(&window)
            {
                chrome.paint_sidebar();
            }
        }
    }
}

wrap_request_handler! {
    struct SidebarActions { window: WindowId, address: String }
    impl RequestHandler {
        fn on_before_browse(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, _gesture: i32, redirected: i32) -> i32 {
            let (Some(frame), Some(request)) = (frame, request) else { return 1 };
            if frame.is_main() == 0 || redirected != 0 {
                return 1;
            }
            let raw = CefString::from(&request.url()).to_string();
            let current = CefString::from(&frame.url()).to_string();
            if matches!(current.as_str(), "" | "about:blank") && raw == self.address {
                return 0;
            }
            if current != self.address {
                return 1;
            }
            let Ok(route) = Url::parse(&raw) else { return 1 };
            if route.host_str() != Some(ACTION_HOST) || route.scheme() != "https" {
                return 1;
            }
            let mut path = route.path().trim_start_matches('/').split('/');
            let command = match path.next() {
                Some("activate") => path.next().and_then(|id| id.parse().ok()).map(Command::Activate),
                Some("close") => path.next().and_then(|id| id.parse().ok()).map(|id| Command::CloseTab(Some(id))),
                Some("new") => Some(Command::NewTab),
                Some("search") => Some(Command::SearchTabs),
                Some("collapse") => Some(Command::CollapseSidebar),
                Some("resize") => path
                    .next()
                    .and_then(|w| w.parse::<i32>().ok())
                    .map(|w| Command::ResizeSidebar(w.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH))),
                Some("workspace") => path.next().and_then(|id| id.parse().ok()).map(Command::SwitchWorkspace),
                Some("workspace-new") => Some(Command::EditWorkspace(Some(WorkspaceEditor::New))),
                Some("workspace-cancel") => Some(Command::EditWorkspace(None)),
                Some("workspace-draft") => {
                    let name = pages::parameter(&route, "name");
                    let from = pages::parameter(&route, "from");
                    let to = pages::parameter(&route, "to");
                    let update = match pages::parameter(&route, "toggle").as_str() {
                        "focus" => Some(DraftUpdate::ToggleFocus),
                        "schedule" => Some(DraftUpdate::ToggleSchedule),
                        _ => pages::parameter(&route, "day")
                            .parse::<u8>()
                            .ok()
                            .filter(|&d| d < 7)
                            .map(DraftUpdate::ToggleDay)
                            .or(Some(DraftUpdate::Times)),
                    };
                    update.map(|u| Command::WorkspaceDraft(u, name, from, to))
                }
                Some("workspace-save") => {
                    let name = pages::parameter(&route, "name");
                    let from = pages::parameter(&route, "from");
                    let to = pages::parameter(&route, "to");
                    match path.next() {
                        Some(id) => id
                            .parse()
                            .ok()
                            .map(|id| Command::SaveWorkspace(Some(id), name, from, to)),
                        None => Some(Command::SaveWorkspace(None, name, from, to)),
                    }
                }
                Some("workspace-remove") => path.next().and_then(|id| id.parse().ok()).map(Command::RemoveWorkspace),
                _ => None,
            };
            if let Some(command) = command {
                enqueue(self.window, command);
            }
            1
        }
    }
}

// License for the Lucide SVG paths above.
/*
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

#[cfg(test)]
mod tests {
    use super::PAINT_SCRIPT;

    #[test]
    fn repaints_wait_for_a_press_to_finish() {
        assert_eq!(PAINT_SCRIPT.matches("__MARKUP__").count(), 1);
        // A press holds the repaint, and its release applies it after the click has fired.
        assert!(PAINT_SCRIPT.contains("if (sidebar.pressing) sidebar.pending = html;"));
        assert!(PAINT_SCRIPT.contains("addEventListener('pointerdown'"));
        assert!(PAINT_SCRIPT.contains("addEventListener('pointerup', release, true)"));
        assert!(PAINT_SCRIPT.contains("setTimeout("));
    }
}
