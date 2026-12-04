use scterra::tab_tools::overlay::{
    Layer, OverlayRect, Tooltip, link_preview_layout_exact, omnibox_popup_exact,
    overlay_bounds_exact, popup_region_exact, tooltip_box_exact, union_rect_exact,
};

#[test]
fn tooltip_keeps_fractional_center_and_rounds_right_placement_like_javascript() {
    let tooltip = Tooltip {
        anchor: OverlayRect {
            x: 100.0,
            y: 20.25,
            width: 33.0,
            height: 31.0,
        },
        label: "Back",
        shortcut: None,
        detail: None,
        beside_anchor: false,
        wrap: false,
        image: false,
    };
    let below = tooltip_box_exact(&tooltip);
    assert_eq!(
        below,
        OverlayRect {
            x: 90.5,
            y: 57.25,
            width: 52.0,
            height: 28.0
        }
    );
    let right = tooltip_box_exact(&Tooltip {
        beside_anchor: true,
        ..tooltip
    });
    assert_eq!(
        right,
        OverlayRect {
            x: 139.0,
            y: 22.0,
            width: 52.0,
            height: 28.0
        }
    );
    let wrap = tooltip_box_exact(&Tooltip {
        wrap: true,
        ..tooltip
    });
    assert_eq!(wrap.x, 94.0);
    assert_eq!(
        tooltip_box_exact(&Tooltip {
            anchor: OverlayRect {
                x: 0.0,
                y: -100.0,
                width: 10.0,
                height: 10.0
            },
            beside_anchor: true,
            ..tooltip
        })
        .y,
        6.0
    );
}

#[test]
fn fractional_overlay_union_respects_priority_and_edge_touching() {
    let high = OverlayRect {
        x: 10.5,
        y: 10.0,
        width: 20.0,
        height: 20.0,
    };
    let overlap = OverlayRect {
        x: 30.25,
        y: 12.0,
        width: 5.0,
        height: 5.0,
    };
    let edge = OverlayRect {
        x: 35.25,
        y: 12.0,
        width: 10.0,
        height: 5.0,
    };
    let combined = OverlayRect {
        x: 10.5,
        y: 10.0,
        width: 24.75,
        height: 20.0,
    };
    assert_eq!(union_rect_exact(&[]), None);
    assert_eq!(union_rect_exact(&[high, overlap]), Some(combined));
    // Input order is not z-order. The disconnected tooltip cannot expand
    // the click-catching view when it merely touches the union's edge.
    assert_eq!(
        overlay_bounds_exact(&[
            (Layer::Tooltip, edge),
            (Layer::Auth, high),
            (Layer::Toast, overlap)
        ]),
        Some(combined)
    );
    assert_eq!(overlay_bounds_exact(&[]), None);
}

#[test]
fn fractional_popups_and_preview_keep_original_rounding_rules() {
    let anchor = OverlayRect {
        x: 100.5,
        y: 20.25,
        width: 200.0,
        height: 30.5,
    };
    assert_eq!(omnibox_popup_exact(anchor, 0, false), None);
    assert_eq!(
        omnibox_popup_exact(anchor, 2, false),
        Some(OverlayRect {
            x: 88.5,
            y: 42.75,
            width: 224.0,
            height: 104.0
        })
    );
    assert_eq!(
        popup_region_exact(Layer::Permission, anchor),
        OverlayRect {
            x: 96.5,
            y: 16.25,
            width: 364.0,
            height: 144.0
        }
    );
    let (card, view) = link_preview_layout_exact(OverlayRect {
        x: -0.5,
        y: 0.5,
        width: 500.5,
        height: 600.5,
    });
    assert_eq!(
        card,
        OverlayRect {
            x: 12.0,
            y: 13.0,
            width: 477.0,
            height: 577.0
        }
    );
    assert_eq!(
        view,
        OverlayRect {
            x: 12.0,
            y: 57.0,
            width: 477.0,
            height: 533.0
        }
    );
}
