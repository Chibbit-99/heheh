use std::{
    cell::{Cell, RefCell},
    fmt::Write,
};

use base64::Engine;
use cef::*;
use scterra::{navigation::is_new_tab, profile::Workspace};
use url::Url;

use super::{
    Command, WindowId, active_chrome, chrome::TabLabel, client, enqueue, pages,
    show_waiting_tabs, sidebar_sites::Action as SiteAction, state,
};

pub(super) const ACTION_HOST: &str = "sc-sidebar.invalid";
/// Drags, middle clicks and double clicks aren't link clicks, so the sidebar's script reports
/// them as console lines that start with this.
const CONSOLE_PREFIX: &str = "sc-sidebar:";
/// The original's `MIN_SIDEBAR` and `MAX_SIDEBAR`.
const MIN_SIDEBAR: i32 = 180;
const MAX_SIDEBAR: i32 = 480;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkspaceEditor {
    New,
    Existing(u64),
}

/// What the sidebar or the tab strip shows.
pub(super) struct SidebarModel<'a> {
    pub tabs: &'a [TabLabel],
    pub collapsed: bool,
    pub dark: bool,
    pub workspaces: &'a [Workspace],
    pub active: u64,
    pub width: i32,
}

/// What a browser-drawn document shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ViewKind {
    /// The tabs down the side, as the original's `VerticalTabs`.
    Sidebar,
    /// The tabs across the top, as its `TabStrip`.
    Strip,
    /// Markup given to it, as the sidebar sites' rail, header and edge.
    Document,
}

/// One of the browser's own documents in its window: the tab sidebar or strip, or a sidebar site
/// part. Links in it are commands, as are the console lines its script writes.
pub struct SidebarView {
    pub view: BrowserView,
    kind: ViewKind,
    markup: RefCell<String>,
    pub(super) editing: Cell<Option<WorkspaceEditor>>,
    pub(super) invalid_workspace_name: Cell<bool>,
}

impl SidebarView {
    pub(super) fn create(
        window: WindowId,
        context: &mut RequestContext,
        kind: ViewKind,
    ) -> Option<Self> {
        Self::create_with(window, context, kind, String::new())
    }

    /// [`Self::create`], with its markup in the document from the start, so it can be clicked as
    /// soon as it has loaded rather than once it has been painted after that.
    pub(super) fn create_with(
        window: WindowId,
        context: &mut RequestContext,
        kind: ViewKind,
        initial: String,
    ) -> Option<Self> {
        let css = pages::styles();
        let sidebar = include_str!("vertical_tabs.css");
        let html = format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; font-src data:; img-src data:; base-uri 'none'; form-action https://sc-sidebar.invalid\"><style>{css}{sidebar}</style></head><body>{initial}</body></html>"
        );
        let encoded = base64::engine::general_purpose::STANDARD.encode(html);
        let url = CefString::from(format!("data:text/html;base64,{encoded}").as_str());
        let mut client = SidebarClient::new(window);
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
            kind,
            markup: RefCell::new(initial),
            editing: Cell::new(None),
            invalid_workspace_name: Cell::new(false),
        })
    }

    pub(super) fn update(&self, model: &SidebarModel) {
        let editing = self.editing.get();
        let invalid = self.invalid_workspace_name.get();
        let markup = match self.kind {
            ViewKind::Strip => strip_markup(model, editing, invalid),
            _ => markup(model, editing, invalid),
        };
        self.set_markup(markup);
    }

    pub(super) fn set_markup(&self, markup: String) {
        if *self.markup.borrow() == markup {
            return;
        }
        self.markup.replace(markup);
        self.paint();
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
        let script = CefString::from(PAINT_SCRIPT.replace("__MARKUP__", &html).as_str());
        frame.execute_java_script(Some(&script), None, 0);
    }
}

/// Draws the sidebar's markup in its document. A repaint that arrives while a button is held down
/// waits until the press ends and its click has fired: replacing the body under the pointer would
/// drop the click, as a tab finishing loading could do to the press on Collapse. The original's
/// React kept the pressed element, so its clicks always landed. `__MARKUP__` is the JSON string.
///
/// It also keeps the tab list's scroll across repaints, scrolls the strip to keep the open tab in
/// view (the original `TabStrip`'s effect on the open tab and the tab count), turns the wheel into
/// sideways scrolling there, moves tabs by dragging (`Tab`'s drag handlers), closes them with the
/// middle button, opens one with a double click on the sidebar's empty space, and drags the
/// sidebar's edge (`ResizeHandle`).
const PAINT_SCRIPT: &str = r#"{
  const sidebar = (window.__scSidebar ??= (() => {
    const state = { pressing: false, pending: null, drag: null, resize: null, dropped: false };
    const send = (route) => console.info('sc-sidebar:' + route);
    const shown = () => `${document.querySelector('.tab-list [data-active]')?.dataset.tabId}/${document.querySelectorAll('[data-tab-id]').length}`;
    state.reveal = () => {
      const list = document.querySelector('.strip .tab-list');
      const tab = list?.querySelector('[data-active]');
      if (!list || !tab) return;
      // Past the open tab's flares, which stick out either side of it.
      const left = tab.offsetLeft - 12;
      const right = tab.offsetLeft + tab.offsetWidth + 12 - list.clientWidth;
      if (list.scrollLeft > left) list.scrollLeft = left;
      else if (list.scrollLeft < right) list.scrollLeft = right;
    };
    state.apply = (html) => {
      const previous = document.getElementById('workspace-name');
      const draft = previous?.value;
      const target = previous?.form?.action;
      const focused = document.activeElement === previous;
      const list = document.querySelector('.tab-list');
      const scroll = list ? { left: list.scrollLeft, top: list.scrollTop } : null;
      const before = shown();
      document.body.innerHTML = html;
      const next = document.querySelector('.tab-list');
      if (next && scroll) {
        next.scrollLeft = scroll.left;
        next.scrollTop = scroll.top;
      }
      if (shown() !== before) requestAnimationFrame(state.reveal);
      const editor = document.getElementById('workspace-name');
      if (editor) {
        if (draft !== undefined && target === editor.form.action) {
          editor.value = draft;
          if (focused) editor.focus();
        } else {
          editor.focus();
          editor.select();
        }
      }
    };
    addEventListener('pointerdown', () => { state.pressing = true }, true);
    const release = () => setTimeout(() => {
      state.pressing = false;
      if (state.pending !== null) {
        const html = state.pending;
        state.pending = null;
        state.apply(html);
      }
    }, 0);
    addEventListener('pointerup', release, true);
    addEventListener('pointercancel', release, true);
    addEventListener('blur', release);

    const finishResize = () => {
      const resize = state.resize;
      state.resize = null;
      delete resize.handle.dataset.dragging;
      send(`${resize.handle.dataset.route}-save/${resize.latest}`);
    };
    const clampWidth = (handle, width) => Math.round(Math.min(Number(handle.getAttribute('aria-valuemax')), Math.max(Number(handle.getAttribute('aria-valuemin')), width)));
    const endDrag = () => {
      const drag = state.drag;
      state.drag = null;
      if (drag?.moved) delete drag.tab.dataset.dragging;
      return drag?.moved ? drag : null;
    };
    addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      const handle = event.target.closest('.resize-handle');
      if (handle) {
        event.preventDefault();
        const start = Number(handle.getAttribute('aria-valuenow'));
        const sign = handle.dataset.edge === 'left' ? -1 : 1;
        state.resize = { handle, sign, x: event.screenX, start, latest: start, released: 0 };
        handle.dataset.dragging = '';
        handle.setPointerCapture(event.pointerId);
        return;
      }
      const tab = !event.target.closest('.tab-close') && event.target.closest('[data-tab-id]');
      state.drag = tab ? { tab, x: event.clientX, y: event.clientY, moved: false } : null;
    });
    addEventListener('pointermove', (event) => {
      const resize = state.resize;
      if (resize) {
        // Several moves with no button held mean it was let go somewhere that couldn't report it.
        if (event.buttons === 0) {
          if (++resize.released >= 3) finishResize();
          return;
        }
        resize.released = 0;
        const width = clampWidth(resize.handle, resize.start + (event.screenX - resize.x) * resize.sign);
        if (width !== resize.latest) {
          resize.latest = width;
          resize.handle.setAttribute('aria-valuenow', width);
          send(`${resize.handle.dataset.route}/${width}`);
        }
        return;
      }
      const drag = state.drag;
      if (!drag) return;
      if (!drag.moved) {
        if (Math.abs(event.clientX - drag.x) + Math.abs(event.clientY - drag.y) < 6) return;
        drag.moved = true;
        drag.tab.dataset.dragging = '';
      }
      const over = document.elementFromPoint(event.clientX, event.clientY)?.closest('[data-tab-id]');
      if (!over || over === drag.tab || over.parentElement !== drag.tab.parentElement) return;
      // It moves once the pointer passes the middle of the tab it's over, across in a row of tabs.
      const rect = over.getBoundingClientRect();
      const past = over.parentElement.dataset.flow === 'row' ? event.clientX - rect.left > rect.width / 2 : event.clientY - rect.top > rect.height / 2;
      const tabs = [...document.querySelectorAll('[data-tab-id]')];
      const from = tabs.indexOf(drag.tab);
      const to = tabs.indexOf(over);
      if (from < to && past) over.after(drag.tab);
      else if (from > to && !past) over.before(drag.tab);
    });
    addEventListener('pointerup', () => {
      if (state.resize) return finishResize();
      const drag = endDrag();
      if (!drag) return;
      // The click that ends a drag doesn't open the tab.
      state.dropped = true;
      setTimeout(() => { state.dropped = false }, 0);
      send(`move/${drag.tab.dataset.tabId}/${[...document.querySelectorAll('[data-tab-id]')].indexOf(drag.tab)}`);
    });
    addEventListener('pointercancel', () => {
      if (state.resize) finishResize();
      endDrag();
    });
    addEventListener('click', (event) => {
      if (!state.dropped) return;
      event.preventDefault();
      event.stopPropagation();
    }, true);
    addEventListener('mousedown', (event) => { if (event.button === 1) event.preventDefault() });
    addEventListener('auxclick', (event) => {
      const tab = event.button === 1 && event.target.closest('[data-tab-id]');
      if (!tab) return;
      event.preventDefault();
      send(`close/${tab.dataset.tabId}`);
    });
    // Like Firefox, double-clicking the empty space opens a new tab.
    addEventListener('dblclick', (event) => {
      if (event.target.matches('.sidebar .tab-list')) send('new');
    });
    addEventListener('wheel', (event) => {
      const list = event.target.closest('.strip .tab-list');
      if (!list || event.deltaY === 0 || list.scrollWidth <= list.clientWidth) return;
      event.preventDefault();
      list.scrollLeft += event.deltaY;
    }, { passive: false });
    addEventListener('keydown', (event) => {
      const handle = event.target.closest?.('.resize-handle');
      if (!handle || (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')) return;
      event.preventDefault();
      const sign = handle.dataset.edge === 'left' ? -1 : 1;
      const width = clampWidth(handle, Number(handle.getAttribute('aria-valuenow')) + (event.key === 'ArrowRight' ? 16 : -16) * sign);
      handle.setAttribute('aria-valuenow', width);
      send(`${handle.dataset.route}-save/${width}`);
    });
    // Split view's divider sets the left card's share of the room, in thousandths.
    const split = { divider: null, latest: 0, released: 0 };
    const showSplit = (share) => {
      const [left, right] = document.querySelectorAll('.split-card');
      if (left && right) {
        left.style.flexGrow = share;
        right.style.flexGrow = 1000 - share;
      }
      split.divider?.setAttribute('aria-valuenow', share);
    };
    const splitRoom = (divider) => divider.parentElement.getBoundingClientRect().width - 12 - divider.offsetWidth;
    const endSplit = () => {
      delete split.divider.dataset.dragging;
      split.divider = null;
      send(`split-ratio-save/${split.latest}`);
    };
    addEventListener('pointerdown', (event) => {
      const divider = event.button === 0 && event.target.closest('.split-divider');
      if (!divider) return;
      event.preventDefault();
      Object.assign(split, { divider, latest: Number(divider.getAttribute('aria-valuenow')), released: 0 });
      divider.dataset.dragging = '';
      divider.setPointerCapture(event.pointerId);
    });
    addEventListener('pointermove', (event) => {
      const divider = split.divider;
      if (!divider) return;
      if (event.buttons === 0) {
        if (++split.released >= 3) endSplit();
        return;
      }
      split.released = 0;
      const bar = divider.parentElement.getBoundingClientRect();
      const left = event.clientX - bar.left - 6 - divider.offsetWidth / 2;
      const share = Math.round(Math.min(800, Math.max(200, (left / splitRoom(divider)) * 1000)));
      if (share === split.latest) return;
      split.latest = share;
      showSplit(share);
      send(`split-ratio/${share}`);
    });
    addEventListener('pointerup', () => { if (split.divider) endSplit() });
    addEventListener('pointercancel', () => { if (split.divider) endSplit() });
    addEventListener('dblclick', (event) => {
      if (!event.target.closest('.split-divider')) return;
      showSplit(500);
      send('split-reset');
    });
    addEventListener('keydown', (event) => {
      const divider = event.target.closest?.('.split-divider');
      if (!divider || (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')) return;
      event.preventDefault();
      const step = (16 / Math.max(1, splitRoom(divider))) * 1000 * (event.key === 'ArrowRight' ? 1 : -1);
      const share = Math.round(Math.min(800, Math.max(200, Number(divider.getAttribute('aria-valuenow')) + step)));
      showSplit(share);
      send(`split-ratio-save/${share}`);
    });
    return state;
  })());
  const html = __MARKUP__;
  if (sidebar.pressing) sidebar.pending = html;
  else sidebar.apply(html);
}"#;

pub(super) fn icon(paths: &str) -> String {
    format!(
        "<svg aria-hidden=\"true\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{paths}</svg>"
    )
}

// SVG icon paths from the original renderer's Lucide icon set.
const GLOBE: &str = r#"<circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 0 20 15.3 15.3 0 0 1 0-20"/>"#;
const HOUSE: &str =
    r#"<path d="m3 10 9-7 9 7v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M9 21v-6h6v6"/>"#;
pub(super) const CLOSE: &str = r#"<path d="m18 6-12 12M6 6l12 12"/>"#;
pub(super) const PLUS: &str = r#"<path d="M12 5v14M5 12h14"/>"#;
pub(super) const ARROW_LEFT: &str = r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#;
pub(super) const ROTATE_CW: &str =
    r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>"#;
pub(super) const EXTERNAL_LINK: &str = r#"<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#;
const LINK_2: &str = r#"<path d="M9 17H7A5 5 0 0 1 7 7h2"/><path d="M15 7h2a5 5 0 1 1 0 10h-2"/><line x1="8" x2="16" y1="12" y2="12"/>"#;
const ARROW_LEFT_RIGHT: &str =
    r#"<path d="M8 3 4 7l4 4"/><path d="M4 7h16"/><path d="m16 21 4-4-4-4"/><path d="M20 17H4"/>"#;
const MAXIMIZE_2: &str = r#"<polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" x2="14" y1="3" y2="10"/><line x1="3" x2="10" y1="21" y2="14"/>"#;
const SEARCH: &str = r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#;
const COLLAPSE: &str =
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18m7-6-3-3 3-3"/>"#;
const EXPAND: &str =
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18m5-6 3-3-3-3"/>"#;

/// A tab's name: its title, or "New tab" or its address before it has one, as `fullTitle`.
fn tab_title(tab: &TabLabel) -> String {
    if !tab.title.trim().is_empty() {
        tab.title.clone()
    } else if is_new_tab(&tab.url) {
        "New tab".into()
    } else {
        tab.url.clone()
    }
}

/// The tab's icon: a spinner while it loads, as the original's `Favicon`.
fn favicon(tab: &TabLabel) -> String {
    if tab.loading {
        r#"<span aria-hidden="true" class="tab-spinner"></span>"#.into()
    } else if is_new_tab(&tab.url) {
        icon(HOUSE)
    } else {
        icon(GLOBE)
    }
}

/// The attributes the script needs to drag a tab, and the open one's mark.
fn tab_data(tab: &TabLabel, index: usize) -> String {
    let active = if tab.active { " data-active" } else { "" };
    format!(" data-tab-id=\"{}\" data-index=\"{index}\"{active}", tab.id)
}

/// One letter for each workspace, as the original's `WorkspaceBar`. Right-click one to edit it.
fn workspace_bar(workspaces: &[Workspace], active: u64, row: bool, show_add: bool) -> String {
    if !show_add && workspaces.len() < 2 {
        return String::new();
    }
    let direction = if row { "" } else { " column" };
    let mut result =
        format!(r#"<div class="workspaces{direction}" role="toolbar" aria-label="Workspaces">"#);
    match workspaces {
        // With one workspace a letter in a box says little, so across the foot it shows the name.
        [single] if row => {
            let name = pages::escape(&single.name);
            let id = single.id;
            let _ = write!(
                result,
                r#"<a class="workspace-choice single" href="https://{ACTION_HOST}/workspace/{id}" aria-pressed="true" title="{name}. Right-click to rename it"><span aria-hidden="true" class="workspace-dot"></span><span class="title">{name}</span></a>"#
            );
        }
        _ => {
            for (index, workspace) in workspaces.iter().enumerate() {
                let name = pages::escape(&workspace.name);
                let letter = workspace
                    .name
                    .chars()
                    .next()
                    .map_or_else(String::new, |letter| letter.to_uppercase().to_string());
                let letter = pages::escape(&letter);
                let shortcut = if index < 9 {
                    format!(" (Ctrl Alt {})", index + 1)
                } else {
                    String::new()
                };
                let pressed = workspace.id == active;
                let id = workspace.id;
                let _ = write!(
                    result,
                    r#"<a class="workspace-choice" href="https://{ACTION_HOST}/workspace/{id}" aria-label="{name}" title="{name}{shortcut}" aria-pressed="{pressed}">{letter}</a>"#
                );
            }
        }
    }
    if show_add {
        let _ = write!(
            result,
            r#"<a class="workspace-add" href="https://{ACTION_HOST}/workspace-new" aria-label="New workspace" title="New workspace">{}</a>"#,
            icon(PLUS)
        );
    }
    result.push_str("</div>");
    result
}

/// The form that names a new workspace or renames one.
fn workspace_editor(
    workspaces: &[Workspace],
    editing: Option<WorkspaceEditor>,
    invalid_name: bool,
    class: &str,
) -> String {
    let editor = editing.and_then(|editor| match editor {
        WorkspaceEditor::New => Some((
            "New workspace",
            "Create",
            "workspace-save".to_owned(),
            "",
            None,
        )),
        WorkspaceEditor::Existing(id) => {
            let workspace = workspaces.iter().find(|workspace| workspace.id == id)?;
            Some((
                "Edit workspace",
                "Save",
                format!("workspace-save/{id}"),
                workspace.name.as_str(),
                (id != 0).then_some(id),
            ))
        }
    });
    let Some((title, action, route, name, removable)) = editor else {
        return String::new();
    };
    let name = pages::escape(name);
    let remove = removable.map_or_else(String::new, |id| {
        format!(r#"<a class="workspace-remove" href="https://{ACTION_HOST}/workspace-remove/{id}">Remove</a>"#)
    });
    let error = if invalid_name {
        r#"<small role="alert">Enter a valid, unique workspace name.</small>"#
    } else {
        ""
    };
    format!(
        r#"<form role="dialog" aria-label="{title}" class="workspace-editor{class}" method="get" action="https://{ACTION_HOST}/{route}"><label for="workspace-name">{title}</label><input id="workspace-name" name="name" placeholder="Name" value="{name}" maxlength="40" required>{error}<div>{remove}<a href="https://{ACTION_HOST}/workspace-cancel">Cancel</a><button>{action}</button></div></form>"#
    )
}

fn markup(model: &SidebarModel, editing: Option<WorkspaceEditor>, invalid_name: bool) -> String {
    let collapsed = model.collapsed;
    let theme = if model.dark { "dark" } else { "light" };
    let state = if collapsed { " collapsed" } else { "" };
    let mut result =
        format!(r#"<aside class="sidebar{state}" data-theme="{theme}" aria-label="Sidebar">"#);
    if !collapsed {
        let width = model.width;
        let _ = write!(
            result,
            r#"<div class="resize-handle" data-edge="right" data-route="width" role="separator" aria-orientation="vertical" aria-label="Sidebar width" aria-valuenow="{width}" aria-valuemin="{MIN_SIDEBAR}" aria-valuemax="{MAX_SIDEBAR}" tabindex="0"></div>"#
        );
    }
    result.push_str(r#"<div class="tab-list" role="tablist" aria-orientation="vertical" aria-label="Tabs" data-flow="column">"#);
    // Pinned tabs are tiles, a grid of the sites kept open, as Arc and Zen keep theirs.
    let pinned = model.tabs.iter().take_while(|tab| tab.pinned).count();
    if pinned > 0 {
        let flow = if collapsed { "column" } else { "row" };
        let _ = write!(result, r#"<div class="pinned" data-flow="{flow}">"#);
        for (index, tab) in model.tabs[..pinned].iter().enumerate() {
            let title = pages::escape(&tab_title(tab));
            let url = pages::escape(&tab.url);
            let id = tab.id;
            let selected = tab.active;
            let _ = write!(
                result,
                r#"<div class="tile"{}><a role="tab" aria-selected="{selected}" aria-label="{title}" title="{title} · {url}" href="https://{ACTION_HOST}/activate/{id}">{}</a></div>"#,
                tab_data(tab, index),
                favicon(tab)
            );
        }
        result.push_str("</div>");
    }
    for (index, tab) in model.tabs.iter().enumerate().skip(pinned) {
        let title = pages::escape(&tab_title(tab));
        let url = pages::escape(&tab.url);
        let id = tab.id;
        let class = if tab.split { "row split" } else { "row" };
        let selected = tab.active;
        let _ = write!(
            result,
            r#"<div class="{class}"{}><a role="tab" aria-selected="{selected}" aria-label="{title}" title="{title} · {url}" href="https://{ACTION_HOST}/activate/{id}"><span class="icon-box">{}</span><span class="title">{title}</span></a><a class="tab-close" href="https://{ACTION_HOST}/close/{id}" aria-label="Close tab" title="Close tab">{}</a></div>"#,
            tab_data(tab, index),
            favicon(tab),
            icon(CLOSE)
        );
    }
    if collapsed {
        let _ = write!(
            result,
            r#"<a class="new-tab rail-button" href="https://{ACTION_HOST}/new" aria-label="New tab" title="New tab (Ctrl T)">{}</a></div>"#,
            icon(PLUS)
        );
    } else {
        // Laid out like a tab, so the icon and text line up with the tabs above.
        let _ = write!(
            result,
            r#"<a class="new-tab" href="https://{ACTION_HOST}/new"><span class="icon-box">{}</span><span class="title">New tab</span></a></div>"#,
            icon(PLUS)
        );
    }
    result.push_str(&workspace_editor(
        model.workspaces,
        editing,
        invalid_name,
        "",
    ));
    let search = format!(
        r#"<a href="https://{ACTION_HOST}/search" aria-label="Search tabs" title="Search tabs (Ctrl Shift E)">{}</a>"#,
        icon(SEARCH)
    );
    if collapsed {
        let _ = write!(
            result,
            r#"<div class="sidebar-footer"><div class="rail-workspaces">{}</div>{search}<a href="https://{ACTION_HOST}/collapse" aria-label="Expand tabs" title="Expand tabs">{}</a></div></aside>"#,
            workspace_bar(model.workspaces, model.active, false, true),
            icon(EXPAND)
        );
    } else {
        let _ = write!(
            result,
            r#"<div class="sidebar-footer"><div class="workspace-slot">{}</div>{search}<a href="https://{ACTION_HOST}/collapse" aria-label="Collapse tabs" title="Collapse tabs">{}</a></div></aside>"#,
            workspace_bar(model.workspaces, model.active, true, true),
            icon(COLLAPSE)
        );
    }
    result
}

/// The original's `TabStrip`: the workspaces, the tabs, New tab and Search tabs, then room to spare.
fn strip_markup(
    model: &SidebarModel,
    editing: Option<WorkspaceEditor>,
    invalid_name: bool,
) -> String {
    let theme = if model.dark { "dark" } else { "light" };
    let mut result = format!(
        r#"<div class="strip-shell" data-theme="{theme}"><div class="strip"><div class="strip-workspaces">{}</div><div class="tab-list" role="tablist" aria-label="Tabs" data-flow="row">"#,
        workspace_bar(model.workspaces, model.active, true, false)
    );
    for (index, tab) in model.tabs.iter().enumerate() {
        let title = pages::escape(&tab_title(tab));
        let id = tab.id;
        let selected = tab.active;
        let mut class = String::from("htab");
        if tab.pinned {
            class.push_str(" pinned");
        }
        if tab.split {
            class.push_str(" split");
        }
        let _ = write!(
            result,
            r#"<div class="{class}"{}><a role="tab" aria-selected="{selected}" aria-label="{title}" title="{title}" href="https://{ACTION_HOST}/activate/{id}">{}"#,
            tab_data(tab, index),
            favicon(tab)
        );
        if tab.pinned {
            result.push_str("</a></div>");
        } else {
            let _ = write!(
                result,
                r#"<span class="title">{title}</span></a><a class="tab-close" href="https://{ACTION_HOST}/close/{id}" aria-label="Close tab" title="Close tab">{}</a></div>"#,
                icon(CLOSE)
            );
        }
    }
    let _ = write!(
        result,
        r#"</div><div class="strip-actions"><a href="https://{ACTION_HOST}/new" aria-label="New tab" title="New tab (Ctrl T)">{}</a><a href="https://{ACTION_HOST}/search" aria-label="Search tabs" title="Search tabs (Ctrl Shift E)">{}</a></div><div class="strip-space"></div></div>{}</div>"#,
        icon(PLUS),
        icon(SEARCH),
        workspace_editor(model.workspaces, editing, invalid_name, " strip-editor")
    );
    result
}

/// Split view's two card bars, left then right, as the original's `SplitCard`, with the divider
/// between them. `left` is the left card's share of the room in thousandths.
pub(super) fn split_bar_markup(
    tabs: [&TabLabel; 2],
    left: i32,
    linked: bool,
    dark: bool,
) -> String {
    let theme = if dark { "dark" } else { "light" };
    let mut result = format!(r#"<div class="split-bar" data-theme="{theme}">"#);
    for (index, (tab, share)) in tabs.into_iter().zip([left, 1000 - left]).enumerate() {
        let title = pages::escape(&tab_title(tab));
        let id = tab.id;
        let active = if tab.active { " data-active" } else { "" };
        let _ = write!(
            result,
            r#"<section class="split-card" style="flex-grow: {share}" aria-label="Split view: {title}"{active}><a class="split-name" href="https://{ACTION_HOST}/activate/{id}" title="{title}">{}<span class="title">{title}</span></a>"#,
            favicon(tab)
        );
        // Only the left side's links can open on the right.
        if index == 0 {
            let label = if linked {
                "Links open on the right. Click to stop"
            } else {
                "Open links on the right"
            };
            let _ = write!(
                result,
                r#"<a class="icon-button" href="https://{ACTION_HOST}/split/link" aria-label="{label}" title="{label}" aria-pressed="{linked}">{}</a>"#,
                small_icon(LINK_2, 13)
            );
        }
        let _ = write!(
            result,
            r#"<a class="icon-button" href="https://{ACTION_HOST}/split/swap" aria-label="Swap sides" title="Swap sides">{}</a><a class="icon-button" href="https://{ACTION_HOST}/split/keep/{id}" aria-label="Show only this tab" title="Show only this tab">{}</a><a class="icon-button" href="https://{ACTION_HOST}/close/{id}" aria-label="Close tab" title="Close tab">{}</a></section>"#,
            small_icon(ARROW_LEFT_RIGHT, 13),
            small_icon(MAXIMIZE_2, 12),
            small_icon(CLOSE, 13)
        );
        if index == 0 {
            let _ = write!(
                result,
                r#"<div class="split-divider" role="separator" aria-orientation="vertical" aria-label="Split view divider" aria-valuenow="{left}" aria-valuemin="200" aria-valuemax="800" tabindex="0"></div>"#
            );
        }
    }
    result.push_str("</div>");
    result
}

fn small_icon(paths: &str, size: u8) -> String {
    icon(paths).replacen(
        r#"width="16" height="16""#,
        &format!(r#"width="{size}" height="{size}""#),
        1,
    )
}

/// What the script reports that isn't a link click.
fn console_command(route: &str) -> Option<Command> {
    let mut path = route.split('/');
    let command = path.next()?;
    let mut number = || path.next()?.parse::<u64>().ok();
    match command {
        "move" => {
            let tab = number()?;
            let index = usize::try_from(number()?).ok()?;
            Some(Command::MoveTabTo(tab, index))
        }
        "close" => Some(Command::CloseTab(Some(number()?))),
        "new" => Some(Command::NewTab),
        "width" | "width-save" => {
            let width = i32::try_from(number()?).ok()?;
            Some(Command::SidebarWidth(width, command == "width-save"))
        }
        "split-ratio" | "split-ratio-save" => {
            let share = f64::from(u32::try_from(number()?).ok()?) / 1000.0;
            Some(Command::SplitRatio(share, command == "split-ratio-save"))
        }
        "split-reset" => Some(Command::SplitRatio(0.5, true)),
        "site-width" | "site-width-save" => {
            let width = i32::try_from(number()?).ok()?;
            Some(Command::SidebarSites(SiteAction::Width(
                width,
                command == "site-width-save",
            )))
        }
        _ => None,
    }
}

wrap_browser_view_delegate! {
    struct SidebarDelegate {}
    impl ViewDelegate {}
    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle { RuntimeStyle::ALLOY }
    }
}

wrap_client! {
    struct SidebarClient { window: WindowId }
    impl Client {
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(SidebarKeys::new(self.window))
        }
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(SidebarConsole::new(self.window))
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
            Some(SidebarActions::new(self.window))
        }
    }
}

wrap_keyboard_handler! {
    struct SidebarKeys { window: WindowId }

    impl KeyboardHandler {
        fn on_pre_key_event(&self, _browser: Option<&mut Browser>, event: Option<&KeyEvent>, _os_event: Option<&mut sys::XEvent>, _shortcut: Option<&mut i32>) -> i32 {
            if event.is_some_and(|event| event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 27)
                && state(self.window).and_then(|window| active_chrome(&window)).is_some_and(|chrome| chrome.workspace_editor().is_some())
            {
                enqueue(self.window, Command::EditWorkspace(None));
                return 1;
            }
            0
        }
    }
}

wrap_display_handler! {
    struct SidebarConsole { window: WindowId }
    impl DisplayHandler {
        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: i32,
        ) -> i32 {
            let Some(message) = message.map(CefString::to_string) else { return 0 };
            let Some(route) = message.strip_prefix(CONSOLE_PREFIX) else { return 0 };
            if let Some(command) = console_command(route) {
                enqueue(self.window, command);
            }
            1
        }
    }
}

wrap_load_handler! {
    struct SidebarLoad { window: WindowId }
    impl LoadHandler {
        fn on_load_end(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {
            if frame.is_some_and(|frame| frame.is_main() != 0)
                && let Some(window) = state(self.window)
                && let Some(chrome) = active_chrome(&window)
            {
                chrome.paint_sidebar();
                if browser.is_some_and(|browser| chrome.sidebar_sites.is_rail(browser)) {
                    show_waiting_tabs(&window);
                }
            }
        }
    }
}

wrap_request_handler! {
    struct SidebarActions { window: WindowId }
    impl RequestHandler {
        fn on_before_browse(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, request: Option<&mut Request>, gesture: i32, redirected: i32) -> i32 {
            let (Some(frame), Some(request)) = (frame, request) else { return 1 };
            if frame.is_main() == 0 || redirected != 0 {
                return 1;
            }
            let raw = CefString::from(&request.url()).to_string();
            let current = CefString::from(&frame.url()).to_string();
            if matches!(current.as_str(), "" | "about:blank") && raw.starts_with("data:text/html;base64,") {
                return 0;
            }
            if gesture == 0 || !current.starts_with("data:text/html;base64,") {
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
                Some("workspace") => path.next().and_then(|id| id.parse().ok()).map(Command::SwitchWorkspace),
                Some("workspace-new") => Some(Command::EditWorkspace(Some(WorkspaceEditor::New))),
                Some("workspace-cancel") => Some(Command::EditWorkspace(None)),
                Some("workspace-save") => {
                    let name = pages::parameter(&route, "name");
                    match path.next() {
                        Some(id) => id.parse().ok().map(|id| Command::RenameWorkspace(id, name)),
                        None => Some(Command::CreateWorkspace(name)),
                    }
                }
                Some("workspace-remove") => path.next().and_then(|id| id.parse().ok()).map(Command::RemoveWorkspace),
                Some("split") => match path.next() {
                    Some("swap") => Some(Command::SplitSwap),
                    Some("link") => Some(Command::SplitLink),
                    Some("keep") => path.next().and_then(|id| id.parse().ok()).map(Command::SplitKeep),
                    _ => None,
                },
                Some("site") => {
                    let action = match path.next() {
                        Some("toggle") => Some(SiteAction::Toggle(pages::parameter(&route, "url"))),
                        Some("add") => Some(SiteAction::AddCurrent),
                        Some("back") => Some(SiteAction::Back),
                        Some("reload") => Some(SiteAction::Reload),
                        Some("open-tab") => Some(SiteAction::OpenTab),
                        Some("close") => Some(SiteAction::Close),
                        _ => None,
                    };
                    action.map(Command::SidebarSites)
                }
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
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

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
    use super::{
        CONSOLE_PREFIX, Command, PAINT_SCRIPT, SidebarModel, TabLabel, Workspace, console_command,
        markup, split_bar_markup, strip_markup,
    };

    #[test]
    fn split_cards_carry_the_originals_controls() {
        let left = tab(3, "Left <page>", true, false);
        let right = tab(4, "Right", false, false);
        let html = split_bar_markup([&left, &right], 350, true, false);
        assert_eq!(html.matches(r#"class="split-card""#).count(), 2);
        assert!(html.contains(
            r#"style="flex-grow: 350" aria-label="Split view: Left &lt;page&gt;" data-active"#
        ));
        assert!(html.contains(r#"style="flex-grow: 650" aria-label="Split view: Right">"#));
        // Only the left card can send its links to the right.
        assert_eq!(html.matches("/split/link").count(), 1);
        assert!(html.contains(r#"aria-label="Links open on the right. Click to stop" title="Links open on the right. Click to stop" aria-pressed="true""#));
        assert_eq!(html.matches(r#"aria-label="Swap sides""#).count(), 2);
        assert!(html.contains("/split/keep/3\" aria-label=\"Show only this tab\""));
        assert!(html.contains("/close/4\" aria-label=\"Close tab\""));
        assert!(html.contains(r#"aria-label="Split view divider" aria-valuenow="350" aria-valuemin="200" aria-valuemax="800""#));
        let unlinked = split_bar_markup([&left, &right], 500, false, true);
        assert!(unlinked.contains(r#"data-theme="dark""#));
        assert!(unlinked.contains(r#"aria-label="Open links on the right""#));
    }

    #[test]
    fn the_split_divider_reports_its_share() {
        assert!(matches!(
            console_command("split-ratio/300"),
            Some(Command::SplitRatio(ratio, false)) if (ratio - 0.3).abs() < 1e-9
        ));
        assert!(matches!(
            console_command("split-ratio-save/650"),
            Some(Command::SplitRatio(ratio, true)) if (ratio - 0.65).abs() < 1e-9
        ));
        assert!(matches!(
            console_command("split-reset"),
            Some(Command::SplitRatio(ratio, true)) if (ratio - 0.5).abs() < 1e-9
        ));
        assert!(console_command("split-ratio/x").is_none());
    }

    fn tab(id: u64, title: &str, active: bool, pinned: bool) -> TabLabel {
        TabLabel {
            id,
            title: title.into(),
            url: format!("https://example.com/{id}"),
            loading: false,
            active,
            pinned,
            split: false,
        }
    }

    fn workspace(id: u64, name: &str) -> Workspace {
        Workspace {
            id,
            name: name.into(),
        }
    }

    #[test]
    fn the_script_reports_drags_and_the_edge() {
        assert_eq!(CONSOLE_PREFIX, "sc-sidebar:");
        assert!(PAINT_SCRIPT.contains("console.info('sc-sidebar:' + route)"));
        assert!(matches!(
            console_command("move/7/2"),
            Some(Command::MoveTabTo(7, 2))
        ));
        assert!(matches!(
            console_command("close/3"),
            Some(Command::CloseTab(Some(3)))
        ));
        assert!(matches!(console_command("new"), Some(Command::NewTab)));
        assert!(matches!(
            console_command("width/300"),
            Some(Command::SidebarWidth(300, false))
        ));
        assert!(matches!(
            console_command("width-save/200"),
            Some(Command::SidebarWidth(200, true))
        ));
        assert!(matches!(
            console_command("site-width-save/500"),
            Some(Command::SidebarSites(super::SiteAction::Width(500, true)))
        ));
        assert!(console_command("move/7").is_none());
        assert!(console_command("activate/7").is_none());
        assert!(console_command("width/-1").is_none());
    }

    #[test]
    fn the_sidebar_has_the_original_parts() {
        let tabs = [
            tab(1, "Pinned", false, true),
            tab(2, "Open", true, false),
            tab(3, "", false, false),
        ];
        let workspaces = [workspace(0, "Personal")];
        let model = SidebarModel {
            tabs: &tabs,
            collapsed: false,
            dark: false,
            workspaces: &workspaces,
            active: 0,
            width: 260,
        };
        let html = markup(&model, None, false);
        assert!(html.contains(r#"data-edge="right" data-route="width" role="separator" aria-orientation="vertical" aria-label="Sidebar width" aria-valuenow="260" aria-valuemin="180" aria-valuemax="480""#));
        assert!(html.contains(r#"<div class="pinned" data-flow="row"><div class="tile" data-tab-id="1" data-index="0">"#));
        assert!(html.contains(r#"data-tab-id="2" data-index="1" data-active>"#));
        // A tab with no title yet is called by its address.
        assert!(html.contains(r#"<span class="title">https://example.com/3</span>"#));
        assert!(html.contains(r#"aria-label="Close tab""#));
        assert!(html.contains(r#"title="Personal. Right-click to rename it""#));
        assert!(html.contains(r#"aria-label="New workspace""#));
        assert!(html.contains(r#"title="Search tabs (Ctrl Shift E)""#));
        assert!(html.contains(r#"aria-label="Collapse tabs""#));

        let collapsed = markup(
            &SidebarModel {
                collapsed: true,
                ..model
            },
            None,
            false,
        );
        assert!(!collapsed.contains("resize-handle"));
        assert!(collapsed.contains(r#"<div class="pinned" data-flow="column">"#));
        assert!(collapsed.contains(r#"title="New tab (Ctrl T)""#));
        assert!(collapsed.contains(r#"aria-label="Expand tabs""#));
        // The rail has no room for a name, so even one workspace is a letter.
        assert!(collapsed.contains(r#"title="Personal (Ctrl Alt 1)" aria-pressed="true">P</a>"#));
    }

    #[test]
    fn the_strip_has_the_original_parts() {
        let tabs = [tab(1, "Pinned", false, true), tab(2, "Open", true, false)];
        let one = [workspace(0, "Personal")];
        let model = SidebarModel {
            tabs: &tabs,
            collapsed: false,
            dark: true,
            workspaces: &one,
            active: 0,
            width: 240,
        };
        let html = strip_markup(&model, None, false);
        // With one workspace and no add button, the bar isn't drawn.
        assert!(html.contains(r#"<div class="strip-workspaces"></div>"#));
        assert!(html.contains(r#"data-flow="row""#));
        assert!(html.contains(r#"<div class="htab pinned" data-tab-id="1" data-index="0">"#));
        assert!(html.contains(r#"<div class="htab" data-tab-id="2" data-index="1" data-active>"#));
        assert!(html.contains(r#"title="New tab (Ctrl T)""#));
        assert!(html.contains(r#"title="Search tabs (Ctrl Shift E)""#));
        assert!(html.contains(r#"<div class="strip-space"></div>"#));
        assert!(!html.contains("New workspace"));

        let two = [workspace(0, "Personal"), workspace(5, "Study")];
        let html = strip_markup(
            &SidebarModel {
                workspaces: &two,
                active: 5,
                ..model
            },
            Some(super::WorkspaceEditor::Existing(5)),
            false,
        );
        assert!(html.contains(r#"title="Personal (Ctrl Alt 1)" aria-pressed="false">P</a>"#));
        assert!(html.contains(r#"title="Study (Ctrl Alt 2)" aria-pressed="true">S</a>"#));
        assert!(html.contains(r#"class="workspace-editor strip-editor""#));
        assert!(html.contains(r#"value="Study""#));
    }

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
