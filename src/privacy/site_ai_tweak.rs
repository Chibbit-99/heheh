use std::sync::LazyLock;

use regex::Regex;

use super::site_tweaks::MAX_SITE_CSS;

static COMMAND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)^/tweak(?:\s+(.+))?$").unwrap());
static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)/\* scterra-ai: ([^*]*?) \*/\n.*?/\* end scterra-ai \*/\n?").unwrap()
});
static FIRST_FENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*```(?:css)?\s*\n?").unwrap());
static LAST_FENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n?```\s*$").unwrap());
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").unwrap());
static CANNOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^CANNOT\b").unwrap());
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[^{}]*\}").unwrap());
static UNSAFE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)@(?:import|font-face|charset|namespace)|(?:url|(?:-webkit-)?image-set|image|expression)\s*\(|javascript:|</?style|\\",
).unwrap()
});

pub const MAX_TWEAK_REQUEST: usize = 300;
pub const MAX_AI_TWEAK_CSS: usize = 4_000;
pub const SITE_TWEAK_PROMPT: &str = r#"You write CSS that changes how one website looks for the person using it, from their request and an outline of the page.

Reply with only CSS: no explanation, no Markdown fence. Rules:
- Use selectors from the outline (tags, ids, classes). Prefer ids and stable-looking class names; avoid names that look generated.
- Put !important on every declaration, as the site's own styles would otherwise win.
- To hide something use display: none !important.
- Only plain rules and @media. No @import, no url(), no fonts or images from anywhere, no content with links.
- Keep it short: only what the request needs.
If the request can't be done with CSS, reply with exactly: CANNOT"#;

pub fn tweak_command(text: &str) -> Option<&str> {
    COMMAND
        .captures(text.trim())
        .map(|matched| matched.get(1).map_or("", |request| request.as_str().trim()))
}

pub fn site_tweak_message(site: &str, request: &str, outline: &str, existing: &str) -> String {
    let request: String = request.chars().take(MAX_TWEAK_REQUEST).collect();
    let prior = if existing.trim().is_empty() {
        String::new()
    } else {
        let css: String = existing.chars().take(3_000).collect();
        format!("CSS already added for this site:\n{css}\n\n")
    };
    format!(
        "Site: {site}\nRequest: {request}\n\n{prior}Page outline (indented by nesting; size in pixels; then the start of its text):\n{outline}"
    )
}

pub fn clean_ai_css(reply: &str) -> Option<String> {
    let reply = FIRST_FENCE.replace(reply, "");
    let reply = LAST_FENCE.replace(&reply, "");
    let reply = COMMENT.replace_all(&reply, "");
    let css = reply.trim();
    if css.is_empty()
        || css.encode_utf16().count() > MAX_AI_TWEAK_CSS
        || CANNOT.is_match(css)
        || UNSAFE.is_match(css)
        || !RULE.is_match(css)
    {
        return None;
    }
    let mut depth = 0usize;
    for byte in css.bytes() {
        match byte {
            b'{' => depth += 1,
            b'}' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    (depth == 0).then(|| css.into())
}

pub fn with_ai_tweak(css: &str, request: &str, block: &str) -> Option<String> {
    let request = request.replace(['*', '/', '\n', '\r'], " ");
    let label: String = request
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_TWEAK_REQUEST)
        .collect();
    let divider = if css.trim().is_empty() { "" } else { "\n" };
    let next = format!(
        "{}{divider}/* scterra-ai: {label} */\n{block}\n/* end scterra-ai */\n",
        css.trim_end()
    );
    (next.encode_utf16().count() <= MAX_SITE_CSS).then_some(next)
}

pub fn ai_tweaks_of(css: &str) -> Vec<&str> {
    BLOCK
        .captures_iter(css)
        .map(|matched| matched.get(1).unwrap().as_str())
        .collect()
}

pub fn without_last_ai_tweak(css: &str) -> String {
    let Some(last) = BLOCK.find_iter(css).last() else {
        return css.into();
    };
    format!("{}{}", &css[..last.start()], &css[last.end()..])
}
