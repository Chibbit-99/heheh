use scterra::resize_handle::{Arrow, Edge, ResizeEffect::*, ResizeHandle};

#[test]
fn dragging_previews_then_commits_the_rounded_clamped_width() {
    let mut handle = ResizeHandle::new(Edge::Right, 240.0, 130.0, 380.0, false).unwrap();
    assert_eq!(handle.pointer_down(300.0), [Dragging(true)]);
    assert_eq!(handle.pointer_move(310.5, 1), [Preview(251.0)]);
    assert_eq!(handle.pointer_move(900.0, 1), [Preview(380.0)]);
    assert_eq!(handle.pointer_move(-999.0, 1), [Preview(130.0)]);
    assert_eq!(handle.width(), 130.0);
    assert_eq!(handle.finish(), [Commit(130.0), Dragging(false)]);
    assert!(!handle.is_dragging());
    assert!(handle.finish().is_empty());
    assert!(handle.pointer_move(0.0, 1).is_empty());
}

#[test]
fn a_left_edge_reverses_pointer_movement_and_arrow_keys() {
    let mut left = ResizeHandle::new(Edge::Left, 200.0, 100.0, 240.0, false).unwrap();
    assert_eq!(left.pointer_down(300.0), [Dragging(true)]);
    assert_eq!(left.pointer_move(265.0, 1), [Preview(235.0)]);
    assert_eq!(left.finish(), [Commit(235.0), Dragging(false)]);
    assert_eq!(left.key_step(Arrow::Left), [Preview(240.0), Commit(240.0)]);
    assert_eq!(left.key_step(Arrow::Right), [Preview(224.0), Commit(224.0)]);

    let mut right = ResizeHandle::new(Edge::Right, 200.0, 100.0, 300.0, false).unwrap();
    assert_eq!(
        right.key_step(Arrow::Right),
        [Preview(216.0), Commit(216.0)]
    );
    assert_eq!(right.key_step(Arrow::Left), [Preview(200.0), Commit(200.0)]);
}

#[test]
fn needs_three_consecutive_released_moves_to_end_an_unreported_drag() {
    let mut handle = ResizeHandle::new(Edge::Right, 240.0, 100.0, 400.0, false).unwrap();
    handle.pointer_down(300.0);
    assert_eq!(handle.pointer_move(325.0, 1), [Preview(265.0)]);
    assert!(handle.pointer_move(0.0, 0).is_empty());
    assert!(handle.pointer_move(0.0, 0).is_empty());
    assert!(handle.is_dragging());
    assert_eq!(handle.pointer_move(250.0, 2), [Preview(190.0)]);
    assert!(handle.pointer_move(0.0, 0).is_empty());
    assert!(handle.pointer_move(0.0, 0).is_empty());
    assert_eq!(
        handle.pointer_move(0.0, 0),
        [Commit(190.0), Dragging(false)]
    );
    assert!(!handle.is_dragging());
}

#[test]
fn restart_and_teardown_never_leave_dragging_enabled() {
    let mut handle = ResizeHandle::new(Edge::Right, 200.0, 100.0, 400.0, true).unwrap();
    assert_eq!(handle.double_click(), Some(Reset));
    assert_eq!(handle.pointer_down(10.0), [Dragging(true)]);
    assert_eq!(handle.pointer_move(30.0, 1), [Preview(220.0)]);
    assert_eq!(
        handle.pointer_down(100.0),
        [Commit(220.0), Dragging(false), Dragging(true)]
    );
    assert_eq!(handle.pointer_move(110.0, 1), [Preview(230.0)]);
    assert_eq!(handle.finish(), [Commit(230.0), Dragging(false)]);
    assert!(handle.finish().is_empty());
}

#[test]
fn handles_invalid_coordinates_and_supports_no_reset_callback() {
    assert!(ResizeHandle::new(Edge::Right, 200.0, 300.0, 100.0, false).is_none());
    assert!(ResizeHandle::new(Edge::Right, f64::NAN, 100.0, 300.0, false).is_none());
    let mut handle = ResizeHandle::new(Edge::Right, 200.0, 100.0, 300.0, false).unwrap();
    assert_eq!(handle.double_click(), None);
    assert!(handle.pointer_down(f64::INFINITY).is_empty());
    assert!(!handle.is_dragging());
    assert_eq!(handle.pointer_down(0.0), [Dragging(true)]);
    assert!(handle.pointer_move(f64::NAN, 1).is_empty());
    assert_eq!(handle.finish(), [Commit(200.0), Dragging(false)]);
}

#[test]
fn exposes_accessible_separator_metadata_and_edge_placement() {
    use scterra::resize_handle::RESET_TITLE;

    let mut left = ResizeHandle::new(Edge::Left, 400.0, 280.0, 720.0, true).unwrap();
    let view = left.separator_view("Resize assistant panel");
    assert_eq!(view.role, "separator");
    assert_eq!(view.aria_orientation, "vertical");
    assert_eq!(view.aria_label, "Resize assistant panel");
    assert_eq!(
        (view.aria_valuenow, view.aria_valuemin, view.aria_valuemax),
        (400, 280, 720)
    );
    assert_eq!(view.tabindex, 0);
    assert_eq!(view.title, Some(RESET_TITLE));
    assert_eq!(view.edge.position_class(), "-left-0.75");
    assert!(!view.active);

    left.pointer_down(500.0);
    assert!(left.separator_view("Resize assistant panel").active);
    left.finish();
    left.set_width(999.0);
    assert_eq!(left.width(), 720.0);

    let right = ResizeHandle::new(Edge::Right, 240.0, 180.0, 400.0, false).unwrap();
    let right_view = right.separator_view("Resize tab sidebar");
    assert_eq!(right_view.title, None);
    assert_eq!(right_view.edge.position_class(), "-right-0.75");
}
