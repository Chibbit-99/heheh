use super::tabs::PageRect;

pub const OVERLAY_MARGIN: i32 = 12;
pub const POPUP_PADDING: i32 = 4;
pub const TOOLTIP_GAP: i32 = 6;
pub const LINK_PREVIEW_HEADER: i32 = 44;
pub const LINK_PREVIEW_MAX_WIDTH: i32 = 1180;

#[derive(Clone, Copy, Debug)]
pub struct Tooltip<'a> {
    pub anchor: PageRect,
    pub label: &'a str,
    pub shortcut: Option<&'a str>,
    pub detail: Option<&'a str>,
    pub beside_anchor: bool,
    pub wrap: bool,
    pub image: bool,
}

pub fn tooltip_size(tooltip: &Tooltip<'_>) -> (i32, i32) {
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
