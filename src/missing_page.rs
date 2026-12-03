//! Script-free presentation for a missing internal address or expired reader article.
//! This does not select routes or change the browser's internal-page policy.

pub const MAX_MISSING_ADDRESS_UNITS: usize = 4096;

const CSS: &str = r#"
.missing-page { max-width: 480px; margin: 0 auto; padding: 0 calc(var(--sc-space) * 6); text-align: center; }
.missing-page h1 { font-size: var(--sc-text-lg); }
.missing-page #address { overflow-wrap: anywhere; color: var(--sc-text-faint); font-family: var(--sc-font-mono); font-size: var(--sc-text-xs); }
.missing-page .actions { display: flex; flex-wrap: wrap; gap: calc(var(--sc-space) * 2); justify-content: center; }
.missing-page a {
  display: inline-flex;
  align-items: center;
  height: calc(var(--sc-space) * 8);
  padding: 0 calc(var(--sc-space) * 3);
  border: 1px solid var(--sc-border);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  color: var(--sc-text);
  font-weight: var(--sc-weight-medium);
  text-decoration: none;
}
.missing-page a:hover { background: var(--sc-surface-hover); }
.missing-page a.primary { border-color: transparent; background: var(--sc-text); color: var(--sc-surface); }
.missing-page a.primary:hover { background: var(--sc-text); opacity: 0.85; }
"#;

const ACTIONS: &str = r#"<div class="actions">
    <a class="primary" href="sc://newtab/">New tab</a>
    <a href="sc://settings/">Settings</a>
  </div>"#;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissingReason<'a> {
    Address(&'a str),
    ExpiredReader,
}

#[derive(Debug, Eq, PartialEq)]
pub struct MissingPage {
    pub title: &'static str,
    /// Static, page-scoped CSS for the existing protected shell.
    pub css: &'static str,
    /// A script-free section, including its own H1.
    pub fragment: String,
}

fn address_text(address: &str, out: &mut String) {
    // The original location label removes just one trailing slash.
    let address = address.strip_suffix('/').unwrap_or(address);
    let mut remaining = MAX_MISSING_ADDRESS_UNITS;
    for ch in address.chars() {
        let Some(next) = remaining.checked_sub(ch.len_utf16()) else {
            out.push('…');
            return;
        };
        remaining = next;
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

/// Render static copy and recovery links. A missing address is displayed as
/// text only, never interpreted as markup or transferred into a link.
pub fn render_missing_page(reason: MissingReason<'_>) -> MissingPage {
    let (title, copy) = match reason {
        MissingReason::Address(_) => (
            "There’s no page here",
            "This isn’t one of scTerra’s pages. Its own pages are listed in the sidebar of Settings.",
        ),
        MissingReason::ExpiredReader => (
            "This article has gone",
            "Reader view keeps an article only while its tab is open. Open the page again for a fresh copy.",
        ),
    };
    let mut fragment =
        format!("<section class=\"missing-page\">\n  <h1>{title}</h1>\n  <p>{copy}</p>\n");
    if let MissingReason::Address(address) = reason {
        fragment.push_str("  <p id=\"address\">");
        address_text(address, &mut fragment);
        fragment.push_str("</p>\n");
    }
    fragment.push_str("  ");
    fragment.push_str(ACTIONS);
    fragment.push_str("\n</section>");
    MissingPage {
        title,
        css: CSS,
        fragment,
    }
}
