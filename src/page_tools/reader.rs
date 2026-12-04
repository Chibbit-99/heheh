use serde::{Deserialize, Serialize};

macro_rules! choices {
    ($type:ident, $constant:ident, $default:ident, $($value:ident => $label:literal),+) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $type { $($value),+ }
        impl Default for $type {
            fn default() -> Self { Self::$default }
        }
        pub const $constant: &[($type, &str)] = &[$(($type::$value, $label)),+];
    };
}
choices!(Font, FONT_CHOICES, Sans, Sans => "Sans serif", Serif => "Serif");
choices!(Size, SIZE_CHOICES, Medium, Small => "Small", Medium => "Medium", Large => "Large", Larger => "Larger");
choices!(Width, WIDTH_CHOICES, Medium, Narrow => "Narrow", Medium => "Medium", Wide => "Wide");
choices!(Theme, THEME_CHOICES, Auto, Auto => "Match scTerra", Light => "Light", Sepia => "Sepia", Dark => "Dark");

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReaderStyle {
    pub font: Font,
    pub size: Size,
    pub width: Width,
    pub theme: Theme,
}

pub const READER_CSP: &str = "default-src 'none'; img-src https: data:; style-src 'unsafe-inline'; font-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

impl ReaderStyle {
    pub fn css(self) -> String {
        let size = match self.size {
            Size::Small => 16,
            Size::Medium => 18,
            Size::Large => 21,
            Size::Larger => 24,
        };
        let width = match self.width {
            Width::Narrow => 580,
            Width::Medium => 680,
            Width::Wide => 840,
        };
        let colors = match self.theme {
            Theme::Auto => "",
            Theme::Light => {
                ":root { --sc-surface: #ffffff; --sc-text: #111111; --sc-text-muted: #555555; --sc-border-strong: #cfcfcf; --sc-field: #f3f3f3; color-scheme: light; }\n"
            }
            Theme::Dark => {
                ":root { --sc-surface: #141414; --sc-text: #ededed; --sc-text-muted: #b0b0b0; --sc-border-strong: #404040; --sc-field: #1f1f1f; color-scheme: dark; }\n"
            }
            Theme::Sepia => {
                ":root { --sc-surface: #f6efdf; --sc-text: #3b2f22; --sc-text-muted: #6b5843; --sc-border-strong: #d9c9a6; --sc-field: #ede2c8; --sc-accent: #8a5524; color-scheme: light; }\n"
            }
        };
        let font = if self.font == Font::Serif {
            "\nmain { font-family: 'Iowan Old Style', Charter, 'Source Serif 4', 'Source Serif Pro', Georgia, 'Times New Roman', serif; } main > h1:first-child, .byline { font-family: var(--sc-font-sans); }"
        } else {
            ""
        };
        format!("{colors}body {{ font-size: {size}px; }}\nmain {{ max-width: {width}px; }}{font}")
    }
}

const ARTICLE_CSS: &str = r#"
:root { --sc-surface: #fff; --sc-text: #111; --sc-text-muted: #555; --sc-border-strong: #cfcfcf; --sc-field: #f3f3f3; --sc-accent: #186ba7; --sc-font-sans: system-ui, sans-serif; color-scheme: light dark }
@media (prefers-color-scheme: dark) {
  :root { --sc-surface: #141414; --sc-text: #ededed; --sc-text-muted: #b0b0b0; --sc-border-strong: #404040; --sc-field: #1f1f1f; --sc-accent: #9bd1f5; }
}
body { margin: 0; background: var(--sc-surface); color: var(--sc-text); font-family: var(--sc-font-sans); line-height: 1.7; }
main { max-width: 680px; margin: 0 auto; padding: 48px 24px; overflow-wrap: anywhere; }
main > h1:first-child { margin: 0 0 8px; font-size: 28px; letter-spacing: -0.025em; }
h1, h2, h3 { line-height: 1.2; }
p { color: inherit; margin: 0 0 16px; }
.byline { color: var(--sc-text-muted); font-size: 14px; margin-bottom: 32px; }
a { color: var(--sc-accent); }
img, video { max-width: 100%; height: auto; border-radius: 8px; }
pre { overflow-x: auto; padding: 12px; border-radius: 8px; background: var(--sc-field); }
blockquote { margin-left: 0; padding-left: 16px; border-left: 2px solid var(--sc-border-strong); color: var(--sc-text-muted); }
"#;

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
        let byline = [self.byline.as_deref().unwrap_or_default(), host, &duration]
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .map(escape_html)
            .collect::<Vec<_>>()
            .join(" · ");
        let title = escape_html(&self.title);
        let style = style.css();
        let article = without_repeated_title(&article, &self.title);
        format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"{READER_CSP}\"><title>{title}</title><style>{ARTICLE_CSS}{style}</style></head><body><main><h1>{title}</h1><div class=\"byline\">{byline}</div>{article}</main></body></html>"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_title_window_uses_utf16_code_units() {
        // "<p>" (3) + 990 emoji (1,980) + "</p><h2>Hi</h2>" (15) = 1,998 UTF-16 units <= 2,000.
        let inside = format!("<p>{}</p><h2>Hi</h2><p>Body</p>", "😀".repeat(990));
        assert_eq!(
            without_repeated_title(&inside, "Hi"),
            format!("<p>{}</p><p>Body</p>", "😀".repeat(990))
        );

        // 1,000 emoji = 2,000 UTF-16 units (though only 1,000 chars), pushing <h2> past 2,000 units.
        let outside = format!("<p>{}</p><h2>Hi</h2><p>Body</p>", "😀".repeat(1_000));
        assert_eq!(without_repeated_title(&outside, "Hi"), outside);
    }

    #[test]
    fn reader_style_and_host_port_match_original_rules() {
        let style = ReaderStyle {
            font: Font::Serif,
            size: Size::Larger,
            width: Width::Wide,
            theme: Theme::Sepia,
        };
        let css = style.css();
        assert!(css.contains("#f6efdf"));
        assert!(css.contains("font-size: 24px;"));
        assert!(css.contains("max-width: 840px;"));
        assert!(css.contains("'Iowan Old Style'"));

        let article = ReaderArticle {
            title: "Local post".into(),
            byline: None,
            html: format!("<p>{}</p>", "word ".repeat(460)),
            url: "http://www.example.com:8080/post".into(),
        };
        let rendered = article.render(style);
        assert!(rendered.contains("example.com:8080 · 2 min read"));
    }
}
