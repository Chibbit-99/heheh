//! Shared presentation for a row of mutually exclusive options.

use crate::spinner::push_escaped;

pub const CSS: &str = r#"
.sc-segmented { display:flex; gap:.125rem; padding:3px; border:1px solid var(--sc-border);
    border-radius:var(--sc-radius-md); background:var(--sc-surface); }
.sc-segmented[aria-disabled=true] { opacity:.5; }
.sc-segmented__option { height:28px; padding:0 .75rem; box-sizing:border-box; border:0;
    border-radius:var(--sc-radius-sm); background:transparent; color:var(--sc-text-muted);
    font:inherit; font-size:var(--sc-text-sm); font-weight:500; white-space:nowrap;
    transition:background-color .15s, color .15s; }
.sc-segmented--fill .sc-segmented__option { flex:1; }
.sc-segmented--small .sc-segmented__option { height:24px; font-size:var(--sc-text-xs); }
.sc-segmented__option[aria-checked=true] { background:var(--sc-text); color:var(--sc-surface); }
.sc-segmented__option[aria-checked=false]:enabled:hover { background:var(--sc-surface-hover); color:var(--sc-text); }
.sc-segmented__option:focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }
"#;

/// Equality follows the original strict equality for its string, number, and boolean options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    Text(&'a str),
    Number(f64),
    Bool(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment<'a> {
    /// Opaque, caller-owned dispatch identifier, separate from the typed option value.
    pub id: &'a str,
    pub label: &'a str,
    pub value: Value<'a>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Style {
    pub disabled: Option<bool>,
    pub fill: bool,
    pub size: Size,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            disabled: None,
            fill: true,
            size: Size::Medium,
        }
    }
}

/// Renders the caller's current selection; event handling and state changes stay with the caller.
pub fn render(label: &str, selected: Value<'_>, options: &[Segment<'_>], style: Style) -> String {
    let mut html = String::from(r#"<div class="sc-segmented"#);
    if style.fill {
        html.push_str(" sc-segmented--fill");
    }
    if style.size == Size::Small {
        html.push_str(" sc-segmented--small");
    }
    html.push_str(r#"" role="radiogroup" aria-label=""#);
    push_escaped(&mut html, label);
    html.push('"');
    if let Some(disabled) = style.disabled {
        html.push_str(if disabled {
            r#" aria-disabled="true""#
        } else {
            r#" aria-disabled="false""#
        });
    }
    html.push('>');

    for option in options {
        html.push_str(
            r#"<button type="button" class="sc-segmented__option" role="radio" aria-checked=""#,
        );
        html.push_str(if option.value == selected {
            "true"
        } else {
            "false"
        });
        html.push('"');
        if style.disabled == Some(true) {
            html.push_str(" disabled");
        }
        html.push_str(r#" data-segment=""#);
        push_escaped(&mut html, option.id);
        html.push_str("\">");
        push_escaped(&mut html, option.label);
        html.push_str("</button>");
    }
    html.push_str("</div>");
    html
}
