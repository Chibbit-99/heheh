//! Shared button markup. The caller owns events, actions, and surrounding forms.

use crate::spinner::push_escaped;

pub const CSS: &str = r#"
.sc-ui-button { display:inline-flex; flex:none; align-items:center; justify-content:center;
    box-sizing:border-box; border:0; border-radius:var(--sc-radius-md); font:inherit; font-weight:500;
    white-space:nowrap; -webkit-app-region:no-drag;
    transition-property:background-color,color,opacity,scale; transition-duration:var(--sc-duration-fast); }
.sc-ui-button:enabled:active { scale:.98; }
.sc-ui-button:focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }
.sc-ui-button:disabled { pointer-events:none; opacity:.5; }
.sc-ui-button--small { height:28px; gap:6px; padding:0 10px; font-size:var(--sc-text-xs); }
.sc-ui-button--medium { height:32px; gap:8px; padding:0 12px; font-size:var(--sc-text-sm); }
.sc-ui-button--large { height:40px; gap:8px; padding:0 20px; font-size:var(--sc-text-sm); }
.sc-ui-button--primary { background:var(--sc-text); color:var(--sc-surface); }
.sc-ui-button--primary:enabled:hover { opacity:.85; }
.sc-ui-button--secondary { background:var(--sc-surface); color:var(--sc-text); box-shadow:var(--sc-shadow-1); }
.sc-ui-button--secondary:enabled:hover { background:var(--sc-surface-hover); }
.sc-ui-button--ghost { background:transparent; color:var(--sc-text-muted); }
.sc-ui-button--ghost:enabled:hover { background:var(--sc-surface-hover); color:var(--sc-text); }
.sc-ui-button > svg { flex:none; }
@media (prefers-reduced-motion: reduce) {
    .sc-ui-button { transition:none; }
    .sc-ui-button:enabled:active { scale:1; }
}
"#;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Variant {
    Primary,
    #[default]
    Secondary,
    Ghost,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonType {
    #[default]
    Button,
    Submit,
    Reset,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Button<'a> {
    pub label: &'a str,
    pub aria_label: Option<&'a str>,
    pub action_id: Option<&'a str>,
    /// Decorative SVG paths in a 24 × 24 viewbox. Icon-only buttons need an accessible label.
    pub icon_paths: &'a [&'a str],
    pub variant: Variant,
    pub size: Size,
    pub kind: ButtonType,
    pub disabled: bool,
}

pub fn render(button: Button<'_>) -> String {
    let variant = match button.variant {
        Variant::Primary => "primary",
        Variant::Secondary => "secondary",
        Variant::Ghost => "ghost",
    };
    let size = match button.size {
        Size::Small => "small",
        Size::Medium => "medium",
        Size::Large => "large",
    };
    let kind = match button.kind {
        ButtonType::Button => "button",
        ButtonType::Submit => "submit",
        ButtonType::Reset => "reset",
    };
    let mut html = format!(
        r#"<button type="{kind}" class="sc-ui-button sc-ui-button--{variant} sc-ui-button--{size}""#
    );
    if button.disabled {
        html.push_str(" disabled");
    }
    if let Some(label) = button.aria_label {
        html.push_str(r#" aria-label=""#);
        push_escaped(&mut html, label);
        html.push('"');
    }
    if let Some(id) = button.action_id {
        html.push_str(r#" data-button=""#);
        push_escaped(&mut html, id);
        html.push('"');
    }
    html.push('>');
    if !button.icon_paths.is_empty() {
        html.push_str(r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true" focusable="false">"#);
        for path in button.icon_paths {
            html.push_str(r#"<path d=""#);
            push_escaped(&mut html, path);
            html.push_str(r#""/>"#);
        }
        html.push_str("</svg>");
    }
    push_escaped(&mut html, button.label);
    html.push_str("</button>");
    html
}
