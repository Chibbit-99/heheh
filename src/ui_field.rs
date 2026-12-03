//! Script-free presentation for the original field controls. This emits
//! fixed markup and class hooks, not handlers, settings writes, or CSS.

const FOCUS: &str =
    "focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring";
const CONTROL: &str = "h-8 rounded-md border border-border bg-field px-2.5 text-sm text-text outline-none placeholder:text-text-faint";
const TEXTAREA: &str = "min-h-16 resize-y rounded-md border border-border bg-field px-2.5 py-2 text-sm leading-relaxed text-text outline-none placeholder:text-text-faint";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FieldState<'a> {
    pub label: &'a str,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputKind {
    Text,
    Search,
    Url,
    Email,
    Number,
}

impl InputKind {
    const fn attribute(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Search => "search",
            Self::Url => "url",
            Self::Email => "email",
            Self::Number => "number",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SelectOption<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub disabled: bool,
}

fn escape(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\0' => out.push('\u{FFFD}'),
            _ => out.push(ch),
        }
    }
}

fn attribute(out: &mut String, name: &'static str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    escape(out, value);
    out.push('"');
}

fn flagged(out: &mut String, name: &'static str, enabled: bool) {
    if enabled {
        out.push(' ');
        out.push_str(name);
    }
}

fn labelled(out: &mut String, state: FieldState<'_>) {
    attribute(out, "aria-label", state.label);
    flagged(out, "disabled", state.disabled);
}

/// The default input spellcheck state is off. A typed override is optional.
pub fn render_input(
    state: FieldState<'_>,
    kind: InputKind,
    value: &str,
    placeholder: Option<&str>,
    spellcheck: Option<bool>,
) -> String {
    let spellcheck = if spellcheck.unwrap_or(false) {
        "true"
    } else {
        "false"
    };
    let mut out = format!(
        "<input type=\"{}\" spellcheck=\"{spellcheck}\" class=\"{CONTROL} {FOCUS}\"",
        kind.attribute()
    );
    labelled(&mut out, state);
    attribute(&mut out, "value", value);
    if let Some(placeholder) = placeholder {
        attribute(&mut out, "placeholder", placeholder);
    }
    out.push('>');
    out
}

pub fn render_textarea(state: FieldState<'_>, value: &str, placeholder: Option<&str>) -> String {
    let mut out = format!("<textarea class=\"{TEXTAREA} {FOCUS}\"");
    labelled(&mut out, state);
    if let Some(placeholder) = placeholder {
        attribute(&mut out, "placeholder", placeholder);
    }
    // HTML consumes an initial LF in textarea markup. Supply that LF
    // ourselves so a caller's real leading LF survives the parser.
    out.push_str(">\n");
    escape(&mut out, value);
    out.push_str("</textarea>");
    out
}

pub fn render_select(
    state: FieldState<'_>,
    options: &[SelectOption<'_>],
    selected: Option<&str>,
) -> String {
    let mut out = format!("<select class=\"{CONTROL} {FOCUS} sc-select\"");
    labelled(&mut out, state);
    out.push('>');
    let mut selected = selected;
    for option in options {
        out.push_str("<option");
        attribute(&mut out, "value", option.value);
        if selected == Some(option.value) {
            flagged(&mut out, "selected", true);
            selected = None;
        }
        flagged(&mut out, "disabled", option.disabled);
        out.push('>');
        escape(&mut out, option.label);
        out.push_str("</option>");
    }
    out.push_str("</select>");
    out
}

/// Render the switch's role and initial state. The caller must explicitly
/// wire change handling if it later uses this in an interactive surface.
pub fn render_switch(state: FieldState<'_>, checked: bool) -> String {
    let fill = if checked {
        "bg-accent"
    } else {
        "bg-border-strong"
    };
    let mut out = format!(
        "<button type=\"button\" role=\"switch\" aria-checked=\"{checked}\" class=\"relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:pointer-events-none {FOCUS} {fill}\""
    );
    labelled(&mut out, state);
    out.push_str("><span aria-hidden=\"true\" class=\"absolute top-0.5 left-0.5 size-4 rounded-full bg-surface shadow-1 transition-transform");
    if checked {
        out.push_str(" translate-x-4");
    }
    out.push_str("\"></span></button>");
    out
}

/// Render a genuine, wrapping-label checkbox and an optional plain hint.
/// The native input can change locally; this helper does not save that state.
pub fn render_checkbox(state: FieldState<'_>, checked: bool, hint: Option<&str>) -> String {
    let label_state = if state.disabled {
        "opacity-50"
    } else {
        "cursor-pointer"
    };
    let mut out = format!(
        "<label class=\"flex min-w-0 items-start gap-2 text-xs text-text {label_state}\"><span class=\"relative mt-px grid size-4 shrink-0 place-items-center\"><input type=\"checkbox\" class=\"peer size-4 cursor-[inherit] appearance-none rounded-sm border border-border-strong bg-field transition-colors checked:border-accent checked:bg-accent {FOCUS}\""
    );
    flagged(&mut out, "checked", checked);
    flagged(&mut out, "disabled", state.disabled);
    out.push_str(r#"><svg aria-hidden="true" viewBox="0 0 16 16" class="pointer-events-none absolute hidden size-3 text-on-accent peer-checked:block"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" /></svg></span><span class="flex min-w-0 flex-col gap-0.5"><span>"#);
    escape(&mut out, state.label);
    out.push_str("</span>");
    if let Some(hint) = hint.filter(|hint| !hint.is_empty()) {
        out.push_str("<span class=\"text-2xs text-text-faint\">");
        escape(&mut out, hint);
        out.push_str("</span>");
    }
    out.push_str("</span></label>");
    out
}
