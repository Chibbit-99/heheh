use scterra::ui_tooltip::{CSS, Event, SHOW_DELAY, SKIP_WINDOW, Side, Timing, Transition, render};
use std::time::Duration;

fn t(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn pointer_waits_exactly_500_ms_and_only_shows_once() {
    let mut timing = Timing::default();
    assert_eq!(SHOW_DELAY, t(500));
    assert_eq!(
        timing.event(1, Event::PointerEnter, t(1000)),
        Transition::default()
    );
    assert_eq!(timing.poll(t(1499)), Transition::default());
    assert_eq!(timing.poll(t(1500)).show, Some(1));
    assert_eq!(timing.poll(t(2000)), Transition::default());
}

#[test]
fn leaving_hiding_or_unmounting_before_show_never_unlocks_skip() {
    for event in [
        Event::PointerLeave,
        Event::PointerDown,
        Event::Blur,
        Event::Unmount,
    ] {
        let mut timing = Timing::default();
        timing.event(1, Event::PointerEnter, t(1000));
        assert_eq!(timing.event(1, event, t(1100)), Transition::default());
        assert_eq!(
            timing.event(2, Event::PointerEnter, t(1200)),
            Transition::default()
        );
        assert_eq!(timing.poll(t(1500)), Transition::default());
        assert_eq!(timing.poll(t(1700)).show, Some(2));
    }
}

#[test]
fn only_a_visible_hide_enables_skip_and_300_ms_is_exclusive() {
    assert_eq!(SKIP_WINDOW, t(300));
    let after_hide = |wait: u64| {
        let mut timing = Timing::default();
        timing.event(1, Event::PointerEnter, t(1000));
        assert_eq!(timing.poll(t(1500)).show, Some(1));
        assert_eq!(timing.event(1, Event::PointerDown, t(1600)).hide, Some(1));
        timing.event(2, Event::PointerEnter, t(1600 + wait))
    };
    assert_eq!(after_hide(299).show, Some(2));
    assert_eq!(after_hide(300), Transition::default());
}

#[test]
fn only_visible_focus_schedules_and_blur_hides() {
    let mut timing = Timing::default();
    timing.event(1, Event::FocusNotVisible, t(1000));
    assert!(timing.poll(t(2000)).show.is_none());
    timing.event(1, Event::FocusVisible, t(2100));
    timing.event(1, Event::PointerEnter, t(2200));
    assert_eq!(timing.poll(t(2600)).show, Some(1));
    assert_eq!(timing.event(1, Event::Blur, t(2700)).hide, Some(1));
}

#[test]
fn stale_target_events_never_cancel_or_revive_the_current_tip() {
    let mut timing = Timing::default();
    timing.event(1, Event::PointerEnter, t(1000));
    timing.event(2, Event::PointerEnter, t(1100));
    timing.event(1, Event::Unmount, t(1400));
    assert_eq!(timing.poll(t(1500)), Transition::default());
    assert_eq!(timing.poll(t(1600)).show, Some(2));
    assert_eq!(
        timing.event(3, Event::FocusVisible, t(1700)),
        Transition {
            hide: Some(2),
            show: Some(3)
        }
    );
    assert_eq!(
        timing.event(2, Event::PointerLeave, t(1800)),
        Transition::default()
    );
    assert_eq!(timing.event(3, Event::Unmount, t(1900)).hide, Some(3));
}

#[test]
fn bubble_has_passive_semantics_and_escaped_optional_shortcut() {
    let html = render("\"tip", "<Open>", Some("Ctrl & T"), Side::default());
    assert!(html.contains(r#"role="tooltip" data-side="bottom" data-offset="6" id="&quot;tip""#));
    assert!(html.contains("&lt;Open&gt;<kbd>Ctrl &amp; T</kbd>"));
    assert!(!html.contains("tabindex"));
    assert!(CSS.contains("pointer-events:none"));
    let no_shortcut = render("tip", "Open", Some(""), Side::Left);
    assert!(no_shortcut.contains(r#"data-side="left""#));
    assert!(!no_shortcut.contains("<kbd>"));
}
