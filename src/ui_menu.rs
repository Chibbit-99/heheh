//! Passive menu presentation and navigation from the original UI component.
//! The host owns event dispatch, focus and actual commands.

use std::fmt::Write;

const PANEL: &str =
    "sc-glass-strong z-30 flex flex-col rounded-lg p-1 text-text shadow-3 outline-none";
const ITEM: &str = "flex min-h-8 w-full shrink-0 items-center gap-2.5 rounded-md px-2 py-1 \
    text-left text-sm outline-none transition-colors enabled:hover:bg-surface-hover \
    focus-visible:bg-surface-hover disabled:opacity-45";
const CHECK: &str = concat!(
    r#"<svg aria-hidden="true" viewBox="0 0 16 16" class="size-3.5 shrink-0 text-accent">"#,
    r#"<path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="1.8" "#,
    r#"stroke-linecap="round" stroke-linejoin="round" /></svg>"#,
);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PanelRole {
    #[default]
    Menu,
    Dialog,
    Listbox,
}

impl PanelRole {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Dialog => "dialog",
            Self::Listbox => "listbox",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Align {
    #[default]
    Start,
    End,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Placement {
    #[default]
    Below,
    Above,
}

pub struct MenuOptions<'a> {
    pub align: Align,
    pub placement: Placement,
    pub width_class: &'a str,
    pub outer_class: &'a str,
}

impl Default for MenuOptions<'_> {
    fn default() -> Self {
        Self {
            align: Align::Start,
            placement: Placement::Below,
            width_class: "w-72",
            outer_class: "",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuKey {
    ArrowDown,
    ArrowUp,
    Home,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FocusRow<'a> {
    pub role: &'a str,
    pub disabled: bool,
    pub aria_disabled: bool,
}

impl FocusRow<'_> {
    fn is_focusable(self) -> bool {
        (self.role.starts_with("menuitem") && !self.disabled)
            || (self.role == "option" && !self.aria_disabled)
    }
}

/// Returns a source index, not an index in the filtered list of eligible rows.
pub fn next_focus(rows: &[FocusRow<'_>], current: Option<usize>, key: MenuKey) -> Option<usize> {
    let mut eligible = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.is_focusable());
    let (first, _) = eligible.next()?;
    match key {
        MenuKey::Home => Some(first),
        MenuKey::End => Some(eligible.next_back().map_or(first, |(i, _)| i)),
        MenuKey::ArrowDown => {
            if Some(first) != current && !eligible.any(|(index, _)| Some(index) == current) {
                return Some(first);
            }
            Some(eligible.next().map_or(first, |(i, _)| i))
        }
        MenuKey::ArrowUp => {
            let mut previous = first;
            for (index, _) in eligible {
                if Some(index) == current {
                    return Some(previous);
                }
                previous = index;
            }
            // Both the first row and focus outside the eligible list wrap.
            Some(previous)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuAction {
    Toggle,
    Close,
    Escape,
    OutsidePointer,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MenuState {
    own: bool,
    controlled: Option<bool>,
}

impl MenuState {
    pub fn set_controlled(&mut self, shown: Option<bool>) {
        self.controlled = shown;
    }

    pub fn is_open(self) -> bool {
        self.controlled.unwrap_or(self.own)
    }

    /// Returns the value to notify onOpenChange with, if the event acts.
    pub fn apply(&mut self, action: MenuAction) -> Option<bool> {
        let shown = self.is_open();
        let next = match action {
            MenuAction::Toggle => !shown,
            MenuAction::Close => false,
            MenuAction::Escape | MenuAction::OutsidePointer if shown => false,
            MenuAction::Escape | MenuAction::OutsidePointer => return None,
        };
        self.own = next;
        Some(next)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Item<'a> {
    pub label: &'a str,
    pub hint: Option<&'a str>,
    pub icon_text: Option<&'a str>,
    pub trailing_text: Option<&'a str>,
    pub title: Option<&'a str>,
    pub disabled: bool,
    pub danger: bool,
    pub checked: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
pub enum Row<'a> {
    Item(Item<'a>),
    Label(&'a str),
    Separator,
}

fn escape(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
}

fn append_item(out: &mut String, item: Item<'_>) {
    let role = if item.checked.is_some() {
        "menuitemradio"
    } else {
        "menuitem"
    };
    let tone = if item.danger {
        "text-danger"
    } else {
        "text-text"
    };
    let _ = write!(out, r#"<button type="button" role="{role}""#);
    if let Some(checked) = item.checked {
        let _ = write!(out, r#" aria-checked="{checked}""#);
    }
    if item.disabled {
        out.push_str(" disabled");
    }
    if let Some(title) = item.title {
        out.push_str(" title=\"");
        escape(out, title);
        out.push('"');
    }
    let _ = write!(out, r#" class="{ITEM} {tone}">"#);
    if let Some(icon) = item.icon_text.filter(|icon| !icon.is_empty()) {
        let tone = if item.danger {
            "text-danger"
        } else {
            "text-text-muted"
        };
        let _ = write!(
            out,
            r#"<span class="flex size-4 shrink-0 items-center justify-center {tone}">"#
        );
        escape(out, icon);
        out.push_str("</span>");
    }
    out.push_str(r#"<span class="flex min-w-0 flex-1 flex-col"><span class="truncate">"#);
    escape(out, item.label);
    out.push_str("</span>");
    if let Some(hint) = item.hint.filter(|hint| !hint.is_empty()) {
        out.push_str(r#"<span class="text-2xs leading-snug text-text-faint">"#);
        escape(out, hint);
        out.push_str("</span>");
    }
    out.push_str("</span>");
    if let Some(trailing) = item.trailing_text {
        escape(out, trailing);
    }
    if item.checked == Some(true) {
        out.push_str(CHECK);
    }
    out.push_str("</button>");
}

pub fn render_panel(label: &str, role: PanelRole, extra_class: &str, rows: &[Row<'_>]) -> String {
    let mut out = String::new();
    let _ = write!(out, r#"<div role="{}" aria-label=""#, role.as_str());
    escape(&mut out, label);
    let _ = write!(out, r#"" tabindex="-1" class="{PANEL}"#);
    if !extra_class.is_empty() {
        out.push(' ');
        escape(&mut out, extra_class);
    }
    out.push_str("\">");
    for &row in rows {
        match row {
            Row::Item(item) => append_item(&mut out, item),
            Row::Label(text) => {
                out.push_str(r#"<p class="px-2 pt-2 pb-1 text-2xs font-medium text-text-faint">"#);
                escape(&mut out, text);
                out.push_str("</p>");
            }
            Row::Separator => out.push_str(
                r#"<div role="separator" class="mx-1 my-1 h-px shrink-0 bg-border"></div>"#,
            ),
        }
    }
    out.push_str("</div>");
    out
}

/// Produces escaped markup with an ordinary text trigger; no events or script.
pub fn render_menu(
    label: &str,
    trigger_text: &str,
    open: bool,
    options: &MenuOptions<'_>,
    rows: &[Row<'_>],
) -> String {
    let mut out = String::from(r#"<div class="relative"#);
    if !options.outer_class.is_empty() {
        out.push(' ');
        escape(&mut out, options.outer_class);
    }
    let _ = write!(
        out,
        r#""><button type="button" aria-haspopup="menu" aria-expanded="{open}">"#
    );
    escape(&mut out, trigger_text);
    out.push_str("</button>");
    if open {
        let placement = match options.placement {
            Placement::Below => "top-full mt-1",
            Placement::Above => "bottom-full mb-1.5",
        };
        let align = match options.align {
            Align::Start => "left-0",
            Align::End => "right-0",
        };
        let _ = write!(out, r#"<div class="absolute z-30 {placement} {align}">"#);
        let classes = format!(
            "{} max-h-[min(28rem,70vh)] overflow-y-auto",
            options.width_class
        );
        out.push_str(&render_panel(label, PanelRole::Menu, &classes, rows));
        out.push_str("</div>");
    }
    out.push_str("</div>");
    out
}
