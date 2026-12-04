use super::reader::escape_html;
use crate::files::safe_file_name;
use std::collections::VecDeque;
use url::Url;

pub const PREVIEW_SCHEME: &str = "sc-preview";
pub const MAX_PREVIEW_CHARS: usize = 2_000_000;
pub const PREVIEW_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; form-action 'none'; base-uri 'none'; sandbox";
const MAX_STORED_PREVIEWS: usize = 24;

#[derive(Default)]
pub struct FilePreviews {
    previews: VecDeque<(String, FilePreview)>,
}

pub struct FilePreview {
    pub name: String,
    pub content: String,
}

pub fn valid_file_request(name: &str, content: &str) -> bool {
    name.encode_utf16().count() <= 200 && content.encode_utf16().count() <= MAX_PREVIEW_CHARS
}

pub fn is_preview_url(url: &Url) -> bool {
    url.scheme() == PREVIEW_SCHEME
}

pub fn preview_navigation_allowed(main_frame: bool, ancestor_urls: &[Url], next: &Url) -> bool {
    main_frame || !ancestor_urls.iter().any(is_preview_url) || is_preview_url(next)
}

impl FilePreviews {
    pub fn store(&mut self, name: &str, content: &str) -> Option<Url> {
        if !valid_file_request(name, content) {
            return None;
        }
        let id = format!("{:032x}", rand::random::<u128>());
        let name = safe_file_name(name);
        let url = Url::parse(&format!("{PREVIEW_SCHEME}://{id}/{name}")).ok()?;
        if self.previews.len() == MAX_STORED_PREVIEWS {
            self.previews.pop_front();
        }
        self.previews.push_back((
            id,
            FilePreview {
                name,
                content: content.into(),
            },
        ));
        Some(url)
    }

    pub fn get(&self, url: &Url) -> Option<&FilePreview> {
        if !is_preview_url(url) {
            return None;
        }
        let id = url.host_str()?;
        self.previews
            .iter()
            .find_map(|(key, preview)| (id == key).then_some(preview))
    }
}

impl FilePreview {
    pub fn source_page(&self) -> String {
        let name = escape_html(&self.name);
        let source = escape_html(&self.content);
        format!(
            r#"<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta http-equiv="Content-Security-Policy" content="{PREVIEW_CSP}"><title>{name}</title><style>body{{margin:12px;color-scheme:light dark}}pre{{white-space:pre-wrap;overflow-wrap:anywhere}}</style><pre>{source}</pre>"#
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_utf16_request_bounds_lru_cap_and_frame_navigation_guard() {
        assert!(valid_file_request(&"😀".repeat(100), "ok"));
        assert!(!valid_file_request(&"😀".repeat(101), "ok"));

        let mut store = FilePreviews::default();
        let first = store.store("first.txt", "0").unwrap();
        for index in 1..=MAX_STORED_PREVIEWS {
            store
                .store(&format!("file-{index}.txt"), &index.to_string())
                .unwrap();
        }
        assert!(store.get(&first).is_none());

        let preview_frame = Url::parse("sc-preview://0123456789abcdef0123456789abcdef/a.html")
            .expect("preview url");
        let next_preview = Url::parse("sc-preview://fedcba9876543210fedcba9876543210/b.html")
            .expect("preview url");
        let external = Url::parse("https://example.com/").expect("web url");

        assert!(!preview_navigation_allowed(
            false,
            std::slice::from_ref(&preview_frame),
            &external
        ));
        assert!(preview_navigation_allowed(
            false,
            std::slice::from_ref(&preview_frame),
            &next_preview
        ));
        assert!(preview_navigation_allowed(
            true,
            std::slice::from_ref(&preview_frame),
            &external
        ));
    }
}
