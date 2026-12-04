//! Complete HTML from Chromium's rendered MHTML snapshot, not a second fetch.
//! Only captured resources are written. Remote headers never supply filenames.
mod css;
mod mime;

use html5ever::{parse_document, serialize, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom, SerializableHandle};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use url::Url;

pub const MAX_SNAPSHOT: usize = 128 * 1024 * 1024;
const MAX_DECODED: usize = 64 * 1024 * 1024;
const MAX_PARTS: usize = 2048;

pub(super) fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or unsupported rendered page snapshot",
    )
}

struct Resource {
    location: Url,
    id: Option<String>,
    kind: String,
    bytes: Vec<u8>,
}

/// Returns the new sibling resource directory. On failure the old HTML is
/// untouched and staging resources are removed. A successful replacement does
/// not delete an older directory: it may be shared with a user's other files.
pub fn write_complete(path: &Path, snapshot: &str) -> io::Result<PathBuf> {
    let resources = mime::parse(snapshot)?;
    if resources
        .first()
        .is_none_or(|part| part.kind != "text/html")
    {
        return Err(invalid());
    }
    let parent = path
        .parent()
        .filter(|parent| parent.is_dir())
        .ok_or_else(invalid)?;
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(invalid)?;
    let directory = tempfile::Builder::new()
        .prefix("page_files-")
        .tempdir_in(parent)?;
    let folder = directory
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(invalid)?;
    let root = encoded(filename);
    let mut names = BTreeMap::new();
    for (index, part) in resources.iter().enumerate() {
        let name = if index == 0 {
            root.clone()
        } else {
            format!("resource-{index}.{}", extension(&part.kind))
        };
        if names
            .insert(without_fragment(&part.location), (index == 0, name.clone()))
            .is_some()
        {
            return Err(invalid());
        }
        if let Some(id) = &part.id
            && names
                .insert(format!("cid:{id}"), (index == 0, name))
                .is_some()
        {
            return Err(invalid());
        }
    }
    let mut root_bytes = Vec::new();
    for (index, part) in resources.iter().enumerate() {
        let rewrite = Rewriter {
            names: &names,
            folder,
            root: index == 0,
        };
        let bytes = match part.kind.as_str() {
            "text/html" => rewrite.html(&part.bytes, &part.location)?,
            "text/css" => rewrite
                .css(
                    std::str::from_utf8(&part.bytes).map_err(|_| invalid())?,
                    &part.location,
                )
                .into_bytes(),
            _ => part.bytes.clone(),
        };
        if index == 0 {
            root_bytes = bytes;
        } else {
            let (_, name) = names
                .get(&without_fragment(&part.location))
                .ok_or_else(invalid)?;
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(directory.path().join(name))?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
    }
    let mut output = tempfile::NamedTempFile::new_in(parent)?;
    output.write_all(&root_bytes)?;
    output.as_file().sync_all()?;
    output.persist(path)?;
    Ok(directory.keep())
}

fn extension(kind: &str) -> &'static str {
    match kind {
        "text/html" => "html",
        "text/css" => "css",
        "text/javascript" | "application/javascript" | "application/ecmascript" => "js",
        "application/json" => "json",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/svg+xml" => "svg",
        "image/webp" => "webp",
        "image/avif" => "avif",
        "font/woff" | "application/font-woff" => "woff",
        "font/woff2" => "woff2",
        "font/ttf" | "application/x-font-ttf" => "ttf",
        "font/otf" => "otf",
        "image/x-icon" | "image/vnd.microsoft.icon" => "ico",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        "audio/wav" => "wav",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        _ => "bin",
    }
}
fn encoded(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}
fn without_fragment(url: &Url) -> String {
    let mut url = url.clone();
    url.set_fragment(None);
    url.to_string()
}

struct Rewriter<'a> {
    names: &'a BTreeMap<String, (bool, String)>,
    folder: &'a str,
    root: bool,
}
impl Rewriter<'_> {
    fn reference(&self, value: &str, base: &Url) -> Option<String> {
        if value.trim_start().starts_with('#') {
            return None;
        }
        let url = base.join(value.trim()).ok()?;
        let Some((root, name)) = self.names.get(&without_fragment(&url)) else {
            return matches!(url.scheme(), "http" | "https").then(|| url.to_string());
        };
        let prefix = match (self.root, root) {
            (true, false) => format!("{}/", self.folder),
            (false, true) => "../".into(),
            _ => String::new(),
        };
        Some(format!(
            "{prefix}{name}{}",
            url.fragment()
                .map_or(String::new(), |fragment| format!("#{fragment}"))
        ))
    }
    fn css(&self, text: &str, base: &Url) -> String {
        css::rewrite(text, |value| self.reference(value, base))
    }
    fn html(&self, bytes: &[u8], location: &Url) -> io::Result<Vec<u8>> {
        let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
        let dom = parse_document(RcDom::default(), Default::default()).one(text);
        let base = document_base(&dom.document, location).unwrap_or_else(|| location.clone());
        self.walk(&dom.document, &base, 0)?;
        let mut bytes = Vec::new();
        serialize(
            &mut bytes,
            &SerializableHandle::from(dom.document),
            Default::default(),
        )?;
        Ok(bytes)
    }
    fn walk(&self, node: &Handle, base: &Url, depth: usize) -> io::Result<()> {
        if depth > 256 {
            return Err(invalid());
        }
        if let NodeData::Element { name, attrs, .. } = &node.data {
            let captured_stylesheet = if name.local.as_ref() == "link" {
                let attrs = attrs.borrow();
                let stylesheet = attrs.iter().any(|attr| {
                    attr.name.local.as_ref() == "rel"
                        && attr
                            .value
                            .split_ascii_whitespace()
                            .any(|rel| rel.eq_ignore_ascii_case("stylesheet"))
                });
                stylesheet
                    && attrs
                        .iter()
                        .find(|attr| attr.name.local.as_ref() == "href")
                        .and_then(|attr| base.join(&attr.value).ok())
                        .and_then(|url| self.names.get(&without_fragment(&url)))
                        .is_some_and(|(_, name)| name.ends_with(".css"))
            } else {
                false
            };
            if captured_stylesheet {
                // URL rewriting changes CSS bytes, invalidating the remote
                // response's SRI digest. Drop it only for captured local CSS;
                // leave checks on all still-remote resources intact.
                attrs.borrow_mut().retain(|attr| {
                    !matches!(attr.name.local.as_ref(), "integrity" | "crossorigin")
                });
            }
            for attr in attrs.borrow_mut().iter_mut() {
                let key = attr.name.local.as_ref();
                let replacement = match key {
                    "src" | "href" | "poster" | "data" | "background" => {
                        self.reference(&attr.value, base)
                    }
                    "style" => Some(self.css(&attr.value, base)),
                    "srcset" | "imagesrcset" => Some(self.srcset(&attr.value, base)),
                    _ => None,
                };
                if let Some(value) = replacement {
                    attr.value = value.into();
                }
            }
            if name.local.as_ref() == "style" {
                for child in node.children.borrow().iter() {
                    if let NodeData::Text { contents } = &child.data {
                        let next = self.css(&contents.borrow(), base);
                        *contents.borrow_mut() = next.into();
                    }
                }
            }
        }
        // A remote base URL would redirect rewritten local resource paths back
        // to the network. Resolve against the original base before removing it.
        node.children.borrow_mut().retain(|child| !matches!(&child.data, NodeData::Element{name, ..} if name.local.as_ref() == "base"));
        for child in node.children.borrow().iter() {
            self.walk(child, base, depth + 1)?;
        }
        if let NodeData::Element {
            template_contents, ..
        } = &node.data
            && let Some(contents) = template_contents.borrow().as_ref()
        {
            self.walk(contents, base, depth + 1)?;
        }
        Ok(())
    }
    fn srcset(&self, text: &str, base: &Url) -> String {
        let bytes = text.as_bytes();
        let mut changes = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
                i += 1;
            }
            let start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let mut end = i;
            while end > start && bytes[end - 1] == b',' {
                end -= 1;
            }
            if let Some(value) = self.reference(&text[start..end], base) {
                changes.push((start, end, value));
            }
            if end != i {
                continue;
            }
            let mut depth = 0u32;
            while i < bytes.len() {
                match bytes[i] {
                    b'(' => depth += 1,
                    b')' => depth = depth.saturating_sub(1),
                    b',' if depth == 0 => {
                        i += 1;
                        break;
                    }
                    _ => {}
                }
                i += 1;
            }
        }
        apply_changes(text, changes)
    }
}
fn document_base(node: &Handle, location: &Url) -> Option<Url> {
    let mut pending = vec![node.clone()];
    while let Some(node) = pending.pop() {
        if let NodeData::Element { name, attrs, .. } = &node.data
            && name.local.as_ref() == "base"
            && let Some(attr) = attrs
                .borrow()
                .iter()
                .find(|attr| attr.name.local.as_ref() == "href")
        {
            return location.join(&attr.value).ok();
        }
        pending.extend(node.children.borrow().iter().rev().cloned());
    }
    None
}
fn apply_changes(text: &str, mut changes: Vec<(usize, usize, String)>) -> String {
    changes.sort_by_key(|change| change.0);
    let mut output = String::new();
    let mut last = 0;
    for (start, end, value) in changes {
        if start < last {
            continue;
        }
        output.push_str(&text[last..start]);
        output.push_str(&value);
        last = end;
    }
    output.push_str(&text[last..]);
    output
}
