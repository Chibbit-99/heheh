use std::cell::Cell;

use cef::*;

use super::{Command, TabId, WindowId, dispatch, enqueue};
use scterra::{
    native_theme::{DARK, LIGHT},
    profile::{Bookmark, Settings},
};

const TOOLBAR: u32 = 0xfff9f9f9;
const SURFACE: u32 = 0xfff9f9f9;
const TAB_SELECTED: i32 = 50_000;
const SIDEBAR_WIDTH: i32 = 240;
const FONT: &str = "sans-serif, 13px";

pub struct Chrome {
    dark: Cell<Option<bool>>,
    pub root: Panel,
    pub pages: Panel,
    pub address: Textfield,
    pub find: Textfield,
    find_bar: Panel,
    find_count: LabelButton,
    toolbar: Panel,
    side: Panel,
    top: Panel,
    bookmarks: Panel,
    suggestions: Panel,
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
        let (top, _) = panel(true, 3, 4);
        top.set_background_color(SURFACE);
        let (toolbar, toolbar_layout) = panel(true, 4, 5);
        toolbar.set_background_color(TOOLBAR);
        let back = button(id, "←", "Back (Alt+Left)", Command::Back, false);
        let forward = button(id, "→", "Forward (Alt+Right)", Command::Forward, false);
        let reload = button(id, "↻", "Reload (Ctrl+R)", Command::Reload(false), false);
        let home = button(
            id,
            "⌂",
            "Home (Alt+Home)",
            Command::Page("sc://newtab/"),
            false,
        );
        let address = field(id, false, "Search or enter address");
        let star = button(
            id,
            "☆",
            "Bookmark this page (Ctrl+D)",
            Command::Bookmark,
            false,
        );
        let split = button(id, "◫", "Toggle split view", Command::Split, false);
        let library = button(
            id,
            "Library",
            "Open bookmarks",
            Command::Page("sc://bookmarks/"),
            false,
        );
        let config = button(id, "☰", "Browser commands (Ctrl+K)", Command::Menu, false);
        for child in [
            View::from(&back),
            View::from(&forward),
            View::from(&reload),
            View::from(&home),
            View::from(&address),
            View::from(&star),
            View::from(&split),
            View::from(&library),
            View::from(&config),
        ] {
            add(&toolbar, child);
        }
        flex(&toolbar_layout, View::from(&address), 1);

        let (bookmarks, _) = panel(true, 4, 3);
        bookmarks.set_background_color(TOOLBAR);
        let (suggestions, _) = panel(false, 1, 6);
        suggestions.set_background_color(TOOLBAR);
        suggestions.set_visible(0);

        let (body, body_layout) = panel(true, 0, 0);
        let side = panel_create(Some(&mut SidebarSize::new())).expect("CEF sidebar");
        side.set_to_box_layout(Some(&BoxLayoutSettings {
            cross_axis_alignment: AxisAlignment::STRETCH,
            inside_border_insets: Insets {
                top: 6,
                right: 6,
                bottom: 6,
                left: 6,
            },
            ..Default::default()
        }));
        side.set_background_color(SURFACE);
        let (pages, _) = panel(true, 1, 0);

        let (find_bar, find_layout) = panel(true, 4, 5);
        find_bar.set_background_color(TOOLBAR);
        let find = field(id, true, "Find in page");
        let find_count = button(id, "", "Matches", Command::None, false);
        find_count.set_focusable(0);
        for child in [
            View::from(&find),
            View::from(&find_count),
            View::from(&button(
                id,
                "↑",
                "Previous match",
                Command::FindNext(false),
                false,
            )),
            View::from(&button(
                id,
                "↓",
                "Next match",
                Command::FindNext(true),
                false,
            )),
            View::from(&button(id, "×", "Close find", Command::CloseFind, false)),
        ] {
            add(&find_bar, child);
        }
        flex(&find_layout, View::from(&find), 1);
        find_bar.set_visible(0);

        add(&body, View::from(&side));
        add(&body, View::from(&pages));
        flex(&body_layout, View::from(&pages), 1);
        for child in [&top, &toolbar, &bookmarks, &suggestions, &body, &find_bar] {
            add(&root, View::from(child));
        }
        flex(&layout, View::from(&body), 1);

        Self {
            dark: Cell::new(None),
            root,
            pages,
            address,
            find,
            find_bar,
            find_count,
            toolbar,
            side,
            top,
            bookmarks,
            suggestions,
            back,
            forward,
            reload,
            star,
        }
    }

    pub fn apply_theme(&self, window: &Window, dark: bool) {
        if self.dark.replace(Some(dark)) == Some(dark) {
            return;
        }
        use sys::cef_color_id_t::*;
        let colors = if dark { DARK } else { LIGHT };
        let surface = if dark { 0xff121212 } else { 0xffffffff };
        let active = if dark { 0xff2a2a2a } else { 0xffededed };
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
        window.set_theme_color(TAB_SELECTED, active);
        window.theme_changed();
        for panel in [
            &self.root,
            &self.top,
            &self.toolbar,
            &self.side,
            &self.bookmarks,
            &self.suggestions,
            &self.find_bar,
        ] {
            panel.set_background_color(colors.background);
        }
    }

    pub fn tabs(&self, id: WindowId, entries: &[TabLabel], vertical: bool) {
        let target = if vertical { &self.side } else { &self.top };
        let hidden = if vertical { &self.top } else { &self.side };
        hidden.set_visible(0);
        target.set_visible(1);
        target.remove_all_child_views();

        let plus = button(id, "+ New tab", "New tab (Ctrl+T)", Command::NewTab, false);
        let (entries_panel, layout) = panel(!vertical, 2, 0);
        if vertical {
            let scroll = scroll_view_create(None).expect("CEF scroll view");
            scroll.set_background_color(self.side.background_color());
            scroll.set_content_view(Some(&mut View::from(&entries_panel)));
            add(target, View::from(&scroll));
            if let Some(layout) = target
                .get_layout()
                .and_then(|layout| layout.as_box_layout())
            {
                flex(&layout, View::from(&scroll), 1);
            }
        } else {
            add(target, View::from(&plus));
            add(target, View::from(&entries_panel));
            if let Some(layout) = target
                .get_layout()
                .and_then(|layout| layout.as_box_layout())
            {
                flex(&layout, View::from(&entries_panel), 1);
            }
        }

        let limit = if vertical { entries.len() } else { 10 };
        let start = entries
            .iter()
            .position(|tab| tab.active)
            .map_or(0, |index| index.saturating_sub(limit.saturating_sub(1)));
        for tab in entries.iter().skip(start).take(limit) {
            let state = if tab.loading {
                "◌ "
            } else if tab.pinned {
                "◆ "
            } else if tab.split {
                "◫ "
            } else {
                ""
            };
            let title = truncate(&tab.title, if vertical { 21 } else { 12 });
            let (row, row_layout) = panel(true, 2, 0);
            let main = button(
                id,
                &format!("{state}{title}"),
                &format!("{} — {}", tab.title, tab.url),
                Command::Activate(tab.id),
                tab.active,
            );
            add(&row, View::from(&main));
            flex(&row_layout, View::from(&main), 1);
            if !tab.pinned {
                add(
                    &row,
                    View::from(&button(
                        id,
                        "×",
                        &format!("Close {}", tab.title),
                        Command::CloseTab(Some(tab.id)),
                        false,
                    )),
                );
            }
            add(&entries_panel, View::from(&row));
            if !vertical {
                flex(&layout, View::from(&row), 1);
            }
        }
        if vertical {
            add(&entries_panel, View::from(&plus));
            let height = entries_panel.preferred_size().height;
            entries_panel.set_size(Some(&Size {
                width: SIDEBAR_WIDTH - 20,
                height,
            }));
        }
        self.root.layout();
    }

    pub fn bookmarks(&self, id: WindowId, settings: &Settings, entries: &[Bookmark]) {
        self.bookmarks
            .set_visible(i32::from(settings.bookmarks_bar));
        self.bookmarks.remove_all_child_views();
        if settings.bookmarks_bar {
            if entries.is_empty() {
                let hint = button(
                    id,
                    "Press Ctrl D to bookmark a page",
                    "Bookmark this page",
                    Command::Bookmark,
                    false,
                );
                hint.set_focusable(0);
                add(&self.bookmarks, View::from(&hint));
            }
            for bookmark in entries.iter().take(8) {
                let title = if bookmark.title.is_empty() {
                    &bookmark.url
                } else {
                    &bookmark.title
                };
                let action = Command::Go(bookmark.url.clone());
                add(
                    &self.bookmarks,
                    View::from(&button(
                        id,
                        &truncate(title, 18),
                        &bookmark.url,
                        action,
                        false,
                    )),
                );
            }
        }
        self.root.layout();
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

    pub fn show_find(&self, visible: bool) {
        self.find_bar.set_visible(i32::from(visible));
        self.root.layout();
        if visible {
            self.find.request_focus();
            self.find.select_all(0);
        }
    }

    pub fn find_result(&self, position: i32, total: i32) {
        let message = if total == 0 {
            "0 matches".to_owned()
        } else {
            format!("{position} of {total}")
        };
        self.find_count
            .set_text(Some(&CefString::from(message.as_str())));
        self.root.layout();
    }

    pub fn suggestions(&self, id: WindowId, entries: &[Suggestion], selected: Option<usize>) {
        self.suggestions.set_visible(i32::from(!entries.is_empty()));
        self.suggestions.remove_all_child_views();
        for (index, row) in entries.iter().enumerate() {
            let title = format!(
                "{}   ·   {}",
                truncate(&row.label, 42),
                truncate(&row.detail, 75)
            );
            add(
                &self.suggestions,
                View::from(&button(
                    id,
                    &title,
                    &row.detail,
                    row.action.clone(),
                    selected == Some(index),
                )),
            );
        }
        self.root.layout();
    }

    pub fn show_toolbar(&self, visible: bool) {
        self.toolbar.set_visible(i32::from(visible));
        self.root.layout();
    }
}

fn truncate(text: &str, maximum: usize) -> String {
    if let Some((offset, _)) = text.char_indices().nth(maximum) {
        format!("{}…", &text[..offset])
    } else {
        text.into()
    }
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

fn button(
    id: WindowId,
    title: &str,
    tooltip: &str,
    action: Command,
    selected: bool,
) -> LabelButton {
    let button = label_button_create(
        Some(&mut ButtonAction::new(id, action, selected)),
        Some(&CefString::from(title)),
    )
    .expect("CEF button");
    button.set_tooltip_text(Some(&CefString::from(tooltip)));
    button.set_accessible_name(Some(&CefString::from(tooltip)));
    button.set_font_list(Some(&CefString::from(FONT)));
    button
}

fn field(id: WindowId, find: bool, placeholder: &str) -> Textfield {
    let result = textfield_create(Some(&mut FieldEvents::new(id, find))).expect("CEF text field");
    result.set_accessible_name(Some(&CefString::from(placeholder)));
    result.set_placeholder_text(Some(&CefString::from(placeholder)));
    result.set_font_list(Some(&CefString::from(FONT)));
    result
}

wrap_button_delegate! {
    struct ButtonAction { id: WindowId, action: Command, selected: bool }
    impl ViewDelegate {
        fn on_theme_changed(&self, view: Option<&mut View>) {
            if self.selected && let Some(view) = view {
                view.set_background_color(view.theme_color(TAB_SELECTED));
            }
        }
    }
    impl ButtonDelegate {
        fn on_button_pressed(&self, _button: Option<&mut Button>) {
            enqueue(self.id, self.action.clone());
        }
    }
}

wrap_textfield_delegate! {
    struct FieldEvents { id: WindowId, find: bool }
    impl ViewDelegate {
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
            let action = match (self.find, event.windows_key_code) {
                (true, 13) => Command::FindNext(event.modifiers & 2 == 0),
                (true, 27) => Command::CloseFind,
                (false, 13) => Command::AddressEnter(CefString::from(&field.text()).to_string()),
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
                let action = if self.find { Command::Find(text) } else { Command::Suggest(text) };
                dispatch(self.id, action);
            }
        }
    }
}

wrap_panel_delegate! {
    struct SidebarSize {}
    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: SIDEBAR_WIDTH, height: 200 }
        }
    }
    impl PanelDelegate {}
}
