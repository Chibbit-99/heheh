//! Shared choice-list presentation. Callers own selection and dispatch.

pub const CSS: &str = r#"
.sc-choice-list { display:flex; flex-direction:column; border:1px solid var(--sc-border);
    border-radius:var(--sc-radius-lg); background:var(--sc-surface); }
.sc-choice { display:flex; width:100%; min-width:0; align-items:flex-start; gap:.75rem;
    padding:.625rem .75rem; border:0; border-radius:0; background:transparent;
    color:inherit; font:inherit; text-align:left; }
.sc-choice + .sc-choice { border-top:1px solid var(--sc-border); }
.sc-choice:first-child { border-start-start-radius:inherit; border-start-end-radius:inherit; }
.sc-choice:last-child { border-end-start-radius:inherit; border-end-end-radius:inherit; }
.sc-choice:focus-visible { outline:2px solid var(--sc-focus-ring); outline-offset:-2px; }
.sc-choice:disabled { opacity:.55; cursor:default; }
.sc-choice[aria-checked=true] { background:var(--sc-surface-active); }
.sc-choice[aria-checked=false]:enabled:hover { background:var(--sc-surface-hover); }
.sc-choice__mark { display:grid; place-items:center; flex:none; box-sizing:border-box;
    width:.875rem; height:.875rem; margin-top:3px; border:1px solid var(--sc-border-strong);
    background:var(--sc-field); border-radius:50%; }
.sc-choice[role=checkbox] .sc-choice__mark { border-radius:4px; }
.sc-choice[aria-checked=true] .sc-choice__mark { border-color:var(--sc-accent); background:transparent; }
.sc-choice[role=checkbox][aria-checked=true] .sc-choice__mark { background:var(--sc-accent); color:var(--sc-on-accent); }
.sc-choice__dot { width:.375rem; height:.375rem; border-radius:50%; background:var(--sc-accent); }
.sc-choice__copy { display:flex; min-width:0; flex:1; flex-direction:column; gap:.125rem; overflow-wrap:anywhere; }
.sc-choice__label { font-size:var(--sc-text-sm); }
.sc-choice[aria-checked=true] .sc-choice__label { font-weight:500; }
.sc-choice__note { font-size:var(--sc-text-xs); color:var(--sc-text-muted); }
"#;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Single,
    Multiple,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Choice<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub note: Option<&'a str>,
    /// Passive trailing text. Interactive companions belong outside the button.
    pub trailing: Option<&'a str>,
    pub checked: bool,
    pub disabled: bool,
}

/// Draws a list from caller-owned state. `data-choice` is an opaque caller-owned identifier.
pub fn render(label: &str, mode: Mode, choices: &[Choice<'_>]) -> String {
    let (group_role, choice_role) = match mode {
        Mode::Single => ("radiogroup", "radio"),
        Mode::Multiple => ("group", "checkbox"),
    };
    let mut html = format!(r#"<div class="sc-choice-list" role="{group_role}" aria-label=""#);
    escape(&mut html, label);
    html.push_str("\">");
    for choice in choices {
        let checked = choice.checked;
        let disabled = if choice.disabled { " disabled" } else { "" };
        html.push_str(&format!(
            r#"<button type="button" class="sc-choice" role="{choice_role}" aria-checked="{checked}"{disabled} data-choice=""#
        ));
        escape(&mut html, choice.id);
        html.push_str(r#""><span class="sc-choice__mark" aria-hidden="true">"#);
        if checked {
            html.push_str(match mode {
                Mode::Single => r#"<span class="sc-choice__dot"></span>"#,
                Mode::Multiple => r#"<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" focusable="false"><path d="m20 6-11 11-5-5"/></svg>"#,
            });
        }
        html.push_str(r#"</span><span class="sc-choice__copy"><span class="sc-choice__label">"#);
        escape(&mut html, choice.label);
        html.push_str("</span>");
        if let Some(note) = choice.note.filter(|text| !text.is_empty()) {
            html.push_str(r#"<span class="sc-choice__note">"#);
            escape(&mut html, note);
            html.push_str("</span>");
        }
        html.push_str("</span>");
        if let Some(trailing) = choice.trailing.filter(|text| !text.is_empty()) {
            html.push_str(r#"<span class="sc-choice__trailing">"#);
            escape(&mut html, trailing);
            html.push_str("</span>");
        }
        html.push_str("</button>");
    }
    html.push_str("</div>");
    html
}

fn escape(out: &mut String, value: &str) {
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
}
