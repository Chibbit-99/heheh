use scterra::ui_notice::{Action, CSS, Dismiss, Notice, Tone, render};

fn notice<'a>() -> Notice<'a> {
    Notice {
        tone: Tone::default(),
        text: "Nothing changed.",
        icon_paths: &[],
        action: None,
        dismiss: None,
    }
}

#[test]
fn plain_information_is_a_note_without_optional_elements() {
    let html = render(notice());
    assert_eq!(
        html,
        r#"<div class="sc-notice" role="note"><span class="sc-notice__body">Nothing changed.</span></div>"#
    );
}

#[test]
fn problem_is_an_alert_with_decorative_icon_action_and_default_dismiss_label() {
    let html = render(Notice {
        tone: Tone::Problem,
        icon_paths: &["M1 1L2 2"],
        action: Some(Action {
            id: "retry",
            label: "Retry",
        }),
        dismiss: Some(Dismiss {
            id: "close",
            label: None,
        }),
        ..notice()
    });
    assert!(html.contains(r#"class="sc-notice sc-notice--problem" role="alert""#));
    assert!(html.contains(r#"class="sc-notice__icon" aria-hidden="true""#));
    assert!(html.contains(r#"<path d="M1 1L2 2"/>"#));
    assert!(html.contains(r#"data-notice-action="retry">Retry</button>"#));
    assert!(html.contains(r#"aria-label="Close this note" data-notice-dismiss="close""#));
    assert!(CSS.contains("var(--sc-danger)"));
}

#[test]
fn user_visible_text_ids_and_icon_paths_are_escaped() {
    let html = render(Notice {
        text: "<untrusted>&",
        icon_paths: &["\"><fake>"],
        action: Some(Action {
            id: "<action>",
            label: "A & B",
        }),
        dismiss: Some(Dismiss {
            id: "'close",
            label: Some("\"Dismiss\""),
        }),
        ..notice()
    });
    assert!(html.contains("&lt;untrusted&gt;&amp;"));
    assert!(html.contains(r#"<path d="&quot;&gt;&lt;fake&gt;"/>"#));
    assert!(html.contains(r#"data-notice-action="&lt;action&gt;">A &amp; B"#));
    assert!(html.contains(r#"aria-label="&quot;Dismiss&quot;" data-notice-dismiss="&#39;close""#));
    assert!(!html.contains("<fake>"));
}
