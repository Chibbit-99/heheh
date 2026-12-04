use std::path::Path;
use url::Url;

pub(super) fn clean_file_title(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|ch| {
            if ch <= '\u{1f}' || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let mut utf16_units = 0;
    cleaned
        .split(|ch: char| ch.is_whitespace() || ch == '\u{feff}')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take_while(|ch| {
            utf16_units += ch.len_utf16();
            utf16_units <= 120
        })
        .collect()
}

pub fn page_file_name(title: &str, address: &str) -> String {
    let cleaned = clean_file_title(title);
    if !cleaned.is_empty() {
        return cleaned;
    }
    Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "page".into())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveType {
    HtmlComplete,
    Mhtml,
    HtmlOnly,
}

pub fn save_type_for(path: &Path) -> SaveType {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mhtml" | "mht") => SaveType::Mhtml,
        Some("htm") => SaveType::HtmlOnly,
        _ => SaveType::HtmlComplete,
    }
}
