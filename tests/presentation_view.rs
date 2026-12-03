use scterra::presentation_view::{
    LineMarker, PresentationCursor, SlideNavigation, TextScale, navigation_key, text_slide_view,
};
use scterra::reports::slides::{Slide, SlideLine};

#[test]
fn maps_exact_reference_navigation_keys_without_closing_or_requesting_fullscreen() {
    for key in ["ArrowRight", "ArrowDown", "PageDown", " "] {
        assert_eq!(navigation_key(key), Some(SlideNavigation::Next));
    }
    for key in ["ArrowLeft", "ArrowUp", "PageUp"] {
        assert_eq!(navigation_key(key), Some(SlideNavigation::Previous));
    }
    assert_eq!(navigation_key("Home"), Some(SlideNavigation::First));
    assert_eq!(navigation_key("End"), Some(SlideNavigation::Last));
    for key in ["Escape", "f", "F", "Space", "a", ""] {
        assert_eq!(navigation_key(key), None);
    }
}

#[test]
fn reports_status_and_navigation_availability_at_both_edges() {
    let mut cursor = PresentationCursor::new(3);
    assert_eq!(cursor.index(), Some(0));
    assert_eq!(cursor.status_label(), "Slide 1 of 3");
    assert!(!cursor.can_go_previous() && cursor.can_go_next());
    assert!(cursor.handle_key("PageUp"));
    assert_eq!(cursor.index(), Some(0));
    assert!(cursor.handle_key(" "));
    assert_eq!(cursor.status_label(), "Slide 2 of 3");
    assert!(cursor.handle_key("End"));
    assert_eq!(cursor.status_label(), "Slide 3 of 3");
    assert!(cursor.can_go_previous() && !cursor.can_go_next());
    assert!(!cursor.navigate(SlideNavigation::Next));
    assert!(cursor.handle_key("Home"));
    assert_eq!(cursor.index(), Some(0));
    assert!(!cursor.handle_key("Escape"));
}

#[test]
fn deck_shrink_and_empty_decks_do_not_leave_a_dangling_slide_index() {
    let mut cursor = PresentationCursor::new(5);
    assert!(cursor.navigate(SlideNavigation::Last));
    cursor.set_slide_count(2);
    assert_eq!(cursor.index(), Some(1));
    assert_eq!(cursor.status_label(), "Slide 2 of 2");
    cursor.set_slide_count(0);
    assert_eq!(cursor.index(), None);
    assert_eq!(cursor.status_label(), "No slides");
    assert!(!cursor.navigate(SlideNavigation::Last));
    assert!(!cursor.can_go_next() && !cursor.can_go_previous());
    cursor.set_slide_count(1);
    assert_eq!(cursor.index(), Some(0));
    assert_eq!(cursor.status_label(), "Slide 1 of 1");
    assert!(!cursor.can_go_next() && !cursor.can_go_previous());
}

fn line(text: &str, numbered: bool, bullet: bool, level: u8) -> SlideLine {
    SlideLine {
        text: text.into(),
        numbered,
        bullet,
        level,
        ..SlideLine::default()
    }
}

#[test]
fn numbered_lines_continue_across_nested_lines_and_reset_after_top_level_text() {
    let slide = Slide::Text {
        title: "Outline".into(),
        lines: vec![
            line("first", true, false, 0),
            line("follow-up", false, true, 1),
            line("second", true, true, 0),
            line("plain break", false, false, 0),
            line("first again", true, false, 0),
            line("top-level bullet", false, true, 0),
            line("another first", true, false, 0),
        ],
    };
    let view = text_slide_view(&slide).unwrap();
    assert_eq!(view.scale, TextScale::Standard);
    assert_eq!(
        view.lines
            .iter()
            .map(|line| line.marker)
            .collect::<Vec<_>>(),
        [
            Some(LineMarker::Number(1)),
            Some(LineMarker::Bullet),
            Some(LineMarker::Number(2)),
            None,
            Some(LineMarker::Number(1)),
            Some(LineMarker::Bullet),
            Some(LineMarker::Number(1)),
        ]
    );
}

#[test]
fn keeps_short_text_large_and_preserves_plain_text_and_style_flags() {
    let slide = Slide::Text {
        title: "Literal <title>".into(),
        lines: vec![
            SlideLine {
                text: "<em>literal</em>".into(),
                lead: "A & B".into(),
                bold: true,
                italic: true,
                accent: true,
                ..SlideLine::default()
            },
            line("two", false, false, 0),
            line("three", false, false, 0),
            line("four", false, false, 0),
        ],
    };
    let view = text_slide_view(&slide).unwrap();
    assert_eq!(view.scale, TextScale::Large);
    assert_eq!(view.title, "Literal <title>");
    assert_eq!(view.lines[0].line.text, "<em>literal</em>");
    assert_eq!(view.lines[0].line.lead, "A & B");
    let styled = view.lines[0].line;
    assert!(styled.bold && styled.italic && styled.accent);
    assert_eq!(view.lines[0].marker, None);
}

#[test]
fn does_not_create_text_lines_for_other_slide_kinds() {
    let slide = Slide::Title {
        title: "A title".into(),
        subtitle: "".into(),
        label: "".into(),
    };
    assert!(text_slide_view(&slide).is_none());
}
