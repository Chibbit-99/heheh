//! Bounded, byte-based favicon format identification. No decoder or I/O.

/// Icon response size ceiling. Callers must also bound reading before buffering.
pub const MAX_ICON_BYTES: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SiteIconFormat {
    Png,
    Ico,
    Gif,
    Jpeg,
    Webp,
}

impl SiteIconFormat {
    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Ico => "image/x-icon",
            Self::Gif => "image/gif",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
}

/// Identify a supported raster format by its leading signature, never by a
/// server header. Reject text and SVG. This is not a full image validation:
/// even recognized bytes remain untrusted and may fail in an image decoder.
pub fn inspect_site_icon(bytes: &[u8]) -> Option<SiteIconFormat> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(SiteIconFormat::Png)
    } else if bytes.starts_with(b"\0\0\x01\0") {
        // An ICO header includes a nonzero image count and a 16-byte
        // directory entry per image before any image data.
        let count = u16::from_le_bytes([*bytes.get(4)?, *bytes.get(5)?]) as usize;
        (count > 0 && bytes.len() > 6 + count * 16).then_some(SiteIconFormat::Ico)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(SiteIconFormat::Gif)
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some(SiteIconFormat::Jpeg)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(SiteIconFormat::Webp)
    } else {
        None
    }
}
