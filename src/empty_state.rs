//! Safe markup for the common status shown where an internal list has no rows.
pub const CSS: &str = r#"
.sc-empty-state { display:flex; flex-direction:column; align-items:center; gap:.5rem;
    padding:2.5rem 1.5rem; border:1px dashed var(--sc-border); border-radius:var(--sc-radius-lg); text-align:center; }
.sc-empty-state--compact { padding:1.5rem 1rem; border:0; border-radius:0; }
.sc-empty-state > svg { color:var(--sc-text-faint); flex-shrink:0; }
.sc-empty-state > p { margin:0; overflow-wrap:anywhere; }
.sc-empty-state__title { font-weight:500; }
.sc-empty-state__help { max-width:24rem; font-size:var(--sc-text-xs); color:var(--sc-text-muted); }
.sc-empty-state__actions { display:flex; flex-wrap:wrap; justify-content:center; gap:.375rem; padding-top:.5rem; }
"#;
const SEARCH_X: &[&str] = &[
    "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0",
    "m8 8 4 4m0-4-4 4",
    "M16 16l5 5",
];
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Action<'a> {
    pub id: &'a str,
    pub label: &'a str,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EmptyState<'a> {
    /// SVG path data only, not arbitrary markup.
    pub icon_paths: &'a [&'a str],
    pub title: &'a str,
    pub help: Option<&'a str>,
    pub actions: &'a [Action<'a>],
    pub compact: bool,
}
pub fn no_matches(help: Option<&str>) -> EmptyState<'_> {
    EmptyState {
        icon_paths: SEARCH_X,
        title: "Nothing matches that search",
        help: Some(help.unwrap_or("Try fewer or different words.")),
        actions: &[],
        compact: false,
    }
}
pub fn render(s: EmptyState<'_>) -> String {
    let class = if s.compact {
        "sc-empty-state sc-empty-state--compact"
    } else {
        "sc-empty-state"
    };
    let mut out = format!(
        r#"<div role="status" class="{class}"><svg aria-hidden="true" focusable="false" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">"#
    );
    for path in s.icon_paths {
        out.push_str("<path d=\"");
        escape(&mut out, path);
        out.push_str("\"/>");
    }
    out.push_str("</svg><p class=\"sc-empty-state__title\">");
    escape(&mut out, s.title);
    out.push_str("</p>");
    if let Some(help) = s.help.filter(|x| !x.is_empty()) {
        out.push_str("<p class=\"sc-empty-state__help\">");
        escape(&mut out, help);
        out.push_str("</p>");
    }
    if !s.actions.is_empty() {
        out.push_str("<div class=\"sc-empty-state__actions\">");
        for action in s.actions {
            out.push_str("<button type=\"button\" data-action=\"");
            escape(&mut out, action.id);
            out.push_str("\">");
            escape(&mut out, action.label);
            out.push_str("</button>");
        }
        out.push_str("</div>");
    }
    out.push_str("</div>");
    out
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
