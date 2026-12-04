use std::{
    fmt::Write,
    sync::{Arc, Mutex, OnceLock},
};

use base64::Engine;
use cef::*;
use scterra::{
    native_theme::Theme,
    navigation::{NEW_TAB, SEARCH_ENGINES, is_web},
    profile::{Data, DownloadStatus, Profile},
};
use url::Url;

pub const SCHEME: &str = "sc";
const SECURITY_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; font-src data:; form-action sc:; base-uri 'none'; frame-ancestors 'none'";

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

fn link(url: &str, label: &str) -> String {
    format!("<a href=\"{}\">{}</a>", escape(url), escape(label))
}

fn search_box(action: &str, placeholder: &str, value: &str) -> String {
    format!(
        "<form action=\"{}\" method=\"get\"><input aria-label=\"{}\" placeholder=\"{}\" name=\"q\" value=\"{}\" required><button>Search</button></form>",
        escape(action),
        escape(placeholder),
        escape(placeholder),
        escape(value)
    )
}

fn matching(url: &str, title: &str, query: &str) -> bool {
    url.to_lowercase().contains(query) || title.to_lowercase().contains(query)
}

fn page_rows(items: impl Iterator<Item = (String, String, String)>, empty: &str) -> String {
    let mut output = String::new();
    for (address, title, remove) in items {
        if !is_web(&address) {
            continue;
        }
        let title = if title.trim().is_empty() {
            &address
        } else {
            &title
        };
        let _ = write!(
            output,
            "<li><div>{}<small>{}</small></div>{}</li>",
            link(&address, title),
            escape(&address),
            link(&remove, "Remove")
        );
    }
    if output.is_empty() {
        format!("<p>{}</p>", escape(empty))
    } else {
        format!("<ul>{output}</ul>")
    }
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

fn render(url: &Url, data: &Data, private: bool) -> (i32, String) {
    let section = url.host_str().unwrap_or_default();
    let query = parameter(url, "q");
    let needle = query.trim().to_lowercase();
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
        "history" => {
            let controls = if parameter(url, "confirm") == "clear" {
                format!(
                    "<p>Remove all recorded visits? {} {}</p>",
                    link("sc://history/change?clear=1", "Clear all history"),
                    link("sc://history/", "Cancel")
                )
            } else if data.history.is_empty() {
                String::new()
            } else {
                link("sc://history/?confirm=clear", "Clear history")
            };
            let rows = page_rows(
                data.history
                    .iter()
                    .filter(|entry| matching(&entry.url, &entry.title, &needle))
                    .take(250)
                    .map(|entry| {
                        let remove = make_url("sc://history/change", &[("remove", &entry.url)]);
                        (entry.url.clone(), entry.title.clone(), remove)
                    }),
                "No matching visits.",
            );
            (
                "History",
                format!(
                    "{}{}{}",
                    search_box("sc://history/", "Search history", &query),
                    controls,
                    rows
                ),
            )
        }
        "qr" => ("QR code for this page", super::qr_actions::content(url)),
        "reading" => {
            let filter = super::reading_page::ReadingFilter::from_view(url).unwrap_or_default();
            (
                "Reading list",
                super::reading_page::render(data.library.reading.items(private), filter),
            )
        }
        "bookmarks" => (
            "Bookmarks",
            super::bookmark_actions::render(url, data, private),
        ),
        "archive" => (
            "Archived tabs",
            super::tab_utility_actions::archive_page(url, data, private),
        ),
        "downloads" => {
            let mut rows = String::new();
            for download in data.downloads.iter().rev().take(250) {
                use scterra::download_text::{DownloadState, DownloadText, download_line};
                let state = match download.status {
                    DownloadStatus::Running => DownloadState::Progressing,
                    DownloadStatus::Paused => DownloadState::Paused,
                    DownloadStatus::Complete => DownloadState::Completed,
                    DownloadStatus::Cancelled => DownloadState::Cancelled,
                    DownloadStatus::Interrupted => DownloadState::Interrupted,
                };
                let status = download_line(DownloadText {
                    state,
                    received_bytes: download.received as f64,
                    total_bytes: download.total.unwrap_or_default() as f64,
                    speed: download.speed.map(|speed| speed as f64),
                });
                let actions: &[(&str, &str)] = match download.status {
                    DownloadStatus::Running => &[("pause", "Pause"), ("cancel", "Cancel")],
                    DownloadStatus::Paused => &[("resume", "Resume"), ("cancel", "Cancel")],
                    DownloadStatus::Complete => {
                        &[("folder", "Show in folder"), ("remove", "Remove")]
                    }
                    _ => &[("remove", "Remove")],
                };
                let id = download.id.to_string();
                let controls = actions
                    .iter()
                    .map(|(action, label)| {
                        link(
                            &make_url("sc://downloads/change", &[("id", &id), ("action", action)]),
                            label,
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                let _ = write!(
                    rows,
                    "<li><div><strong>{}</strong><small>{}</small><small>{}</small></div><span>{controls}</span></li>",
                    escape(&download.name),
                    escape(&download.path),
                    escape(&status)
                );
            }
            let body = if rows.is_empty() {
                "<p>Downloads will appear here.</p>".to_owned()
            } else {
                format!("<ul>{rows}</ul>")
            };
            ("Downloads", body)
        }
        "settings" => {
            let mut choices = String::new();
            for (name, template) in SEARCH_ENGINES {
                let option = if data.settings.search_template == template {
                    format!("<strong>{}</strong>", escape(name))
                } else {
                    link(&make_url("sc://settings/change", &[("search", name)]), name)
                };
                choices.push_str(&option);
            }
            let mut themes = String::new();
            for (name, theme, key) in [
                ("System", Theme::System, "system"),
                ("Light", Theme::Light, "light"),
                ("Dark", Theme::Dark, "dark"),
            ] {
                let option = if data.settings.theme == theme {
                    format!("<strong>{name}</strong>")
                } else {
                    link(&make_url("sc://settings/change", &[("theme", key)]), name)
                };
                themes.push_str(&option);
            }
            let mut preferences = String::new();
            for (label, key, enabled) in [
                (
                    "Vertical tabs",
                    "vertical-tabs",
                    data.settings.vertical_tabs,
                ),
                (
                    "Complete addresses as you type",
                    "address-autofill",
                    data.settings.address_autofill,
                ),
                (
                    "Upgrade to HTTPS when possible",
                    "https-only",
                    data.settings.privacy.https_only,
                ),
                (
                    "Send Global Privacy Control",
                    "privacy-signal",
                    data.settings.global_privacy_control,
                ),
                (
                    "Bookmarks bar",
                    "bookmarks-bar",
                    data.settings.bookmarks_bar,
                ),
                (
                    "Restore previous session",
                    "restore-session",
                    data.settings.restore_session,
                ),
                (
                    "Share scrubbed crash reports (off by default)",
                    "crash-reports",
                    data.settings.crash_reports,
                ),
                (
                    "Share daily usage statistics (off by default)",
                    "usage-stats",
                    data.settings.usage_stats,
                ),
                (
                    "Remove tracking parameters when entering an address",
                    "strip-tracking",
                    data.settings.strip_tracking,
                ),
            ] {
                let text = if enabled { "On" } else { "Off" };
                let action = link(
                    &make_url("sc://settings/change", &[("toggle", key)]),
                    if enabled { "Turn off" } else { "Turn on" },
                );
                let _ = write!(
                    preferences,
                    "<li><div><strong>{label}</strong><small>{text}</small></div>{action}</li>"
                );
            }
            (
                "Settings",
                format!(
                    "<h2>Theme</h2><div class=\"shortcuts\">{themes}</div><h2>Search engine</h2><div class=\"shortcuts\">{choices}</div><h2>Browsing</h2><ul>{preferences}</ul><div class=\"shortcuts\">{}{}</div>{}",
                    link(super::clear_data::PAGE, "Clear browsing data"),
                    link(super::site_appearance::PAGE, "Site appearance")
                        + &link("sc://reports/", "Local crash log"),
                    if private {
                        String::new()
                    } else {
                        super::bookmark_actions::render_import(url)
                    }
                ),
            )
        }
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
        "site-appearance" => (
            "Site appearance",
            super::site_appearance::render(url, &data.settings.site_appearance),
        ),
        "clear-data" => {
            use scterra::clear_data::{CLEAR_KINDS, CLEAR_RANGES, ClearKind};
            let ranges = CLEAR_RANGES
                .iter()
                .map(|range| {
                    format!(
                        "<option value=\"{}\">{}</option>",
                        range.id(),
                        range.label()
                    )
                })
                .collect::<String>();
            let kinds = CLEAR_KINDS.iter().map(|kind| {
                let (label, hint, checked) = match kind {
                    ClearKind::Cookies => ("Cookies", "Clears cookies from all time.", ""),
                    ClearKind::History | ClearKind::Cache => (kind.label(), kind.hint(), " checked"),
                    ClearKind::Downloads => (kind.label(), kind.hint(), ""),
                };
                format!(r#"<label><input type="checkbox" name="{}" value="1"{checked}> {label}<small>{hint}</small></label>"#, kind.id())
            }).collect::<String>();
            (
                "Clear browsing data",
                format!(
                    r#"<form action="sc://clear-data/change" method="get" class="clear-data">
                        <label>Time range <select name="range">{ranges}</select></label>
                        {kinds}
                        <button type="submit">Clear data</button>
                    </form>"#
                ),
            )
        }
        "reader" => {
            let original = parameter(url, "url");
            let reopen = if is_web(&original) {
                link(&original, "Open the original page")
            } else {
                String::new()
            };
            ("This article has gone", reopen)
        }
        "error" => {
            let failed_address = parameter(url, "url");
            let fallback = parameter(url, "http");
            let insecure = if is_web(&fallback) {
                link(
                    &make_url("sc://error/change", &[("continue", &fallback)]),
                    "Continue with HTTP",
                )
            } else {
                String::new()
            };
            let retry = if is_web(&failed_address) {
                link(&failed_address, "Try again")
            } else {
                String::new()
            };
            (
                "This page could not load",
                format!(
                    "<p>{}</p><p>{}</p><div class=\"shortcuts\">{}{}{}</div>",
                    escape(&failed_address),
                    escape(&parameter(url, "reason")),
                    retry,
                    insecure,
                    link(NEW_TAB, "New tab")
                ),
            )
        }
        _ => (
            "Page unavailable",
            format!(
                "<p>{}</p>{}",
                escape(url.as_str()),
                link(NEW_TAB, "New tab")
            ),
        ),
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
    let nav = if matches!(section, "newtab" | "error" | "qr") {
        String::new()
    } else {
        format!("<nav aria-label=\"Browser pages\">{nav}</nav>")
    };
    let css = styles();
    let page_css = include_str!("pages.css");
    let status = if title == "Page unavailable" {
        404
    } else {
        200
    };
    let title = escape(title);
    let heading = if section == "newtab" && !private {
        String::new()
    } else {
        format!("<h1>{title}</h1>")
    };
    (
        status,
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
        let (_, html) = render(&Url::parse("sc://bookmarks/").unwrap(), &data, false);
        assert!(html.contains("&lt;img"));
        assert!(html.contains("?q=a&amp;b=2"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("javascript:"));
    }
}
