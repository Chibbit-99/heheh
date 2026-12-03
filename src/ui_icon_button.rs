//! Accessible icon-button markup. Callers own actions and tooltip behavior.

use crate::spinner::push_escaped;

pub const CSS: &str = r#"
.sc-ui-icon-button { display:inline-flex; flex:none; align-items:center; justify-content:center;
    box-sizing:border-box; width:32px; height:32px; padding:0; border:0;
    border-radius:var(--sc-radius-md); background:transparent; color:var(--sc-text-muted);
    -webkit-app-region:no-drag; transition:color var(--sc-duration-fast), background-color var(--sc-duration-fast); }
.sc-ui-icon-button--small { width:24px; height:24px; }
.sc-ui-icon-button:enabled:hover { background:var(--sc-surface-hover); color:var(--sc-text); }
.sc-ui-icon-button:enabled:active { background:var(--sc-surface-active); }
.sc-ui-icon-button:disabled { pointer-events:none; color:var(--sc-text-faint); opacity:.6; }
.sc-ui-icon-button:focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }
.sc-ui-icon-button > svg { flex:none; }
"#;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IconButton<'a> {
    pub label: &'a str,
    pub action_id: Option<&'a str>,
    /// Human-readable shortcut metadata, not a binding or an ARIA shortcut declaration.
    pub shortcut: Option<&'a str>,
    /// Decorative SVG path data in a 24 × 24 viewbox. No arbitrary markup.
    pub icon_paths: &'a [&'a str],
    pub size: Size,
    pub disabled: bool,
}

/// Returns no control when the caller provides no accessible label.
pub fn render(icon: IconButton<'_>) -> Option<String> {
    if icon
        .label
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .is_empty()
    {
        return None;
    }
    let class = match icon.size {
        Size::Small => "sc-ui-icon-button sc-ui-icon-button--small",
        Size::Medium => "sc-ui-icon-button",
    };
    let mut html = format!(r#"<button type="button" class="{class}" aria-label=""#);
    push_escaped(&mut html, icon.label);
    html.push('"');
    if icon.disabled {
        html.push_str(" disabled");
    }
    if let Some(id) = icon.action_id {
        html.push_str(r#" data-icon-action=""#);
        push_escaped(&mut html, id);
        html.push('"');
    }
    if let Some(shortcut) = icon.shortcut.filter(|value| !value.is_empty()) {
        html.push_str(r#" data-icon-shortcut=""#);
        push_escaped(&mut html, shortcut);
        html.push('"');
    }
    html.push('>');
    if !icon.icon_paths.is_empty() {
        html.push_str(r#"<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true" focusable="false">"#);
        for path in icon.icon_paths {
            html.push_str(r#"<path d=""#);
            push_escaped(&mut html, path);
            html.push_str(r#""/>"#);
        }
        html.push_str("</svg>");
    }
    html.push_str("</button>");
    Some(html)
}
