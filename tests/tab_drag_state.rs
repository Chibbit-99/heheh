use scterra::tab_drag_state::{PreviewId, TabDragState};

#[test]
fn only_a_nonactive_tab_in_an_unsplit_multi_tab_window_requests_capture() {
    let mut state = TabDragState::default();
    assert!(state.start(1, Some(1), false, 2).capture.is_none());
    assert_eq!(state.dragged_tab(), Some(1));
    assert!(state.start(2, Some(1), true, 2).capture.is_none());
    assert!(state.start(2, Some(1), false, 1).capture.is_none());
    assert!(state.start(2, Some(1), false, 0).capture.is_none());
    assert_eq!(state.preview(), None);
    let capture = state.start(2, Some(1), false, 2).capture.unwrap();
    assert_eq!(capture.tab(), 2);
    assert_eq!(state.dragged_tab(), Some(2));
}

#[test]
fn only_the_current_preview_acknowledgement_can_hide_a_page() {
    let mut state = TabDragState::default();
    let started = state.start(2, Some(1), false, 2);
    assert!(!started.restore_page);
    assert_eq!(state.preview(), None);
    let paint = state
        .captured(started.capture.unwrap(), Some(PreviewId(40)))
        .unwrap();
    assert_eq!(paint.preview(), PreviewId(40));
    assert_eq!(state.preview(), Some(PreviewId(40)));
    assert!(state.painted(paint));
    assert!(!state.painted(paint));
    assert!(state.end());
    assert_eq!(state.dragged_tab(), None);
    assert_eq!(state.preview(), None);
    assert!(!state.end());
}

#[test]
fn aborted_or_empty_capture_cannot_show_a_later_preview() {
    let mut state = TabDragState::default();
    let capture = state.start(2, Some(1), false, 2).capture.unwrap();
    assert!(!state.end());
    assert_eq!(state.captured(capture, Some(PreviewId(7))), None);

    let capture = state.start(2, Some(1), false, 2).capture.unwrap();
    assert_eq!(state.captured(capture, None), None);
    assert_eq!(state.captured(capture, Some(PreviewId(7))), None);
    assert_eq!(state.preview(), None);
    assert!(!state.end());
}

#[test]
fn same_tab_restart_rejects_the_old_capture_generation() {
    let mut state = TabDragState::default();
    let older = state.start(2, Some(1), false, 2).capture.unwrap();
    let newer = state.start(2, Some(1), false, 2).capture.unwrap();
    assert_eq!(older.tab(), newer.tab());
    assert_ne!(older, newer);
    assert_eq!(state.captured(older, Some(PreviewId(1))), None);
    assert!(state.captured(newer, Some(PreviewId(2))).is_some());
    assert_eq!(state.preview(), Some(PreviewId(2)));
}

#[test]
fn ending_during_paint_or_reusing_a_preview_id_cannot_hide_the_wrong_page() {
    let mut state = TabDragState::default();
    let older = state.start(2, Some(1), false, 2).capture.unwrap();
    let older_paint = state.captured(older, Some(PreviewId(4))).unwrap();
    assert!(!state.end());
    assert!(!state.painted(older_paint));

    let newer = state.start(2, Some(1), false, 2).capture.unwrap();
    let newer_paint = state.captured(newer, Some(PreviewId(4))).unwrap();
    assert_eq!(older_paint.preview(), newer_paint.preview());
    assert!(!state.painted(older_paint));
    assert!(state.painted(newer_paint));
}

#[test]
fn replacing_a_hidden_drag_requests_restore_before_starting_new_capture() {
    let mut state = TabDragState::default();
    let first = state.start(2, Some(1), false, 3).capture.unwrap();
    let paint = state.captured(first, Some(PreviewId(10))).unwrap();
    assert!(state.painted(paint));

    let second = state.start(3, Some(1), false, 3);
    assert!(second.restore_page);
    assert_eq!(second.capture.unwrap().tab(), 3);
    assert_eq!(state.preview(), None);
    assert!(!state.painted(paint));
    assert!(!state.end());
}
