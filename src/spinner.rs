//! Local 12px status spinner and its decorative variant for existing status regions.

pub const CSS: &str = r#"
.sc-spinner { display:block; box-sizing:border-box; flex:none; width:12px; height:12px;
    border:2px solid var(--sc-border-strong); border-top-color:var(--sc-accent);
    border-radius:50%; animation:sc-spinner-turn 1s linear infinite; }
.sc-spinner--inverse { border-color:color-mix(in srgb, currentColor 30%, transparent);
    border-top-color:currentColor; }
.sc-spinner--large { width:24px; height:24px; }
@keyframes sc-spinner-turn { to { transform:rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .sc-spinner { animation:none; } }
"#;

pub fn render(label: Option<&str>, inverse: bool) -> String {
    let class = if inverse {
        "sc-spinner sc-spinner--inverse"
    } else {
        "sc-spinner"
    };
    let mut html = format!(r#"<span class="{class}" role="status" aria-label=""#);
    push_escaped(&mut html, label.unwrap_or("Working"));
    html.push_str("\"></span>");
    html
}

/// Avoids a second live announcement inside a caller's existing status region.
pub fn decorative_large() -> &'static str {
    r#"<span class="sc-spinner sc-spinner--large" aria-hidden="true"></span>"#
}

pub(crate) fn push_escaped(out: &mut String, value: &str) {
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
