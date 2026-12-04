use std::{
    fmt::Write,
    sync::{Arc, Mutex, OnceLock},
};

use base64::Engine;
use cef::*;
use scterra::{
    navigation::is_web,
    profile::{Data, Profile},
};
use url::Url;

pub const SCHEME: &str = "sc";
const SECURITY_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; font-src data:; form-action sc:; base-uri 'none'; frame-ancestors 'none'";
/// Pages drawn in the original's frame, with its stylesheet and the one script they share.
const FRAMED: &[&str] = &[
    "history",
    "downloads",
    "archive",
    "reading",
    "bookmarks",
    "settings",
];
/// The engine the About page names: the Chromium of the CEF this build uses (Cargo.toml's `cef`).
const ENGINE: &str = "Chromium 158, through the Chromium Embedded Framework";

/// The policy for framed pages: as [`SECURITY_POLICY`], plus the shared script, allowed by its hash.
fn framed_policy() -> &'static str {
    static POLICY: OnceLock<String> = OnceLock::new();
    POLICY.get_or_init(|| {
        format!(
            "default-src 'none'; style-src 'unsafe-inline'; font-src data:; img-src data:; script-src {}; form-action sc:; base-uri 'none'; frame-ancestors 'none'",
            scterra::web_ui::script_source()
        )
    })
}

pub type SharedProfile = Arc<Mutex<Profile>>;

pub fn install(context: &RequestContext, profile: SharedProfile) -> bool {
    context.register_scheme_handler_factory(
        Some(&CefString::from(SCHEME)),
        None,
        Some(&mut InternalPages::new(profile)),
    ) != 0
}

wrap_scheme_handler_factory! {
    struct InternalPages {
        profile: SharedProfile,
    }

    impl SchemeHandlerFactory {
        fn create(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _scheme: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let request = request?;
            if browser.is_none()
                || frame?.is_main() == 0
                || request.resource_type() != ResourceType::MAIN_FRAME
                || CefString::from(&request.method()).to_string() != "GET"
            {
                return None;
            }
            let address = Url::parse(&CefString::from(&request.url()).to_string()).ok()?;
            let profile = self.profile.lock().ok()?;

            let mut policy = SECURITY_POLICY;
            let article = if address.host_str() == Some("reader") {
                profile.reader_articles.get(&parameter(&address, "id"))
            } else {
                None
            };
            let (status, html) = if let Some(article) = article {
                use scterra::page_tools::reader::{READER_CSP, ReaderStyle};
                policy = READER_CSP;
                (200, article.render(ReaderStyle::default()))
            } else if let Some(page) = framed(&address, &profile.data, profile.is_private()) {
                policy = framed_policy();
                (200, page)
            } else {
                render(&address, &profile.data, profile.is_private())
            };
            Some(HtmlResource::new(html.into_bytes().into(), Arc::default(), status, policy))
        }
    }
}

wrap_resource_handler! {
    struct HtmlResource {
        bytes: Arc<[u8]>,
        offset: Arc<Mutex<usize>>,
        status: i32,
        policy: &'static str,
    }

    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle: Option<&mut i32>,
            _callback: Option<&mut Callback>,
        ) -> i32 {
            if let Some(handle) = handle {
                *handle = 1;
            }
            1
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            length: Option<&mut i64>,
            _redirect: Option<&mut CefString>,
        ) {
            if let Some(response) = response {
                response.set_status(self.status);
                response.set_mime_type(Some(&CefString::from("text/html")));
                response.set_charset(Some(&CefString::from("utf-8")));
                for (name, value) in [
                    ("Content-Security-Policy", self.policy),
                    ("Cache-Control", "no-store"),
                    ("Referrer-Policy", "no-referrer"),
                    ("X-Content-Type-Options", "nosniff"),
                ] {
                    response.set_header_by_name(Some(&CefString::from(name)), Some(&CefString::from(value)), 1);
                }
            }
            if let Some(length) = length {
                *length = self.bytes.len() as i64;
            }
        }

        fn read(
            &self,
            output: *mut u8,
            capacity: i32,
            count: Option<&mut i32>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> i32 {
            let (Some(count), Ok(mut offset)) = (count, self.offset.lock()) else {
                return 0;
            };
            *count = 0;
            if output.is_null() || capacity <= 0 || *offset == self.bytes.len() {
                return 0;
            }
            let length = (capacity as usize).min(self.bytes.len() - *offset);
            // CEF supplies a writable buffer of at least capacity bytes for this call.
            unsafe { std::ptr::copy_nonoverlapping(self.bytes.as_ptr().add(*offset), output, length) };
            *offset += length;
            *count = length as i32;
            1
        }
    }
}

pub fn parameter(url: &Url, name: &str) -> String {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

pub fn make_url(base: &str, params: &[(&str, &str)]) -> String {
    let mut url = Url::parse(base).expect("internal page URL");
    url.query_pairs_mut().extend_pairs(params);
    url.into()
}

pub fn escape(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(character),
        }
    }
    output
}

pub fn clock_text() -> (String, String) {
    let now = jiff::Zoned::now();
    (
        now.strftime("%-I:%M %p").to_string(),
        now.strftime("%A, %B %-d").to_string(),
    )
}

fn newtab_shortcuts(data: &Data) -> String {
    let mut visits = data.history.iter().collect::<Vec<_>>();
    visits.sort_by_key(|visit| std::cmp::Reverse((visit.count, visit.last_ms)));
    let mut hosts = std::collections::HashSet::new();
    let mut shortcuts = String::new();
    for visit in visits {
        let Ok(url) = Url::parse(&visit.url) else {
            continue;
        };
        let Some(host) = url.host_str() else { continue };
        if !is_web(&visit.url) || !hosts.insert(host.to_owned()) {
            continue;
        }
        let label = if visit.title.is_empty() {
            host
        } else {
            &visit.title
        };
        let initials = label
            .chars()
            .next()
            .map_or_else(String::new, |first| first.to_uppercase().to_string());
        let _ = write!(
            shortcuts,
            "<a href=\"{}\" title=\"{}\"><span aria-hidden=\"true\">{}</span><small>{}</small></a>",
            escape(&visit.url),
            escape(label),
            escape(&initials),
            escape(label)
        );
        if hosts.len() >= 12 {
            break;
        }
    }
    if shortcuts.is_empty() {
        String::new()
    } else {
        format!(
            "<section aria-label=\"Shortcuts\" class=\"top-sites\"><h2>Shortcuts</h2><div>{shortcuts}</div></section>"
        )
    }
}

/// A page drawn as the original drew it, in its frame. `None` for pages still drawn the old way.
fn framed(url: &Url, data: &Data, private: bool) -> Option<String> {
    use scterra::internal_pages::{Look, downloads, framed_page, history, page_info};
    let section = url.host_str().filter(|section| FRAMED.contains(section))?;
    let page = page_info(section)?;
    let look = Look {
        theme: data.settings.theme.forced_name(),
        accent: None,
    };
    let content = match section {
        "history" => history::render(
            &data.history,
            &parameter(url, "q"),
            &jiff::tz::TimeZone::system(),
        ),
        "downloads" => downloads::render(
            &data.downloads,
            parameter(url, "rename").parse().ok(),
            &parameter(url, "error"),
        ),
        "archive" => super::tab_utility_actions::archive_page(url, data, private),
        "bookmarks" => super::bookmark_actions::render(url, data, private),
        "settings" => settings_page(url, data, private),
        "reading" => super::reading_page::render(
            data.library.reading.items(private),
            super::reading_page::ReadingFilter::from_view(url).unwrap_or_default(),
            super::reading_page::quick_minutes(url),
            &jiff::tz::TimeZone::system(),
        ),
        _ => return None,
    };
    Some(framed_page(page, look, None, &content, ""))
}

/// sc://settings, with the browsers found to import from and what an import or a clear just did.
fn settings_page(url: &Url, data: &Data, private: bool) -> String {
    use scterra::internal_pages::settings::{ALREADY_LISTED, NOT_AN_ADDRESS, SettingsView, render};
    // What was typed comes back with why it wasn't kept, as the original kept it in the box.
    let draft = parameter(url, "draft");
    let startup_problem = match parameter(url, "problem").as_str() {
        "startup-address" => Some(NOT_AN_ADDRESS),
        "startup-listed" => Some(ALREADY_LISTED),
        _ => None,
    };
    let css_site = scterra::site_tweaks::typed_site(&parameter(url, "css-site"));
    let error = parameter(url, "shortcut-error");
    let warning = if error.is_empty() {
        String::new()
    } else {
        format!("<p role=\"alert\">{}</p>", escape(&error))
    };
    warning
        + &render(&SettingsView {
            settings: &data.settings,
            imports: (!private).then(|| super::bookmark_actions::import_sources(url)),
            cleared: parameter(url, "cleared") == "1",
            version: env!("CARGO_PKG_VERSION"),
            engine: ENGINE,
            home_draft: (parameter(url, "problem") == "home-page").then_some(draft.as_str()),
            startup_problem: startup_problem.map(|problem| (problem, draft.as_str())),
            css_site: css_site.as_deref(),
            css_draft: (parameter(url, "problem") == "css-site").then_some(draft.as_str()),
            bound_keys: &[],
        })
}

const SHELL_CSS: &str = "html, body { height: 100%; margin: 0; }
body {
  display: grid;
  place-items: center;
  background: var(--sc-surface);
  color: var(--sc-text);
  font: var(--sc-weight-regular) var(--sc-text-sm) / var(--sc-leading-normal) var(--sc-font-sans);
  -webkit-font-smoothing: antialiased;
}
main, .missing-page { display: grid; gap: calc(var(--sc-space) * 3); justify-items: center; translate: 0 -8vh; }
h1 {
  margin: 0;
  font-size: var(--sc-text-xl);
  font-weight: var(--sc-weight-medium);
  letter-spacing: -0.02em;
  line-height: var(--sc-leading-tight);
}
p { margin: 0; color: var(--sc-text-muted); }";

const ERROR_CSS: &str = "main { max-width: 480px; padding: 0 calc(var(--sc-space) * 6); text-align: center; }
h1 { font-size: var(--sc-text-lg); }
#url { overflow-wrap: anywhere; color: var(--sc-text-faint); font-size: var(--sc-text-xs); }
#code { color: var(--sc-text-faint); font-family: var(--sc-font-mono); font-size: var(--sc-text-2xs); }
#code:empty { display: none; }
.actions { display: flex; flex-wrap: wrap; gap: calc(var(--sc-space) * 2); justify-content: center; }
.actions a {
  display: inline-flex;
  align-items: center;
  height: calc(var(--sc-space) * 8);
  padding: 0 calc(var(--sc-space) * 3);
  border: 1px solid transparent;
  border-radius: var(--sc-radius-md);
  background: var(--sc-text);
  color: var(--sc-surface);
  font: inherit;
  font-weight: var(--sc-weight-medium);
  text-decoration: none;
}
.actions a:hover { opacity: 0.85; }
.actions a.secondary { background: var(--sc-surface); border-color: var(--sc-border); color: var(--sc-text); }
.actions a.secondary:hover { opacity: 1; background: var(--sc-surface-hover); }";

fn shell_page(title: &str, extra_css: &str, body: &str) -> String {
    let css = styles();
    let title = escape(title);
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>{css}{SHELL_CSS}\n{extra_css}</style></head><body>{body}</body></html>"
    )
}

fn missing_shell(reason: scterra::missing_page::MissingReason<'_>) -> String {
    let missing = scterra::missing_page::render_missing_page(reason);
    shell_page(missing.title, missing.css, &missing.fragment)
}

fn error_page(url: &Url) -> String {
    let failed_address = parameter(url, "url");
    let raw_reason = parameter(url, "reason");
    let (reason_text, code) = scterra::navigation::describe_load_error(&raw_reason);
    let fallback = parameter(url, "http");
    let mut actions = String::new();
    if is_web(&failed_address) {
        let _ = write!(
            actions,
            "<a id=\"retry\" href=\"{}\">Try again</a>",
            escape(&failed_address)
        );
    }
    if Url::parse(&fallback).is_ok_and(|target| target.scheme() == "http") {
        let continue_url = make_url("sc://error/change", &[("continue", &fallback)]);
        let _ = write!(
            actions,
            "<a id=\"http\" class=\"secondary\" href=\"{}\">Continue without HTTPS</a>",
            escape(&continue_url)
        );
    }
    let body = format!(
        "<main><h1>This page didn't load</h1><p id=\"reason\">{}</p><p id=\"url\">{}</p><div class=\"actions\">{actions}</div><p id=\"code\">{}</p></main>",
        escape(reason_text),
        escape(&failed_address),
        escape(code.unwrap_or_default()),
    );
    shell_page("This page didn't load", ERROR_CSS, &body)
}

fn render(url: &Url, data: &Data, private: bool) -> (i32, String) {
    let section = url.host_str().unwrap_or_default();
    if section == "blocked" {
        let view = scterra::blocked_page_view::blocked_page_view(
            &parameter(url, "url"),
            Some("You chose to block this site."),
            &parameter(url, "reason"),
            None,
        );
        return (
            200,
            shell_page(
                view.title,
                ERROR_CSS,
                &format!(
                    "<main><h1>{}</h1><p>{}</p><p>{}</p></main>",
                    view.heading_html, view.host_html, view.reason_html
                ),
            ),
        );
    }
    if section == "error" {
        return (200, error_page(url));
    }
    if section == "reader" {
        return (
            404,
            missing_shell(scterra::missing_page::MissingReason::ExpiredReader),
        );
    }
    let (title, content) = match section {
        "newtab" => {
            let intro = if private {
                "<p>This window is private. When it closes, its history, cookies and site data are deleted. Downloads stay, and websites and your network can still see what you do.</p>"
            } else {
                ""
            };
            let (time, date) = clock_text();
            let clock = format!(
                "<div role=\"timer\" aria-label=\"Clock\" class=\"clock\"><div id=\"clock-time\">{time}</div><div id=\"clock-date\">{date}</div></div>"
            );
            let search = "<form class=\"newtab-search\" action=\"sc://newtab/search\" method=\"get\"><input aria-label=\"Search or enter an address\" placeholder=\"Search or enter an address\" name=\"q\" required></form>";
            let shortcuts = if private {
                String::new()
            } else {
                newtab_shortcuts(data)
            };
            (
                if private {
                    "Private browsing"
                } else {
                    "New tab"
                },
                format!("{intro}{clock}{search}{shortcuts}"),
            )
        }
        "qr" => ("QR code for this page", super::qr_actions::content(url)),
        "reports" => {
            let entries = data
                .reporter
                .list()
                .iter()
                .map(|entry| {
                    format!(
                        "<li><strong>{:?}</strong> · {}<p>{}</p><pre>{}</pre></li>",
                        entry.kind,
                        entry.at,
                        escape(&entry.reason),
                        escape(entry.stack.as_deref().unwrap_or(""))
                    )
                })
                .collect::<String>();
            (
                "Local crash log",
                format!(
                    "<p>Stored on this device. Nothing is sent unless the matching sharing setting is enabled.</p><ul>{entries}</ul>{}",
                    "<a href=\"sc://reports/change?clear=1\" accesskey=\"c\">Clear crash log</a>"
                ),
            )
        }
        "permissions" => ("Site permissions", super::permission_actions::render(data)),
        "site-appearance" => (
            "Site appearance",
            super::site_appearance::render(url, &data.settings.site_appearance),
        ),
        _ => {
            return (
                404,
                missing_shell(scterra::missing_page::MissingReason::Address(url.as_str())),
            );
        }
    };
    let nav = [
        ("settings", "Settings"),
        ("history", "History"),
        ("bookmarks", "Bookmarks"),
        ("reading", "Reading list"),
        ("downloads", "Downloads"),
        ("archive", "Archived tabs"),
    ]
    .into_iter()
    .map(|(page, title)| {
        let current = if page == section {
            " aria-current=\"page\""
        } else {
            ""
        };
        format!("<a href=\"sc://{page}/\"{current}>{title}</a>")
    })
    .collect::<String>();
    let nav = if matches!(section, "newtab" | "qr") {
        String::new()
    } else {
        format!("<nav aria-label=\"Browser pages\">{nav}</nav>")
    };
    let css = styles();
    let page_css = include_str!("pages.css");
    let title = escape(title);
    let heading = if section == "newtab" && !private {
        String::new()
    } else {
        format!("<h1>{title}</h1>")
    };
    (
        200,
        format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>{css}{page_css}</style></head><body data-page=\"{}\">{nav}<main><div class=\"page\">{heading}{content}</div></main></body></html>",
            escape(section),
        ),
    )
}

pub fn styles() -> &'static str {
    static STYLES: OnceLock<String> = OnceLock::new();
    STYLES.get_or_init(|| {
        let design_tokens = include_str!("../../assets/tokens.css");
        // Fontsource 5.3.0's default Geist and Geist Mono imports contain these
        // normal-weight subsets. Embed them for offline internal pages.
        let subsets: &[(&str, &str, &[u8])] = &[
            ("Geist Variable", "U+0460-052F,U+1C80-1C8A,U+20B4,U+2DE0-2DFF,U+A640-A69F,U+FE2E-FE2F", include_bytes!("../../assets/fonts/geist-cyrillic-ext-wght-normal.woff2").as_slice()),
            ("Geist Variable", "U+0301,U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116", include_bytes!("../../assets/fonts/geist-cyrillic-wght-normal.woff2").as_slice()),
            ("Geist Variable", "U+0102-0103,U+0110-0111,U+0128-0129,U+0168-0169,U+01A0-01A1,U+01AF-01B0,U+0300-0301,U+0303-0304,U+0308-0309,U+0323,U+0329,U+1EA0-1EF9,U+20AB", include_bytes!("../../assets/fonts/geist-vietnamese-wght-normal.woff2").as_slice()),
            ("Geist Variable", "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+0304,U+0308,U+0329,U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF", include_bytes!("../../assets/fonts/geist-latin-ext-wght-normal.woff2").as_slice()),
            ("Geist Variable", "U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD", include_bytes!("../../assets/geist-latin.woff2").as_slice()),
            ("Geist Mono Variable", "U+0460-052F,U+1C80-1C8A,U+20B4,U+2DE0-2DFF,U+A640-A69F,U+FE2E-FE2F", include_bytes!("../../assets/fonts/geist-mono-cyrillic-ext-wght-normal.woff2").as_slice()),
            ("Geist Mono Variable", "U+0301,U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116", include_bytes!("../../assets/fonts/geist-mono-cyrillic-wght-normal.woff2").as_slice()),
            ("Geist Mono Variable", "U+2000-2001,U+2004-2008,U+200A,U+23B8-23BD,U+2500-259F", include_bytes!("../../assets/fonts/geist-mono-symbols2-wght-normal.woff2").as_slice()),
            ("Geist Mono Variable", "U+0102-0103,U+0110-0111,U+0128-0129,U+0168-0169,U+01A0-01A1,U+01AF-01B0,U+0300-0301,U+0303-0304,U+0308-0309,U+0323,U+0329,U+1EA0-1EF9,U+20AB", include_bytes!("../../assets/fonts/geist-mono-vietnamese-wght-normal.woff2").as_slice()),
            ("Geist Mono Variable", "U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+0304,U+0308,U+0329,U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF", include_bytes!("../../assets/fonts/geist-mono-latin-ext-wght-normal.woff2").as_slice()),
            ("Geist Mono Variable", "U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD", include_bytes!("../../assets/fonts/geist-mono-latin-wght-normal.woff2").as_slice()),
        ];
        let mut css = String::new();
        for (family, ranges, bytes) in subsets {
            let font = base64::engine::general_purpose::STANDARD.encode(bytes);
            css.push_str(&format!("@font-face{{font-family:'{family}';src:url(data:font/woff2;base64,{font}) format('woff2');font-style:normal;font-weight:100 900;font-display:swap;unicode-range:{ranges}}}\n"));
        }
        for line in design_tokens.lines().filter(|line| !line.trim_start().starts_with("@import ")) {
            css.push_str(line);
            css.push('\n');
        }
        css
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use scterra::profile::Bookmark;

    #[test]
    fn token_fonts_are_embedded_with_original_script_subsets() {
        let css = styles();
        assert_eq!(css.matches("@font-face{").count(), 11);
        assert_eq!(css.matches("font-family:'Geist Variable'").count(), 5);
        assert_eq!(css.matches("font-family:'Geist Mono Variable'").count(), 6);
        assert_eq!(css.matches("src:url(data:font/woff2;base64,").count(), 11);
        assert!(css.contains("unicode-range:U+0460-052F"));
        assert!(css.contains("unicode-range:U+0000-00FF"));
        assert!(css.contains("--sc-font-mono: 'Geist Mono Variable'"));
        assert!(!css.contains("@import '@fontsource-variable"));
    }

    #[test]
    fn internal_pages_escape_titles_and_reject_unsafe_links() {
        let data = Data {
            bookmarks: vec![
                Bookmark {
                    url: "https://example.com/?q=a&b=2".into(),
                    title: "<img src=x onerror=alert(1)>".into(),
                },
                Bookmark {
                    url: "javascript:alert(1)".into(),
                    title: "Unsafe".into(),
                },
            ],
            ..Data::default()
        };
        let html = framed(&Url::parse("sc://bookmarks/").unwrap(), &data, false).unwrap();
        assert!(html.contains("&lt;img"));
        assert!(html.contains("?q=a&amp;b=2"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("javascript:"));
    }

    #[test]
    fn blocked_explanation_escapes_untrusted_address_and_reason_without_bypass_links() {
        let address = scterra::privacy::blocker::blocked_page_url(
            "https://blocked.test/?q=<img>",
            "<script>unsafe</script>",
        );
        let (status, html) = render(&Url::parse(&address).unwrap(), &Data::default(), false);
        assert_eq!(status, 200);
        assert!(html.contains("<title>Site blocked</title>"));
        assert!(html.contains("blocked.test"));
        assert!(html.contains("&lt;script&gt;unsafe&lt;/script&gt;"));
        assert!(!html.contains("<script>unsafe"));
        assert!(!html.contains("href=\"https://blocked.test"));
    }

    #[test]
    fn error_and_missing_pages_match_original_copy_and_status_codes() {
        let data = Data::default();
        let error_url = Url::parse(
            "sc://error/?url=https%3A%2F%2Fbad.example%2F&reason=net%3A%3AERR_CONNECTION_REFUSED&http=http%3A%2F%2Fbad.example%2F",
        )
        .unwrap();
        let (status, html) = render(&error_url, &data, false);
        assert_eq!(status, 200);
        assert!(html.contains("<h1>This page didn't load</h1>"));
        let expected_reason =
            "<p id=\"reason\">The site refused to connect. It may be down for now.</p>";
        assert!(html.contains(expected_reason));
        assert!(html.contains("<p id=\"code\">ERR_CONNECTION_REFUSED</p>"));
        assert!(html.contains("<p id=\"url\">https://bad.example/</p>"));
        assert!(html.contains("id=\"retry\" href=\"https://bad.example/\""));
        assert!(html.contains(">Continue without HTTPS</a>"));

        let untrusted = Url::parse(
            "sc://error/?url=javascript%3Aalert(1)&reason=%3Cscript%3Ex%3C%2Fscript%3E&http=https%3A%2F%2Fbad.example%2F",
        )
        .unwrap();
        let (status, html) = render(&untrusted, &data, false);
        assert_eq!(status, 200);
        assert!(html.contains("<p id=\"reason\">&lt;script&gt;x&lt;/script&gt;</p>"));
        assert!(html.contains("<p id=\"code\"></p>"));
        assert!(!html.contains("id=\"retry\""));
        assert!(!html.contains("id=\"http\""));

        let expired_reader = Url::parse("sc://reader/?id=missing").unwrap();
        let (status, html) = render(&expired_reader, &data, false);
        assert_eq!(status, 404);
        assert!(html.contains("<h1>This article has gone</h1>"));
        assert!(html.contains("Reader view keeps an article only while its tab is open."));

        let unknown = Url::parse("sc://extensions/").unwrap();
        let (status, html) = render(&unknown, &data, false);
        assert_eq!(status, 404);
        assert!(html.contains("<h1>There’s no page here</h1>"));
        assert!(html.contains("<p id=\"address\">sc://extensions</p>"));
    }
}
