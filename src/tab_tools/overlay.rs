use super::tabs::PageRect;

pub const OVERLAY_MARGIN: i32 = 12;
pub const POPUP_PADDING: i32 = 4;
pub const TOOLTIP_GAP: i32 = 6;
pub const LINK_PREVIEW_HEADER: i32 = 44;
pub const LINK_PREVIEW_MAX_WIDTH: i32 = 1180;

/// Overlay coordinates are JavaScript numbers and can include fractional pixels.
/// PageRect remains integer-based for the existing native tab geometry API.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct OverlayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<PageRect> for OverlayRect {
    fn from(rect: PageRect) -> Self {
        Self {
            x: f64::from(rect.x),
            y: f64::from(rect.y),
            width: f64::from(rect.width),
            height: f64::from(rect.height),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tooltip<'a, R = PageRect> {
    pub anchor: R,
    pub label: &'a str,
    pub shortcut: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub beside_anchor: bool,
    pub wrap: bool,
    pub image: bool,
}

pub fn tooltip_size<R: Copy>(tooltip: &Tooltip<'_, R>) -> (i32, i32) {
    let length = |text: &str| text.encode_utf16().count() as i32;
    let detail = tooltip.detail.filter(|detail| !detail.is_empty());
    if tooltip.image {
        let (_, height) = tooltip_size(&Tooltip {
            shortcut: None,
            wrap: false,
            image: false,
            ..*tooltip
        });
        return (300, height + 156 + 8);
    }
    if detail.is_none() && !tooltip.wrap {
        let text = length(tooltip.label)
            + tooltip
                .shortcut
                .filter(|shortcut| !shortcut.is_empty())
                .map_or(0, |shortcut| length(shortcut) + 2);
        return ((text * 7 + 24).min(320), 28);
    }
    let max = if tooltip.wrap { 480 } else { 300 };
    let per_line = (max - 24) / 7;
    let lines = ((length(tooltip.label) + per_line - 1) / per_line)
        .clamp(1, if tooltip.wrap { 12 } else { 2 });
    let width = (length(tooltip.label).max(detail.map_or(0, length)) * 7 + 24).min(max);
    (
        width,
        lines * 16 + 12 + if detail.is_some() { 20 } else { 0 },
    )
}

pub fn tooltip_box(tooltip: &Tooltip<'_>) -> PageRect {
    let (width, height) = tooltip_size(tooltip);
    let PageRect {
        x,
        y,
        width: anchor_width,
        height: anchor_height,
    } = tooltip.anchor;
    if tooltip.beside_anchor {
        PageRect {
            x: x + anchor_width + TOOLTIP_GAP,
            y: (y + (anchor_height - height + 1).div_euclid(2)).max(TOOLTIP_GAP),
            width,
            height,
        }
    } else {
        let left = if tooltip.wrap {
            x - 6
        } else {
            x + (anchor_width - width).div_euclid(2)
        };
        PageRect {
            x: left.max(TOOLTIP_GAP),
            y: y + anchor_height + TOOLTIP_GAP,
            width,
            height,
        }
    }
}

// JavaScript Math.round resolves ties toward positive infinity. Avoid adding
// 0.5 before floor, which can itself round large representable integers.
fn js_round(value: f64) -> f64 {
    let lower = value.floor();
    if value - lower >= 0.5 {
        lower + 1.0
    } else {
        lower
    }
}

/// Exact JavaScript tooltip positioning, including half-pixel coordinates.
/// Unlike the legacy integer helper, this can feed fractional bounds into
/// `overlay_bounds_exact` without rounding away clickable space.
pub fn tooltip_box_exact(tooltip: &Tooltip<'_, OverlayRect>) -> OverlayRect {
    let (width, height) = tooltip_size(tooltip);
    let (width, height) = (f64::from(width), f64::from(height));
    let anchor = tooltip.anchor;
    let gap = f64::from(TOOLTIP_GAP);
    if tooltip.beside_anchor {
        OverlayRect {
            x: anchor.x + anchor.width + gap,
            // Math.round rounds ties toward positive infinity, unlike f64::round.
            y: js_round(anchor.y + anchor.height / 2.0 - height / 2.0).max(gap),
            width,
            height,
        }
    } else {
        let x = if tooltip.wrap {
            anchor.x - 6.0
        } else {
            anchor.x + anchor.width / 2.0 - width / 2.0
        };
        OverlayRect {
            x: x.max(gap),
            y: anchor.y + anchor.height + gap,
            width,
            height,
        }
    }
}

pub fn password_suggest_height(login_count: i32, locked: bool, generate: bool) -> i32 {
    let rows = if locked {
        1
    } else {
        login_count.min(5) + i32::from(generate)
    };
    rows.max(1) * 34 + 30 + 2 * POPUP_PADDING
}

pub const DOWNLOADS_WIDTH: i32 = 372;
pub const DOWNLOADS_HEADER: i32 = 44;
pub const DOWNLOADS_FOOTER: i32 = 45;
pub const DOWNLOADS_ROW: i32 = 60;
pub const DOWNLOADS_MAX_ROWS: i32 = 5;

pub fn downloads_popup_height(items: i32) -> i32 {
    DOWNLOADS_HEADER
        + DOWNLOADS_FOOTER
        + if items == 0 {
            96
        } else {
            items.min(DOWNLOADS_MAX_ROWS) * DOWNLOADS_ROW + 8
        }
}

pub fn site_controls_height(
    permissions: i32,
    blocked_hosts: Option<i32>,
    qr_open: bool,
    workspaces: i32,
    content: Option<(i32, bool)>,
) -> i32 {
    if qr_open {
        return 58 + 280 + 48;
    }
    let permissions = if permissions > 0 {
        28 + permissions * 36
    } else {
        0
    };
    let blocked = blocked_hosts.map_or(0, |hosts| hosts.min(6) * 24 + 8);
    let rows = 5 + i32::from(workspaces > 1);
    let content = content.map_or(0, |(rows, open)| 36 + if open { rows * 42 + 4 } else { 0 });
    58 + rows * 44 + blocked + content + permissions + 48 + 10
}

pub fn link_preview_layout(page: PageRect) -> (PageRect, PageRect) {
    let inset = if page.width < 720 { 12 } else { 40 };
    let width = 360
        .min(page.width)
        .max(LINK_PREVIEW_MAX_WIDTH.min(page.width - 2 * inset));
    let height = (LINK_PREVIEW_HEADER + 80).max(page.height - 2 * inset);
    let card = PageRect {
        x: page.x + (page.width - width + 1).div_euclid(2),
        y: page.y + (page.height - height + 1).div_euclid(2),
        width,
        height,
    };
    let view = PageRect {
        y: card.y + LINK_PREVIEW_HEADER,
        height: card.height - LINK_PREVIEW_HEADER,
        ..card
    };
    (card, view)
}

/// Link preview layout for fractional window coordinates. JavaScript rounds
/// all four card coordinates using Math.round (ties toward positive infinity).
pub fn link_preview_layout_exact(page: OverlayRect) -> (OverlayRect, OverlayRect) {
    let inset = if page.width < 720.0 { 12.0 } else { 40.0 };
    let width = 360.0_f64
        .min(page.width)
        .max(f64::from(LINK_PREVIEW_MAX_WIDTH).min(page.width - 2.0 * inset));
    let height = f64::from(LINK_PREVIEW_HEADER + 80).max(page.height - 2.0 * inset);
    let card = OverlayRect {
        x: js_round(page.x + (page.width - width) / 2.0),
        y: js_round(page.y + (page.height - height) / 2.0),
        width: js_round(width),
        height: js_round(height),
    };
    let view = OverlayRect {
        y: card.y + f64::from(LINK_PREVIEW_HEADER),
        height: card.height - f64::from(LINK_PREVIEW_HEADER),
        ..card
    };
    (card, view)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    LinkPreview,
    Auth,
    Permission,
    PasswordPrompt,
    AppLink,
    Palette,
    TabSearch,
    BookmarkEditor,
    WorkspaceEditor,
    Cleanup,
    SiteControls,
    Downloads,
    ExtensionFrame,
    ExtensionsPopup,
    Omnibox,
    PasswordSuggest,
    Toast,
    Tooltip,
}

pub fn popup_region(layer: Layer, rect: PageRect) -> PageRect {
    if matches!(layer, Layer::LinkPreview | Layer::Tooltip) {
        return rect;
    }
    let inset = if layer == Layer::Permission { 8 } else { 0 };
    let (width, height) = match layer {
        Layer::Auth => (340, 248),
        Layer::Permission => (340, 120),
        Layer::PasswordPrompt => (340, 96),
        Layer::AppLink => (360, 132),
        Layer::Palette | Layer::TabSearch => (560, 380),
        Layer::BookmarkEditor => (320, 248),
        Layer::WorkspaceEditor => (320, 362),
        Layer::Cleanup => (480, 420),
        Layer::SiteControls | Layer::ExtensionsPopup => (320, rect.height),
        Layer::Downloads => (DOWNLOADS_WIDTH, rect.height),
        _ => (rect.width, rect.height),
    };
    let (width, height) = if layer == Layer::Toast {
        (300, 40)
    } else {
        (width, height)
    };
    PageRect {
        x: rect.x + inset - OVERLAY_MARGIN,
        y: rect.y + inset - OVERLAY_MARGIN,
        width: width + 2 * OVERLAY_MARGIN,
        height: height + 2 * OVERLAY_MARGIN,
    }
}

/// Fractional-coordinate counterpart for popup footprints.
pub fn popup_region_exact(layer: Layer, rect: OverlayRect) -> OverlayRect {
    if matches!(layer, Layer::LinkPreview | Layer::Tooltip) {
        return rect;
    }
    let inset = if layer == Layer::Permission { 8.0 } else { 0.0 };
    let (width, height) = match layer {
        Layer::Auth => (340.0, 248.0),
        Layer::Permission => (340.0, 120.0),
        Layer::PasswordPrompt => (340.0, 96.0),
        Layer::AppLink => (360.0, 132.0),
        Layer::Palette | Layer::TabSearch => (560.0, 380.0),
        Layer::BookmarkEditor => (320.0, 248.0),
        Layer::WorkspaceEditor => (320.0, 362.0),
        Layer::Cleanup => (480.0, 420.0),
        Layer::SiteControls | Layer::ExtensionsPopup => (320.0, rect.height),
        Layer::Downloads => (f64::from(DOWNLOADS_WIDTH), rect.height),
        Layer::Toast => (300.0, 40.0),
        _ => (rect.width, rect.height),
    };
    let margin = f64::from(OVERLAY_MARGIN);
    OverlayRect {
        x: rect.x + inset - margin,
        y: rect.y + inset - margin,
        width: width + 2.0 * margin,
        height: height + 2.0 * margin,
    }
}

pub fn omnibox_popup_exact(
    anchor: OverlayRect,
    suggestion_count: usize,
    has_answer: bool,
) -> Option<OverlayRect> {
    if !has_answer && suggestion_count == 0 {
        return None;
    }
    Some(popup_region_exact(
        Layer::Omnibox,
        OverlayRect {
            y: anchor.y + anchor.height + 4.0,
            height: if has_answer {
                300.0
            } else {
                suggestion_count as f64 * 36.0 + f64::from(2 * POPUP_PADDING)
            },
            ..anchor
        },
    ))
}

pub fn omnibox_popup(
    anchor: PageRect,
    suggestion_count: i32,
    has_answer: bool,
) -> Option<PageRect> {
    if !has_answer && suggestion_count == 0 {
        return None;
    }
    let rect = PageRect {
        y: anchor.y + anchor.height + 4,
        height: if has_answer {
            300
        } else {
            suggestion_count * 36 + 2 * POPUP_PADDING
        },
        ..anchor
    };
    Some(popup_region(Layer::Omnibox, rect))
}

fn touches(a: PageRect, b: PageRect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn union(a: PageRect, b: PageRect) -> PageRect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    PageRect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

pub fn union_rect(rects: &[PageRect]) -> Option<PageRect> {
    rects.iter().copied().reduce(union)
}

/// Only nearby popups can share a click-catching surface.
pub fn overlay_bounds(regions: &[(Layer, PageRect)]) -> Option<PageRect> {
    let mut regions = regions.to_vec();
    regions.sort_by_key(|(layer, _)| *layer);
    let mut bounds = None;
    for (_, rect) in regions {
        bounds = Some(bounds.map_or(rect, |b| if touches(b, rect) { union(b, rect) } else { b }));
    }
    bounds
}

/// Union overlay rectangles without losing fractional coordinates.
pub fn union_rect_exact(rects: &[OverlayRect]) -> Option<OverlayRect> {
    fn union(a: OverlayRect, b: OverlayRect) -> OverlayRect {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        OverlayRect {
            x,
            y,
            width: (a.x + a.width).max(b.x + b.width) - x,
            height: (a.y + a.height).max(b.y + b.height) - y,
        }
    }
    rects.iter().copied().reduce(union)
}

/// Floating-point counterpart to `overlay_bounds` for window-coordinate
/// overlays. Rectangles touching only at an edge do not overlap.
pub fn overlay_bounds_exact(regions: &[(Layer, OverlayRect)]) -> Option<OverlayRect> {
    let mut regions = regions.to_vec();
    regions.sort_by_key(|(layer, _)| *layer);
    let mut bounds: Option<OverlayRect> = None;
    for (_, rect) in regions {
        bounds = Some(match bounds {
            None => rect,
            Some(current)
                if current.x < rect.x + rect.width
                    && rect.x < current.x + current.width
                    && current.y < rect.y + rect.height
                    && rect.y < current.y + current.height =>
            {
                union_rect_exact(&[current, rect]).expect("two rectangles")
            }
            Some(current) => current,
        });
    }
    bounds
}

/// Validate actions received from the site controls overlay before dispatch.
pub fn is_site_action(value: &str) -> bool {
    match value {
        "tracking" | "ai" | "forget-on-close" | "forget:keep" | "forget:quit" | "forget:tabs"
        | "zoom-in" | "zoom-out" | "zoom-reset" | "forget-now" | "settings" | "blocked-toggle"
        | "qr-toggle" | "copy-link" | "content-toggle" | "content:scripts" | "content:images"
        | "content:popups" | "content:drm" | "content:autoplay" | "content:dark"
        | "font:default" | "font:sans" | "font:serif" | "font:mono" => true,
        _ => {
            let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
            if let Some(permission) = value.strip_prefix("permission:") {
                (1..=64).contains(&permission.len())
                    && permission
                        .bytes()
                        .all(|b| word(b) || matches!(b, b':' | b'.' | b'-'))
            } else if let Some(workspace) = value.strip_prefix("workspace:") {
                workspace.len() <= 64 && workspace.bytes().all(|b| word(b) || b == b'-')
            } else {
                false
            }
        }
    }
}

pub fn is_download_action(value: &str) -> bool {
    matches!(
        value,
        "pause"
            | "resume"
            | "cancel"
            | "open"
            | "show"
            | "remove"
            | "open-when-done"
            | "copy-image"
    )
}
