//! Reusable inline notice markup. Callers own actions and visibility.

use crate::spinner::push_escaped;

pub const DEFAULT_DISMISS_LABEL: &str = "Close this note";

pub const CSS: &str = r#"
.sc-notice { display:flex; align-items:center; gap:.625rem; box-sizing:border-box;
    min-height:2.25rem; padding:.375rem .75rem; border:1px solid var(--sc-border);
    border-radius:var(--sc-radius-md); color:var(--sc-text-muted); font-size:var(--sc-text-xs); }
.sc-notice--problem { border-color:color-mix(in srgb, var(--sc-danger) 30%, transparent); color:var(--sc-danger); }
.sc-notice__icon { display:flex; flex:none; color:var(--sc-text-faint); }
.sc-notice--problem .sc-notice__icon { color:var(--sc-danger); }
.sc-notice__body { flex:1; min-width:0; overflow-wrap:anywhere; }
.sc-notice__action { display:flex; flex:none; align-items:center; gap:.25rem; color:var(--sc-text); font-weight:500; }
.sc-notice__close { display:grid; flex:none; place-items:center; padding:0; margin-right:-.25rem;
    width:1.5rem; height:1.5rem; border:0; border-radius:var(--sc-radius-md);
    background:transparent; color:var(--sc-text-faint); transition:color .15s, background-color .15s; }
.sc-notice__close:hover { background:var(--sc-surface-hover); color:var(--sc-text); }
.sc-notice__close:focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:1px; }
"#;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Tone {
    #[default]
    Info,
    Problem,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Action<'a> {
    pub id: &'a str,
    pub label: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dismiss<'a> {
    pub id: &'a str,
    pub label: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Notice<'a> {
    pub tone: Tone,
    pub text: &'a str,
    /// Decorative SVG path data in a 24 × 24 viewbox. No arbitrary markup.
    pub icon_paths: &'a [&'a str],
    pub action: Option<Action<'a>>,
    pub dismiss: Option<Dismiss<'a>>,
}

pub fn render(notice: Notice<'_>) -> String {
    let (class, role) = match notice.tone {
        Tone::Info => ("sc-notice", "note"),
        Tone::Problem => ("sc-notice sc-notice--problem", "alert"),
    };
    let mut html = format!(r#"<div class="{class}" role="{role}">"#);
    if !notice.icon_paths.is_empty() {
        html.push_str(r#"<span class="sc-notice__icon" aria-hidden="true"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" focusable="false">"#);
        for path in notice.icon_paths {
            html.push_str(r#"<path d=""#);
            push_escaped(&mut html, path);
            html.push_str(r#""/>"#);
        }
        html.push_str("</svg></span>");
    }
    html.push_str(r#"<span class="sc-notice__body">"#);
    push_escaped(&mut html, notice.text);
    html.push_str("</span>");
    if let Some(action) = notice.action {
        html.push_str(
            r#"<span class="sc-notice__action"><button type="button" data-notice-action=""#,
        );
        push_escaped(&mut html, action.id);
        html.push_str("\">");
        push_escaped(&mut html, action.label);
        html.push_str("</button></span>");
    }
    if let Some(dismiss) = notice.dismiss {
        html.push_str(r#"<button type="button" class="sc-notice__close" aria-label=""#);
        push_escaped(&mut html, dismiss.label.unwrap_or(DEFAULT_DISMISS_LABEL));
        html.push_str(r#"" data-notice-dismiss=""#);
        push_escaped(&mut html, dismiss.id);
        html.push_str(r#""><svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true" focusable="false"><path d="M4 4l8 8M12 4l-8 8" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg></button>"#);
    }
    html.push_str("</div>");
    html
}
