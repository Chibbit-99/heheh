use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
};

use cef::*;

use super::sidebar_sites::SidebarSites;
use super::vertical_tabs::{SidebarModel, SidebarView, ViewKind, WorkspaceEditor};

use super::{Command, TabId, WindowId, dispatch, enqueue, has_autofill, keyword_fill};
use scterra::{
    library::{BookmarkGroup, FolderEntry, LibraryBookmark, bar_items},
    native_theme::{DARK, LIGHT},
    profile::{Settings, Workspace},
    tab_tools::tabs::{SPLIT_BAR, SPLIT_GAP, SPLIT_PAD, clamp_split_ratio},
};

const TOOLBAR: u32 = 0xfff9f9f9;
const SURFACE: u32 = 0xfff9f9f9;
const SIDEBAR_WIDTH: i32 = 240;
/// The original's `--sc-tabstrip-height`.
const STRIP_HEIGHT: i32 = 40;
/// The strip with the workspace form under it.
const STRIP_EDITING_HEIGHT: i32 = 92;
const FONT: &str = "sans-serif, 13px";

pub struct Chrome {
    dark: Cell<Option<bool>>,
    pub root: Panel,
    pub pages: Panel,
    pub(super) sidebar_sites: SidebarSites,
    pub address: Textfield,
    pub find: Textfield,
    find_bar: Panel,
    permission_bar: Panel,
    notice_bar: Panel,
    notice_text: LabelButton,
    notice_generation: Cell<u64>,
    permission_id: Cell<Option<u64>>,
    find_count: LabelButton,
    match_case: LabelButton,
    previous_match: LabelButton,
    next_match: LabelButton,
    toolbar: Panel,
    side: Panel,
    sidebar: RefCell<Option<SidebarView>>,
    sidebar_width: Arc<AtomicI32>,
    /// The width saved in the settings, or the one being dragged to.
    saved_sidebar_width: Cell<i32>,
    top: Panel,
    strip: RefCell<Option<SidebarView>>,
    strip_height: Arc<AtomicI32>,
    page_area: Panel,
    split_slot: Panel,
    split_bar: RefCell<Option<SidebarView>>,
    bookmarks: Panel,
    bookmark_groups: RefCell<Vec<(u64, LabelButton)>>,
    suggestions: Panel,
    suggestion_overlay: RefCell<Option<OverlayController>>,
    back: LabelButton,
    forward: LabelButton,
    reload: LabelButton,
    star: LabelButton,
}

#[derive(Clone)]
pub struct TabLabel {
    pub id: TabId,
    pub title: String,
    pub url: String,
    pub loading: bool,
    pub pinned: bool,
    pub active: bool,
    pub split: bool,
}

#[derive(Clone)]
pub struct Suggestion {
    pub label: String,
    pub detail: String,
    pub action: Command,
}

impl Chrome {
    pub fn new(id: WindowId) -> Self {
        let (root, layout) = panel(false, 0, 0);
        let strip_height = Arc::new(AtomicI32::new(STRIP_HEIGHT));
        let top =
            panel_create(Some(&mut StripSize::new(strip_height.clone()))).expect("CEF tab strip");
        top.set_to_fill_layout();
        top.set_background_color(SURFACE);
        let toolbar = panel_create(Some(&mut PanelSize::new(Size {
            width: 0,
            height: 44,
        })))
        .expect("CEF toolbar");
        let toolbar_layout = toolbar
            .set_to_box_layout(Some(&BoxLayoutSettings {
                horizontal: 1,
                between_child_spacing: 4,
                inside_border_insets: Insets {
                    top: 5,
                    right: 6,
                    bottom: 5,
                    left: 6,
                },
                cross_axis_alignment: AxisAlignment::STRETCH,
                ..Default::default()
            }))
            .expect("CEF toolbar layout");
        toolbar.set_background_color(TOOLBAR);
        let back = button(id, "←", "Back (Alt+Left)", Command::Back);
        let forward = button(id, "→", "Forward (Alt+Right)", Command::Forward);
        let reload = button(id, "↻", "Reload (Ctrl+R)", Command::Reload(false));
        let address = field(id, false, "Search or enter address");
        let star = button(id, "☆", "Bookmark this page (Ctrl+D)", Command::Bookmark);
        let split = button(id, "◫", "Toggle split view", Command::Split);
        let library = button(id, "▤", "Open bookmarks", Command::Page("sc://bookmarks/"));
        let config = button(id, "⋮", "Browser commands (Ctrl+K)", Command::Menu);
        for child in [
            View::from(&back),
            View::from(&forward),
            View::from(&reload),
            View::from(&address),
            View::from(&star),
            View::from(&split),
            View::from(&library),
            View::from(&config),
            View::from(&button(id, "–", "Minimize window", Command::Minimize)),
            View::from(&button(
                id,
                "□",
                "Maximize or restore window",
                Command::Maximize,
            )),
            View::from(&button(id, "×", "Close window", Command::CloseWindow)),
        ] {
            add(&toolbar, child);
        }
        flex(&toolbar_layout, View::from(&address), 1);

        let (bookmarks, _) = panel(true, 4, 3);
        bookmarks.set_background_color(TOOLBAR);
        let (suggestions, _) = panel(false, 1, 6);
        suggestions.set_background_color(TOOLBAR);

        let (body, body_layout) = panel(true, 0, 0);
        let sidebar_width = Arc::new(AtomicI32::new(SIDEBAR_WIDTH));
        let side =
            panel_create(Some(&mut SidebarSize::new(sidebar_width.clone()))).expect("CEF sidebar");
        side.set_to_fill_layout();
        side.set_background_color(SURFACE);
        let (pages, _) = panel(true, 1, 0);
        // Split view's card bars sit over the two pages, as the original's `SplitCard`s.
        let (page_area, page_area_layout) = panel(false, 0, 0);
        page_area.set_background_color(SURFACE);
        let split_slot = panel_create(Some(&mut PanelSize::new(Size {
            width: 1,
            height: SPLIT_PAD + SPLIT_BAR,
        })))
        .expect("CEF split bar");
        split_slot.set_to_fill_layout();
        split_slot.set_visible(0);
        add(&page_area, View::from(&split_slot));
        add(&page_area, View::from(&pages));
        flex(&page_area_layout, View::from(&pages), 1);
        let sidebar_sites = SidebarSites::new();

        let find_bar = panel_create(Some(&mut PanelSize::new(Size {
            width: 0,
            height: 36,
        })))
        .expect("CEF find bar");
        find_bar.set_to_box_layout(Some(&BoxLayoutSettings {
            horizontal: 1,
            between_child_spacing: 4,
            inside_border_insets: Insets {
                top: 0,
                right: 8,
                bottom: 4,
                left: 8,
            },
            main_axis_alignment: AxisAlignment::END,
            cross_axis_alignment: AxisAlignment::STRETCH,
            ..Default::default()
        }));
        find_bar.set_background_color(TOOLBAR);
        let find = field(id, true, "Find in page");
        let find_count = button(id, "", "Matches", Command::None);
        find_count.set_focusable(0);
        let match_case = button(id, "Aa", "Match case", Command::FindMatchCase);
        let previous_match = button(id, "⌃", "Previous match", Command::FindNext(false));
        let next_match = button(id, "⌄", "Next match", Command::FindNext(true));
        for child in [
            View::from(&find),
            View::from(&match_case),
            View::from(&find_count),
            View::from(&previous_match),
            View::from(&next_match),
            View::from(&button(id, "×", "Close find bar", Command::CloseFind)),
        ] {
            add(&find_bar, child);
        }
        find_bar.set_visible(0);

        let (notice_bar, _) = panel(true, 6, 6);
        let notice_text = button(id, "", "Browser message", Command::None);
        notice_text.set_focusable(0);
        add(&notice_bar, View::from(&notice_text));
        notice_bar.set_visible(0);
        let (permission_bar, _) = panel(true, 6, 6);
        permission_bar.set_visible(0);
        add(&body, View::from(&side));
        add(&body, View::from(&page_area));
        add(&body, View::from(&sidebar_sites.panel));
        add(&body, View::from(&sidebar_sites.rail));
        flex(&body_layout, View::from(&page_area), 1);
        for child in [
            &top,
            &toolbar,
            &permission_bar,
            &notice_bar,
            &bookmarks,
            &find_bar,
            &body,
        ] {
            add(&root, View::from(child));
        }
        flex(&layout, View::from(&body), 1);

        Self {
            dark: Cell::new(None),
            root,
            pages,
            sidebar_sites,
            address,
            find,
            find_bar,
            permission_bar,
            notice_bar,
            notice_text,
            notice_generation: Cell::new(0),
            permission_id: Cell::new(None),
            find_count,
            match_case,
            previous_match,
            next_match,
            toolbar,
            side,
            sidebar: RefCell::new(None),
            sidebar_width,
            saved_sidebar_width: Cell::new(SIDEBAR_WIDTH),
            top,
            strip: RefCell::new(None),
            strip_height,
            page_area,
            split_slot,
            split_bar: RefCell::new(None),
            bookmarks,
            bookmark_groups: RefCell::new(Vec::new()),
            suggestions,
            suggestion_overlay: RefCell::new(None),
            back,
            forward,
            reload,
            star,
        }
    }

    /// Native text only: page markup cannot select or replace this message.
    pub(super) fn notice(self: &std::rc::Rc<Self>, text: &str) {
        let generation = self.notice_generation.get().wrapping_add(1);
        self.notice_generation.set(generation);
        self.notice_text.set_text(Some(&CefString::from(text)));
        self.notice_text
            .set_accessible_name(Some(&CefString::from(text)));
        self.notice_bar.set_visible(1);
        self.root.layout();
        if std::env::var_os("SCB_E2E_FIND").is_some() {
            eprintln!("SCB_NOTICE {text}");
        }
        post_delayed_task(
            ThreadId::UI,
            Some(&mut HideNotice::new(
                std::rc::Rc::downgrade(self),
                generation,
            )),
            6000,
        );
    }

    // CEF discards custom colors before its theme callback, even when dark
    // mode itself did not change. Reapply without recursively notifying CEF.
    pub fn reset_theme(&self, window: &Window, dark: bool) {
        self.dark.set(None);
        self.paint_theme(window, dark, false);
    }

    pub fn apply_theme(&self, window: &Window, dark: bool) {
        self.paint_theme(window, dark, true);
    }

    fn paint_theme(&self, window: &Window, dark: bool, notify: bool) {
        if self.dark.replace(Some(dark)) == Some(dark) {
            return;
        }
        use sys::cef_color_id_t::*;
        let colors = if dark { DARK } else { LIGHT };
        let surface = if dark { 0xff121212 } else { 0xffffffff };
        let muted = if dark { 0xff959595 } else { 0xff737373 };
        let border = if dark { 0xff2e2e2e } else { 0xffe4e4e4 };
        for (id, value) in [
            (CEF_ColorPrimaryBackground, colors.background),
            (CEF_ColorPrimaryForeground, colors.foreground),
            (CEF_ColorButtonForeground, colors.foreground),
            (CEF_ColorButtonForegroundDisabled, muted),
            (CEF_ColorTextfieldBackground, surface),
            (CEF_ColorTextfieldForeground, colors.foreground),
            (CEF_ColorTextfieldForegroundPlaceholder, muted),
            (CEF_ColorTextfieldOutline, border),
            (CEF_ColorMenuBackground, surface),
            (CEF_ColorMenuItemForeground, colors.foreground),
            (CEF_ColorFocusableBorderFocused, 0xff349b9d),
        ] {
            window.set_theme_color(id as i32, value);
        }
        if notify {
            window.theme_changed();
        }
        self.sidebar_sites.theme(dark);
        for panel in [
            &self.root,
            &self.top,
            &self.toolbar,
            &self.side,
            &self.bookmarks,
            &self.suggestions,
            &self.find_bar,
            &self.notice_bar,
            &self.page_area,
        ] {
            panel.set_background_color(colors.background);
        }
    }

    fn selected_background(&self) -> u32 {
        if self.dark.get().unwrap_or(false) {
            0xff2a2a2a
        } else {
            0xffffffff
        }
    }

    pub fn tabs(
        &self,
        entries: &[TabLabel],
        vertical: bool,
        collapsed: bool,
        workspaces: &[Workspace],
        active: u64,
    ) {
        self.side.set_visible(i32::from(vertical));
        self.top.set_visible(i32::from(!vertical));
        let dark = self.dark.get().unwrap_or(false);
        if vertical {
            let sidebar = self.sidebar.borrow();
            let collapsed = collapsed
                && !sidebar
                    .as_ref()
                    .is_some_and(|sidebar| sidebar.editing.get().is_some());
            let width = self.saved_sidebar_width.get();
            self.sidebar_width
                .store(if collapsed { 48 } else { width }, Ordering::Relaxed);
            self.side.invalidate_layout();
            if let Some(sidebar) = sidebar.as_ref() {
                sidebar.update(&SidebarModel {
                    tabs: entries,
                    collapsed,
                    dark,
                    workspaces,
                    active,
                    width,
                });
            }
        } else if let Some(strip) = self.strip.borrow().as_ref() {
            let height = if strip.editing.get().is_some() {
                STRIP_EDITING_HEIGHT
            } else {
                STRIP_HEIGHT
            };
            if self.strip_height.swap(height, Ordering::Relaxed) != height {
                self.top.invalidate_layout();
            }
            strip.update(&SidebarModel {
                tabs: entries,
                collapsed: false,
                dark,
                workspaces,
                active,
                width: 0,
            });
        }
        self.root.layout();
    }

    /// Lays the pages out as split view's two cards, left then right, sharing the room by `ratio`,
    /// or as the one page.
    pub(super) fn split_pages(&self, split: Option<([BrowserView; 2], f64)>) {
        let insets = if split.is_some() {
            Insets {
                top: 0,
                right: SPLIT_PAD,
                bottom: SPLIT_PAD,
                left: SPLIT_PAD,
            }
        } else {
            Insets::default()
        };
        let Some(layout) = self.pages.set_to_box_layout(Some(&BoxLayoutSettings {
            horizontal: 1,
            between_child_spacing: if split.is_some() { SPLIT_GAP } else { 1 },
            inside_border_insets: insets,
            cross_axis_alignment: AxisAlignment::STRETCH,
            ..Default::default()
        })) else {
            return;
        };
        self.split_slot.set_visible(i32::from(split.is_some()));
        if let Some((views, ratio)) = split {
            let left = split_weight(ratio);
            for (index, (view, weight)) in views.iter().zip([left, 1000 - left]).enumerate() {
                let index = i32::try_from(index).unwrap_or_default();
                self.pages
                    .reorder_child_view(Some(&mut View::from(view)), index);
                flex(&layout, View::from(view), weight);
            }
        } else {
            for index in 0..self.pages.child_view_count() {
                let child = i32::try_from(index)
                    .ok()
                    .and_then(|index| self.pages.child_view_at(index));
                if let Some(child) = child {
                    flex(&layout, child, 1);
                }
            }
        }
        self.root.layout();
    }

    /// Draws split view's card bars for the two tabs, left then right.
    pub(super) fn split_bar(&self, tabs: [&TabLabel; 2], ratio: f64, linked: bool) {
        if let Some(bar) = self.split_bar.borrow().as_ref() {
            bar.set_markup(super::vertical_tabs::split_bar_markup(
                tabs,
                split_weight(ratio),
                linked,
                self.dark.get().unwrap_or(false),
            ));
        }
    }

    /// The widths kept in the settings, which a drag in progress isn't overruled by.
    pub(super) fn saved_widths(&self, sidebar: i32, site: i32) {
        self.saved_sidebar_width.set(sidebar.clamp(180, 480));
        self.sidebar_sites.saved_width(site);
    }

    /// Draws the sidebar at the width its edge is being dragged to.
    pub(super) fn resize_sidebar(&self, width: i32) {
        self.saved_sidebar_width.set(width);
        if self.side.is_visible() == 0 {
            return;
        }
        self.sidebar_width.store(width, Ordering::Relaxed);
        self.side.invalidate_layout();
        self.root.layout();
    }

    /// The sidebar and the tab strip, whichever is in use, share the workspace form.
    fn tab_views(&self) -> [std::cell::Ref<'_, Option<SidebarView>>; 2] {
        [self.sidebar.borrow(), self.strip.borrow()]
    }

    pub(super) fn workspace_editor(&self) -> Option<WorkspaceEditor> {
        self.tab_views()
            .iter()
            .find_map(|view| view.as_ref()?.editing.get())
    }

    pub(super) fn show_workspace_name_error(&self) {
        for view in self.tab_views().iter() {
            if let Some(view) = view.as_ref() {
                view.invalid_workspace_name.set(true);
            }
        }
    }

    pub(super) fn set_workspace_editor(&self, target: Option<WorkspaceEditor>) {
        for view in self.tab_views().iter() {
            if let Some(view) = view.as_ref() {
                view.editing.set(target);
                view.invalid_workspace_name.set(false);
            }
        }
    }

    pub fn paint_sidebar(&self) {
        for view in self.tab_views().iter() {
            if let Some(view) = view.as_ref() {
                view.paint();
            }
        }
        if let Some(bar) = self.split_bar.borrow().as_ref() {
            bar.paint();
        }
        self.sidebar_sites.paint();
    }

    pub fn bookmarks(
        &self,
        id: WindowId,
        settings: &Settings,
        entries: &[LibraryBookmark],
        groups: &[BookmarkGroup],
        available: i32,
    ) {
        let items = bar_items(entries, groups);
        self.bookmarks
            .set_visible(i32::from(settings.bookmarks_bar && !items.is_empty()));
        self.bookmarks.remove_all_child_views();
        self.bookmark_groups.borrow_mut().clear();
        if settings.bookmarks_bar {
            let controls = items
                .into_iter()
                .map(|item| {
                    let control = match item {
                        FolderEntry::Bookmark(bookmark) => {
                            let title = if bookmark.title.is_empty() {
                                &bookmark.url
                            } else {
                                &bookmark.title
                            };
                            button(
                                id,
                                &truncate(title, 18),
                                &bookmark.url,
                                Command::Go(bookmark.url.clone()),
                            )
                        }
                        FolderEntry::Group(group) => button(
                            id,
                            &format!("▸ {}", truncate(&group.name, 16)),
                            &group.name,
                            Command::BookmarkFolder(group.id),
                        ),
                    };
                    (item, control)
                })
                .collect::<Vec<_>>();
            let widths = controls
                .iter()
                .map(|(_, control)| control.preferred_size().width.max(0) as usize)
                .collect::<Vec<_>>();
            let overflow = button(id, "»", "More bookmarks", Command::None);
            let visible = scterra::library::visible_bar_items(
                &widths,
                available.saturating_sub(12).max(0) as usize,
                4,
                overflow.preferred_size().width.max(0) as usize,
            );
            for (item, control) in controls.iter().take(visible) {
                add(&self.bookmarks, View::from(control));
                if let FolderEntry::Group(group) = item {
                    self.bookmark_groups
                        .borrow_mut()
                        .push((group.id, control.clone()));
                }
            }
            if visible < controls.len() {
                add(
                    &self.bookmarks,
                    View::from(&button(
                        id,
                        "»",
                        "More bookmarks",
                        Command::BookmarkOverflow(visible),
                    )),
                );
            }
        }
        self.root.layout();
    }

    pub(super) fn bookmark_menu_anchor(&self, group: Option<u64>) -> Point {
        let bounds = group
            .and_then(|id| {
                self.bookmark_groups
                    .borrow()
                    .iter()
                    .find(|(saved, _)| *saved == id)
                    .map(|(_, button)| button.bounds_in_screen())
            })
            .unwrap_or_else(|| self.bookmarks.bounds_in_screen());
        Point {
            x: bounds.x,
            y: bounds.y + bounds.height,
        }
    }

    pub fn location(
        &self,
        address: Option<&str>,
        back: bool,
        forward: bool,
        loading: bool,
        bookmarked: bool,
    ) {
        if let Some(address) = address {
            self.address.set_text(Some(&CefString::from(address)));
        }
        self.back.set_enabled(i32::from(back));
        self.forward.set_enabled(i32::from(forward));
        self.reload
            .set_text(Some(&CefString::from(if loading { "×" } else { "↻" })));
        self.reload
            .set_accessible_name(Some(&CefString::from(if loading {
                "Stop loading"
            } else {
                "Reload (Ctrl+R)"
            })));
        self.star.set_text(Some(&CefString::from(if bookmarked {
            "★"
        } else {
            "☆"
        })));
    }

    pub(super) fn permission_prompt(
        &self,
        window: WindowId,
        prompt: Option<&scterra::privacy::permissions::PermissionPrompt>,
    ) {
        let id = prompt.map(|prompt| prompt.id);
        if self.permission_id.replace(id) == id {
            return;
        }
        self.permission_bar.remove_all_child_views();
        if let Some(prompt) = prompt {
            let wanted = prompt
                .permissions
                .iter()
                .map(|permission| permission.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let label = button(
                window,
                &format!("{} wants {wanted}", prompt.origin),
                "Site permission request",
                Command::None,
            );
            label.set_focusable(0);
            add(&self.permission_bar, View::from(&label));
            for (allowed, label) in [(true, "Allow"), (false, "Block")] {
                add(
                    &self.permission_bar,
                    View::from(&button(
                        window,
                        label,
                        label,
                        Command::PermissionAnswer(prompt.id, allowed),
                    )),
                );
            }
        }
        self.permission_bar.set_visible(i32::from(prompt.is_some()));
        self.root.layout();
    }

    pub fn show_find(&self, visible: bool) {
        self.find_bar.set_visible(i32::from(visible));
        self.root.layout();
        if visible {
            self.find.request_focus();
            self.find.select_all(0);
        } else {
            self.find_result(None);
        }
    }

    pub fn set_match_case(&self, enabled: bool) {
        let background = if enabled {
            self.selected_background()
        } else {
            self.find_bar.background_color()
        };
        self.match_case.set_background_color(background);
        self.match_case
            .set_accessible_name(Some(&CefString::from(if enabled {
                "Match case on"
            } else {
                "Match case off"
            })));
    }

    pub(super) fn find_feedback(&self) -> (bool, String, bool) {
        (
            self.find_bar.is_visible() != 0,
            CefString::from(&self.find_count.text()).to_string(),
            self.next_match.is_enabled() != 0,
        )
    }

    pub fn find_result(&self, counts: Option<(i32, i32)>) {
        let message = match counts {
            Some((_, 0)) => "No matches".into(),
            Some((position, total)) => format!("{position} of {total}"),
            None => String::new(),
        };
        self.find_count
            .set_text(Some(&CefString::from(message.as_str())));
        let can_move = i32::from(!matches!(counts, Some((_, 0))));
        self.previous_match.set_enabled(can_move);
        self.next_match.set_enabled(can_move);
        self.root.layout();
    }

    pub fn attach(&self, window: &Window, id: WindowId, context: &mut RequestContext) {
        if let Some(sidebar) = SidebarView::create(id, context, ViewKind::Sidebar) {
            let view = sidebar.view.clone();
            self.sidebar.replace(Some(sidebar));
            add(&self.side, View::from(&view));
        }
        if let Some(strip) = SidebarView::create(id, context, ViewKind::Strip) {
            let view = strip.view.clone();
            self.strip.replace(Some(strip));
            add(&self.top, View::from(&view));
        }
        if let Some(bar) = SidebarView::create(id, context, ViewKind::Document) {
            add(&self.split_slot, View::from(&bar.view));
            self.split_bar.replace(Some(bar));
        }
        self.sidebar_sites.attach(id, context);
        let overlay = window.add_overlay_view(
            Some(&mut View::from(&self.suggestions)),
            DockingMode::CUSTOM,
            0,
        );
        if let Some(overlay) = overlay.as_ref() {
            overlay.set_visible(0);
        }
        self.suggestion_overlay.replace(overlay);
    }

    pub fn layout_suggestions(&self) {
        let Some(overlay) = self.suggestion_overlay.borrow().clone() else {
            return;
        };
        if overlay.is_valid() == 0 || overlay.is_visible() == 0 {
            return;
        }
        let address = self.address.size();
        let mut origin = Point {
            x: 0,
            y: address.height + 2,
        };
        self.address.convert_point_to_window(Some(&mut origin));
        overlay.set_bounds(Some(&Rect {
            x: origin.x,
            y: origin.y,
            width: address.width,
            height: self.suggestions.preferred_size().height,
        }));
        self.suggestions.layout();
    }

    pub fn suggestions(&self, id: WindowId, entries: &[Suggestion], selected: Option<usize>) {
        self.suggestions.remove_all_child_views();
        for (index, row) in entries.iter().enumerate() {
            let title = if row.detail.is_empty() {
                truncate(&row.label, 102)
            } else {
                format!(
                    "{}   ·   {}",
                    truncate(&row.label, 42),
                    truncate(&row.detail, 75)
                )
            };
            let choice = button(id, &title, &row.detail, row.action.clone());
            add(&self.suggestions, View::from(&choice));
            if selected == Some(index) {
                choice.set_background_color(self.selected_background());
            }
        }
        if let Some(overlay) = self.suggestion_overlay.borrow().as_ref() {
            overlay.set_visible(i32::from(!entries.is_empty()));
        }
        self.layout_suggestions();
    }

    pub fn show_toolbar(&self, visible: bool) {
        self.toolbar.set_visible(i32::from(visible));
        self.sidebar_sites.set_hidden(!visible);
        self.root.layout();
    }

    pub(super) fn fit_site_panel(&self, window_width: i32) {
        let tab_width = if self.side.is_visible() != 0 {
            self.sidebar_width.load(Ordering::Relaxed)
        } else {
            0
        };
        self.sidebar_sites.fit(window_width, tab_width);
    }
}

fn truncate(text: &str, maximum: usize) -> String {
    if let Some((offset, _)) = text.char_indices().nth(maximum) {
        format!("{}…", &text[..offset])
    } else {
        text.into()
    }
}

wrap_task! {
    struct HideNotice { chrome: std::rc::Weak<Chrome>, generation: u64 }
    impl Task {
        fn execute(&self) {
            if let Some(chrome) = self.chrome.upgrade()
                && chrome.notice_generation.get() == self.generation {
                chrome.notice_bar.set_visible(0);
                chrome.root.layout();
            }
        }
    }
}

/// The left page's share of split view, in thousandths.
fn split_weight(ratio: f64) -> i32 {
    (clamp_split_ratio(ratio) * 1000.0).round() as i32
}

pub fn panel(horizontal: bool, spacing: i32, padding: i32) -> (Panel, BoxLayout) {
    let panel = panel_create(None).expect("CEF panel");
    let layout = panel
        .set_to_box_layout(Some(&BoxLayoutSettings {
            horizontal: i32::from(horizontal),
            between_child_spacing: spacing,
            inside_border_insets: Insets {
                top: padding,
                right: padding,
                bottom: padding,
                left: padding,
            },
            cross_axis_alignment: AxisAlignment::STRETCH,
            ..Default::default()
        }))
        .expect("CEF box layout");
    (panel, layout)
}

pub fn add(panel: &impl ImplPanel, mut view: View) {
    panel.add_child_view(Some(&mut view));
}

pub fn flex(layout: &BoxLayout, mut view: View, weight: i32) {
    layout.set_flex_for_view(Some(&mut view), weight);
}

pub(super) fn button(id: WindowId, title: &str, tooltip: &str, action: Command) -> LabelButton {
    let button = label_button_create(
        Some(&mut ButtonAction::new(id, action)),
        Some(&CefString::from(title)),
    )
    .expect("CEF button");
    button.set_tooltip_text(Some(&CefString::from(tooltip)));
    button.set_accessible_name(Some(&CefString::from(tooltip)));
    button.set_font_list(Some(&CefString::from(FONT)));
    button
}

fn field(id: WindowId, find: bool, placeholder: &str) -> Textfield {
    let result = textfield_create(Some(&mut FieldEvents::new(id, find, Cell::new(false))))
        .expect("CEF text field");
    result.set_accessible_name(Some(&CefString::from(placeholder)));
    result.set_placeholder_text(Some(&CefString::from(placeholder)));
    result.set_font_list(Some(&CefString::from(FONT)));
    result
}

wrap_button_delegate! {
    struct ButtonAction { id: WindowId, action: Command }
    impl ViewDelegate {}
    impl ButtonDelegate {
        fn on_button_pressed(&self, _button: Option<&mut Button>) {
            enqueue(self.id, self.action.clone());
        }
    }
}

wrap_textfield_delegate! {
    struct FieldEvents { id: WindowId, find: bool, typed_letter: Cell<bool> }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: if self.find { 240 } else { 120 }, height: 32 }
        }

        fn on_blur(&self, _view: Option<&mut View>) {
            if !self.find {
                enqueue(self.id, Command::HideSuggestions);
            }
        }
    }
    impl TextfieldDelegate {
        fn on_key_event(&self, field: Option<&mut Textfield>, event: Option<&KeyEvent>) -> i32 {
            let (Some(field), Some(event)) = (field, event) else { return 0 };
            if !matches!(event.type_, KeyEventType::KEYDOWN | KeyEventType::RAWKEYDOWN) {
                return 0;
            }
            let key = event.windows_key_code;
            let plain = event.modifiers & (4 | 8 | 128) == 0;
            self.typed_letter.set(plain && matches!(key, 48..=90 | 186..=192 | 219..=222));
            let action = match (self.find, key) {
                (true, 13) => Command::FindNext(event.modifiers & 2 == 0),
                (true, 27) => Command::CloseFind,
                (false, 13) => Command::AddressEnter(CefString::from(&field.text()).to_string(), event.modifiers & 4 != 0),
                (false, 9) => {
                    let text = CefString::from(&field.text()).to_string();
                    let Some(fill) = keyword_fill(self.id, &text) else { return 0 };
                    Command::FillAddress(fill)
                }
                (false, 35 | 39) if event.modifiers & 2 == 0 && has_autofill(self.id) => Command::AcceptAutofill,
                (false, 27) => Command::CancelAddressEdit,
                (false, 38) => Command::SuggestStep(-1),
                (false, 40) => Command::SuggestStep(1),
                _ => return 0,
            };
            enqueue(self.id, action);
            1
        }

        fn on_after_user_action(&self, field: Option<&mut Textfield>) {
            if let Some(field) = field {
                let text = CefString::from(&field.text()).to_string();
                let selection = field.selected_range();
                let at_end = selection.from == selection.to && selection.to as usize == text.encode_utf16().count();
                let complete = self.typed_letter.replace(false) && at_end;
                let action = if self.find { Command::Find(text) } else { Command::Suggest(text, complete) };
                dispatch(self.id, action);
            }
        }
    }
}

wrap_panel_delegate! {
    struct SidebarSize { width: Arc<AtomicI32> }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: self.width.load(Ordering::Relaxed), height: 200 }
        }
    }
    impl PanelDelegate {}
}

wrap_panel_delegate! {
    struct StripSize { height: Arc<AtomicI32> }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            // CEF takes a size with no width as none, and would size the panel by its page.
            Size { width: 1, height: self.height.load(Ordering::Relaxed) }
        }
    }
    impl PanelDelegate {}
}

wrap_panel_delegate! {
    struct PanelSize { size: Size }
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size { self.size.clone() }
    }
    impl PanelDelegate {}
}
