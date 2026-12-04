use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::native_theme::Theme as BrowserTheme;

macro_rules! choices {
    (
        $type:ident,
        $constant:ident,
        $default:ident,
        $($variant:ident : $wire:literal => $label:literal),+ $(,)?
    ) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $type {
            $($variant),+
        }

        impl Default for $type {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $type {
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire),+
                }
            }

            pub fn parse(value: &str) -> Option<Self> {
                match value {
                    $($wire => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        pub const $constant: &[($type, &str)] = &[$(($type::$variant, $label)),+];
    };
}

choices!(
    Font,
    FONT_CHOICES,
    Sans,
    Sans: "sans" => "Sans",
    Serif: "serif" => "Serif",
);
choices!(
    Size,
    SIZE_CHOICES,
    Medium,
    Small: "small" => "Small",
    Medium: "medium" => "Medium",
    Large: "large" => "Large",
    Larger: "larger" => "Larger",
);
choices!(
    Width,
    WIDTH_CHOICES,
    Medium,
    Narrow: "narrow" => "Narrow",
    Medium: "medium" => "Medium",
    Wide: "wide" => "Wide",
);
choices!(
    Theme,
    THEME_CHOICES,
    Auto,
    Auto: "auto" => "Auto",
    Light: "light" => "Light",
    Sepia: "sepia" => "Sepia",
    Dark: "dark" => "Dark",
);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReaderStyle {
    pub font: Font,
    pub size: Size,
    pub width: Width,
    pub theme: Theme,
}

pub const READER_CSP: &str = "default-src 'none'; img-src https: data:; style-src 'unsafe-inline'; font-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
pub const READER_CHANGE_URL: &str = "sc://reader/change";

const LIGHT_VARS: &str = "--reader-paper: #fcfcfa; --reader-ink: #1a1917; --reader-subtle: #5f5c56; --reader-line: #dfdcd4; --reader-box: #f2efe8; --reader-link: #14589c; --reader-pill-bg: #1a1917; --reader-pill-ink: #fcfcfa; color-scheme: light;";
const SEPIA_VARS: &str = "--reader-paper: #f4ebd9; --reader-ink: #33271b; --reader-subtle: #6a5641; --reader-line: #d4c3a3; --reader-box: #eadec5; --reader-link: #824b1c; --reader-pill-bg: #33271b; --reader-pill-ink: #f4ebd9; color-scheme: light;";
const DARK_VARS: &str = "--reader-paper: #17181b; --reader-ink: #e9e8e4; --reader-subtle: #a2a099; --reader-line: #32353c; --reader-box: #22242a; --reader-link: #84bef7; --reader-pill-bg: #e9e8e4; --reader-pill-ink: #17181b; color-scheme: dark;";

const BASE_READER_CSS: &str = r#"
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; }
body {
  background: var(--reader-paper);
  color: var(--reader-ink);
  font-family: var(--reader-ui-font);
  -webkit-font-smoothing: antialiased;
}
.reader-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--reader-line);
  font: 12px/1.3 var(--reader-ui-font);
}
.reader-group {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--reader-line);
  border-radius: 999px;
  background: var(--reader-box);
}
.reader-group-label {
  width: 38px;
  padding: 0;
  color: var(--reader-subtle);
  font-size: 11px;
  text-align: center;
  user-select: none;
}
.reader-option {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 48px;
  padding: 4px 0;
  border-radius: 999px;
  color: var(--reader-ink);
  font-size: 12px;
  font-weight: 500;
  text-decoration: none;
}
a.reader-option:hover {
  background: var(--reader-paper);
}
a.reader-option:focus-visible,
a.reader-reset:focus-visible {
  outline: 2px solid var(--reader-link);
  outline-offset: 1px;
}
span.reader-option[aria-current="true"] {
  background: var(--reader-pill-bg);
  color: var(--reader-pill-ink);
}
a.reader-reset {
  display: inline-flex;
  align-items: center;
  padding: 5px 11px;
  border: 1px solid var(--reader-line);
  border-radius: 999px;
  color: var(--reader-subtle);
  text-decoration: none;
}
a.reader-reset:hover {
  color: var(--reader-ink);
  background: var(--reader-box);
}
main {
  max-width: var(--reader-measure);
  margin: 0 auto;
  padding: 42px 24px 72px;
  font-family: var(--reader-body-font);
  font-size: var(--reader-font-size);
  line-height: 1.72;
  overflow-wrap: anywhere;
}
main > h1:first-child {
  margin: 0 0 10px;
  font-family: var(--reader-ui-font);
  font-size: 1.65em;
  line-height: 1.22;
  letter-spacing: -0.02em;
}
h1, h2, h3, h4 {
  line-height: 1.25;
}
p {
  margin: 0 0 1.05em;
}
.reader-meta {
  margin: 0 0 30px;
  color: var(--reader-subtle);
  font-family: var(--reader-ui-font);
  font-size: 14px;
}
a {
  color: var(--reader-link);
}
img, video {
  max-width: 100%;
  height: auto;
  border-radius: 8px;
}
pre {
  overflow-x: auto;
  padding: 14px;
  border: 1px solid var(--reader-line);
  border-radius: 8px;
  background: var(--reader-box);
  font-size: 0.88em;
}
blockquote {
  margin: 0 0 1.05em;
  padding-left: 16px;
  border-left: 3px solid var(--reader-line);
  color: var(--reader-subtle);
}
@media print {
  .reader-bar { display: none; }
  main { padding-top: 0; }
}
"#;

impl ReaderStyle {
    pub const fn font_size_px(self) -> u16 {
        match self.size {
            Size::Small => 16,
            Size::Medium => 19,
            Size::Large => 22,
            Size::Larger => 25,
        }
    }

    pub const fn measure_px(self) -> u16 {
        match self.width {
            Width::Narrow => 560,
            Width::Medium => 680,
            Width::Wide => 820,
        }
    }

    pub fn css(self) -> String {
        self.stylesheet(BrowserTheme::System)
    }

    pub fn stylesheet(self, browser_theme: BrowserTheme) -> String {
        let ui_font = "system-ui, -apple-system, \"Segoe UI\", Ubuntu, Cantarell, sans-serif";
        let body_font = match self.font {
            Font::Sans => "var(--reader-ui-font)",
            Font::Serif => {
                "Charter, \"Bitstream Charter\", \"Sitka Text\", Cambria, Georgia, \"Times New Roman\", serif"
            }
        };
        let size = self.font_size_px();
        let measure = self.measure_px();
        let palette = match (self.theme, browser_theme) {
            (Theme::Light, _) | (Theme::Auto, BrowserTheme::Light) => {
                format!(":root {{ {LIGHT_VARS} }}\n")
            }
            (Theme::Sepia, _) => format!(":root {{ {SEPIA_VARS} }}\n"),
            (Theme::Dark, _) | (Theme::Auto, BrowserTheme::Dark) => {
                format!(":root {{ {DARK_VARS} }}\n")
            }
            (Theme::Auto, BrowserTheme::System) => format!(
                ":root {{ {LIGHT_VARS} }}\n@media (prefers-color-scheme: dark) {{ :root {{ {DARK_VARS} }} }}\n"
            ),
        };
        format!(
            "{palette}:root {{ --reader-ui-font: {ui_font}; --reader-body-font: {body_font}; --reader-font-size: {size}px; --reader-measure: {measure}px; }}\n{BASE_READER_CSS}"
        )
    }

    /// Applies `sc://reader/change` query pairs atomically. Returns `true` only when every
    /// supplied key/value is valid and the resulting `ReaderStyle` differs from `*self`.
    pub fn apply_query<I, K, V>(&mut self, pairs: I) -> bool
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut next = *self;
        let mut saw_any = false;
        for (key, value) in pairs {
            saw_any = true;
            match (key.as_ref(), value.as_ref()) {
                ("reset", "1") => next = Self::default(),
                ("font", raw) => match Font::parse(raw) {
                    Some(font) => next.font = font,
                    None => return false,
                },
                ("size", raw) => match Size::parse(raw) {
                    Some(size) => next.size = size,
                    None => return false,
                },
                ("width", raw) => match Width::parse(raw) {
                    Some(width) => next.width = width,
                    None => return false,
                },
                ("theme", raw) => match Theme::parse(raw) {
                    Some(theme) => next.theme = theme,
                    None => return false,
                },
                _ => return false,
            }
        }
        if !saw_any || next == *self {
            return false;
        }
        *self = next;
        true
    }

    fn controls_html(self) -> String {
        let mut out =
            String::from("<header class=\"reader-bar\" aria-label=\"Reader appearance\">");
        render_group(
            &mut out,
            "Font",
            "font",
            self.font.as_str(),
            FONT_CHOICES
                .iter()
                .map(|(choice, label)| (choice.as_str(), *label)),
        );
        render_group(
            &mut out,
            "Size",
            "size",
            self.size.as_str(),
            SIZE_CHOICES
                .iter()
                .map(|(choice, label)| (choice.as_str(), *label)),
        );
        render_group(
            &mut out,
            "Width",
            "width",
            self.width.as_str(),
            WIDTH_CHOICES
                .iter()
                .map(|(choice, label)| (choice.as_str(), *label)),
        );
        render_group(
            &mut out,
            "Theme",
            "theme",
            self.theme.as_str(),
            THEME_CHOICES
                .iter()
                .map(|(choice, label)| (choice.as_str(), *label)),
        );
        if self != Self::default() {
            let _ = write!(
                out,
                "<a class=\"reader-reset\" href=\"{READER_CHANGE_URL}?reset=1\">Reset</a>"
            );
        }
        out.push_str("</header>");
        out
    }
}

fn render_group<'a>(
    out: &mut String,
    heading: &str,
    param: &str,
    active: &str,
    options: impl IntoIterator<Item = (&'a str, &'a str)>,
) {
    let _ = write!(
        out,
        "<div class=\"reader-group\" role=\"group\" aria-label=\"{heading}\"><span class=\"reader-group-label\">{heading}</span>"
    );
    for (value, label) in options {
        let label = escape_html(label);
        if value == active {
            let _ = write!(
                out,
                "<span class=\"reader-option\" aria-current=\"true\">{label}</span>"
            );
        } else {
            let _ = write!(
                out,
                "<a class=\"reader-option\" href=\"{READER_CHANGE_URL}?{param}={value}\">{label}</a>"
            );
        }
    }
    out.push_str("</div>");
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReaderArticle {
    pub title: String,
    pub byline: Option<String>,
    pub html: String,
    pub url: String,
}

#[derive(Default)]
pub struct ReaderArticles {
    articles: std::collections::VecDeque<(String, ReaderArticle)>,
}

impl ReaderArticles {
    pub fn store(&mut self, article: ReaderArticle) -> Option<url::Url> {
        let original = url::Url::parse(&article.url).ok()?;
        if !matches!(original.scheme(), "http" | "https") || original.host().is_none() {
            return None;
        }
        let id = format!("{:032x}", rand::random::<u128>());
        if self.articles.len() == 20 {
            self.articles.pop_front();
        }
        let mut page = url::Url::parse("sc://reader/").ok()?;
        page.query_pairs_mut()
            .append_pair("id", &id)
            .append_pair("url", original.as_str());
        self.articles.push_back((id, article));
        Some(page)
    }

    pub fn get(&self, id: &str) -> Option<&ReaderArticle> {
        self.articles
            .iter()
            .find_map(|(key, article)| (id == key).then_some(article))
    }
}

pub(crate) fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn plain(html: &str) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
    static ENTITY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)&[a-z#0-9]+;").unwrap());
    let without_tags = TAG.replace_all(html, " ");
    let without_entities = without_tags.replace("&amp;", "&");
    ENTITY
        .replace_all(&without_entities, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn without_repeated_title(html: &str, title: &str) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static HEADING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<h[12][^>]*>(.*?)</h[12]>").unwrap());
    let mut units = 0usize;
    let mut limit = html.len();
    for (index, ch) in html.char_indices() {
        let next = units + ch.len_utf16();
        if next > 2_000 {
            limit = index;
            break;
        }
        units = next;
    }
    if let Some(heading) = HEADING.captures(&html[..limit])
        && plain(&heading[1]).to_lowercase() == plain(title).to_lowercase()
    {
        let matched = heading.get(0).unwrap();
        return format!("{}{}", &html[..matched.start()], &html[matched.end()..]);
    }
    html.to_owned()
}

impl ReaderArticle {
    pub fn render(&self, style: ReaderStyle) -> String {
        self.render_for_browser(style, BrowserTheme::System)
    }

    pub fn render_for_browser(&self, style: ReaderStyle, browser_theme: BrowserTheme) -> String {
        let original_url = url::Url::parse(&self.url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"));
        let host = original_url
            .as_ref()
            .and_then(|url| {
                let host = url.host_str()?;
                Some(match url.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host.to_owned(),
                })
            })
            .unwrap_or_default();
        let host = host.strip_prefix("www.").unwrap_or(&host);
        let mut sanitizer = ammonia::Builder::default();
        sanitizer.url_schemes(["https", "http"].into_iter().collect());
        if let Some(url) = original_url {
            sanitizer.url_relative(ammonia::UrlRelative::RewriteWithBase(url));
        }
        let article = sanitizer.clean(&self.html).to_string();
        let words = plain(&article).split_whitespace().count();
        let minutes = (words.saturating_add(115) / 230).max(1);
        let duration = format!("{minutes} min read");
        let meta = [self.byline.as_deref().unwrap_or_default(), host, &duration]
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .map(escape_html)
            .collect::<Vec<_>>()
            .join(" · ");
        let title = escape_html(&self.title);
        let stylesheet = style.stylesheet(browser_theme);
        let controls = style.controls_html();
        let article = without_repeated_title(&article, &self.title);
        let font = style.font.as_str();
        let size = style.size.as_str();
        let width = style.width.as_str();
        let theme = style.theme.as_str();
        format!(
            "<!doctype html><html lang=\"en\" data-reader-font=\"{font}\" data-reader-size=\"{size}\" data-reader-width=\"{width}\" data-reader-theme=\"{theme}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"{READER_CSP}\"><title>{title}</title><style>{stylesheet}</style></head><body>{controls}<main><h1>{title}</h1><p class=\"reader-meta\">{meta}</p>{article}</main></body></html>"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_title_window_uses_utf16_code_units() {
        let inside = format!("<p>{}</p><h2>Hi</h2><p>Body</p>", "😀".repeat(990));
        assert_eq!(
            without_repeated_title(&inside, "Hi"),
            format!("<p>{}</p><p>Body</p>", "😀".repeat(990))
        );

        let outside = format!("<p>{}</p><h2>Hi</h2><p>Body</p>", "😀".repeat(1_000));
        assert_eq!(without_repeated_title(&outside, "Hi"), outside);
    }

    #[test]
    fn reader_style_renders_axes_and_resolves_browser_theme() {
        let custom = ReaderStyle {
            font: Font::Serif,
            size: Size::Larger,
            width: Width::Wide,
            theme: Theme::Sepia,
        };
        let sepia_css = custom.stylesheet(BrowserTheme::Light);
        assert!(sepia_css.contains("#f4ebd9"));
        assert!(sepia_css.contains("--reader-font-size: 25px;"));
        assert!(sepia_css.contains("--reader-measure: 820px;"));
        assert!(sepia_css.contains("Charter"));

        let auto_dark = ReaderStyle::default().stylesheet(BrowserTheme::Dark);
        assert!(auto_dark.contains("#17181b"));
        assert!(!auto_dark.contains("prefers-color-scheme"));

        let auto_light = ReaderStyle::default().stylesheet(BrowserTheme::Light);
        assert!(auto_light.contains("#fcfcfa"));
        assert!(!auto_light.contains("prefers-color-scheme"));
    }
}
