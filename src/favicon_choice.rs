//! Pure favicon presentation choices. No rendering, browser hooks or image
//! requests: the caller keeps any icon address and failure state.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FaviconGlyph {
    Activity,
    AppWindow,
    Archive,
    Bookmark,
    BookMarked,
    BookOpen,
    Bot,
    CodeXml,
    Download,
    Eye,
    FileText,
    FlaskConical,
    Globe,
    Highlighter,
    History,
    House,
    KeyRound,
    MessageCircle,
    Newspaper,
    Settings,
    ShieldBan,
    Sparkles,
    TriangleAlert,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FaviconKind {
    Spinner,
    Glyph(FaviconGlyph),
    ProvidedImage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GlyphTone {
    Muted,
    Faint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FaviconChoice {
    pub kind: FaviconKind,
    pub pixels: u8,
}

impl FaviconChoice {
    pub const fn glyph_tone(self) -> Option<GlyphTone> {
        match self.kind {
            FaviconKind::Glyph(FaviconGlyph::Globe) => Some(GlyphTone::Faint),
            FaviconKind::Glyph(_) => Some(GlyphTone::Muted),
            FaviconKind::ProvidedImage | FaviconKind::Spinner => None,
        }
    }

    pub const fn glyph_stroke_width(self) -> Option<f32> {
        match self.kind {
            FaviconKind::Glyph(FaviconGlyph::Globe) => Some(1.5),
            FaviconKind::Glyph(_) => Some(1.75),
            FaviconKind::ProvidedImage | FaviconKind::Spinner => None,
        }
    }
}

// Match the original case-sensitive ASCII word prefix, for looks only.
// This is not URL parsing, routing, or a validation/authorization check.
fn internal_name(page_address: &str) -> Option<&str> {
    let tail = page_address.strip_prefix("sc://")?;
    let end = tail
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .unwrap_or(tail.len());
    (end > 0).then_some(&tail[..end])
}

fn internal_glyph(name: &str) -> FaviconGlyph {
    use FaviconGlyph::*;
    match name {
        "newtab" => House,
        "briefs" => Newspaper,
        "pdf" => FileText,
        "settings" => Settings,
        "ai" => Bot,
        "assistant" => MessageCircle,
        "flags" => FlaskConical,
        "history" => History,
        "bookmarks" => Bookmark,
        "downloads" => Download,
        "tasks" => Activity,
        "watching" => Eye,
        "reading" => BookMarked,
        "highlights" => Highlighter,
        "archive" => Archive,
        "passwords" => KeyRound,
        "blocker" | "blocked" => ShieldBan,
        "reader" => BookOpen,
        "error" => TriangleAlert,
        "welcome" => Sparkles,
        // Unknown and excluded internal routes get only the generic glyph.
        _ => AppWindow,
    }
}

/// Pick a spinner, glyph, or a marker for the caller's existing image.
/// An image error only affects the exact image address that failed; a
/// different address may be used without changing this helper's state.
pub fn favicon_choice(
    page_address: &str,
    icon_address: Option<&str>,
    failed_address: Option<&str>,
    is_loading: bool,
    small: bool,
) -> FaviconChoice {
    if is_loading {
        return FaviconChoice {
            kind: FaviconKind::Spinner,
            pixels: 14,
        };
    }

    let glyph = internal_name(page_address)
        .map(internal_glyph)
        .or(page_address
            .starts_with("view-source:")
            .then_some(FaviconGlyph::CodeXml));
    if let Some(glyph) = glyph {
        return FaviconChoice {
            kind: FaviconKind::Glyph(glyph),
            pixels: if small { 12 } else { 14 },
        };
    }

    if icon_address.is_none_or(str::is_empty) || icon_address == failed_address {
        FaviconChoice {
            kind: FaviconKind::Glyph(FaviconGlyph::Globe),
            pixels: if small { 12 } else { 14 },
        }
    } else {
        FaviconChoice {
            kind: FaviconKind::ProvidedImage,
            pixels: if small { 12 } else { 16 },
        }
    }
}
