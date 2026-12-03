//! Round-trips the original site's font marker without rewriting unrelated CSS.

const START: &str = "/* scterra-font:";
const END: &str = "/* end scterra-font */";
// Select text elements, not everything, so site icon fonts remain intact.
const TEXT: &str = "body, p, li, td, th, dd, dt, blockquote, h1, h2, h3, h4, h5, h6, input, textarea, article, section";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SiteFont {
    #[default]
    Default,
    Sans,
    Serif,
    Mono,
}

impl SiteFont {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Sans => "sans",
            Self::Serif => "serif",
            Self::Mono => "mono",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "default" => Some(Self::Default),
            "sans" => Some(Self::Sans),
            "serif" => Some(Self::Serif),
            "mono" => Some(Self::Mono),
            _ => None,
        }
    }

    const fn family(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::Sans => Some("system-ui, sans-serif"),
            Self::Serif => Some("Georgia, serif"),
            Self::Mono => Some("ui-monospace, monospace"),
        }
    }
}

pub fn is_site_font(value: &str) -> bool {
    SiteFont::parse(value).is_some()
}

// Match the first full block, including an optional single LF, just as the
// original non-global regex did. The marker name is an ASCII \w+ match.
fn block(css: &str) -> Option<(usize, usize, &str)> {
    let mut offset = 0;
    while let Some(index) = css[offset..].find(START) {
        let start = offset + index;
        offset = start + START.len();
        let header = &css[offset..];
        let name_len = header
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        if name_len == 0 {
            continue;
        }

        let Some(body) = header[name_len..].strip_prefix(" */") else {
            continue;
        };
        let end = css.len() - body.len() + body.find(END)? + END.len();
        let end = if css.as_bytes().get(end) == Some(&b'\n') {
            end + 1
        } else {
            end
        };
        return Some((start, end, &header[..name_len]));
    }
    None
}

pub fn site_font_of(css: &str) -> SiteFont {
    block(css)
        .and_then(|(_, _, name)| SiteFont::parse(name))
        .unwrap_or_default()
}

pub fn with_site_font(css: &str, font: SiteFont) -> String {
    let mut result = if let Some(family) = font.family() {
        format!(
            "{START}{} */\n{TEXT} {{ font-family: {family} !important; }}\n{END}\n",
            font.as_str()
        )
    } else {
        String::new()
    };

    if let Some((start, end, _)) = block(css) {
        result.push_str(&css[..start]);
        result.push_str(&css[end..]);
    } else {
        result.push_str(css);
    }
    result
}
