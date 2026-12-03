//! Reusable pressed-toggle markup for internal surfaces.

use crate::spinner::push_escaped;

pub const CSS: &str = r#"
.sc-chip { display:flex; flex:none; align-items:center; gap:.375rem; box-sizing:border-box;
    height:28px; padding:0 .5rem; border:1px solid var(--sc-border); border-radius:var(--sc-radius-md);
    background:transparent; color:var(--sc-text-muted); font:inherit; font-size:var(--sc-text-xs);
    transition:background-color .15s, color .15s, border-color .15s; }
.sc-chip--small { height:24px; padding:0 .375rem; }
.sc-chip[aria-pressed=true] { border-color:var(--sc-border-strong); background:var(--sc-surface-active); color:var(--sc-text); }
.sc-chip[aria-pressed=false]:enabled:hover { background:var(--sc-surface-hover); color:var(--sc-text); }
.sc-chip:focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }
.sc-chip:disabled { opacity:.5; pointer-events:none; }
"#;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Chip<'a> {
    pub label: &'a str,
    pub id: &'a str,
    pub on: bool,
    pub disabled: bool,
    pub size: Size,
}

/// The caller interprets the opaque `data-chip` identifier and owns the pressed state.
pub fn render(chip: Chip<'_>) -> String {
    let pressed = chip.on;
    let class = match chip.size {
        Size::Small => "sc-chip sc-chip--small",
        Size::Medium => "sc-chip",
    };
    let disabled = if chip.disabled { " disabled" } else { "" };
    let mut html = format!(
        r#"<button type="button" class="{class}" aria-pressed="{pressed}"{disabled} data-chip=""#
    );
    push_escaped(&mut html, chip.id);
    html.push_str("\">");
    push_escaped(&mut html, chip.label);
    html.push_str("</button>");
    html
}
