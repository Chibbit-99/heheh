use scterra::confirm_button::{ARIA_LIVE, CONFIRM_WINDOW, ConfirmButton, Press};
use std::time::Duration;
#[test]
fn two_presses_confirm_once_then_rearm() {
    let mut b = ConfirmButton::default();
    let first = Duration::from_secs(100);
    let second = first + CONFIRM_WINDOW - Duration::from_millis(1);
    assert_eq!(b.label(first, "Clear data", None), "Clear data");
    assert_eq!(ARIA_LIVE, "polite");
    assert_eq!(b.press(first), Press::Ask);
    assert_eq!(b.label(first, "Clear data", None), "Are you sure?");
    assert_eq!(b.press(second), Press::Confirm);
    assert_eq!(b.label(second, "Clear data", None), "Clear data");
    assert_eq!(b.press(second), Press::Ask);
}
#[test]
fn exact_deadline_expires() {
    let mut b = ConfirmButton::default();
    let first = Duration::from_secs(100);
    let deadline = first + CONFIRM_WINDOW;
    b.press(first);
    assert_eq!(b.label(first, "Remove", Some("Remove it?")), "Remove it?");
    assert!(!b.is_asking(deadline));
    assert_eq!(b.label(deadline, "Remove", None), "Remove");
    assert_eq!(b.press(deadline), Press::Ask);
    assert_eq!(b.press(deadline + Duration::from_secs(1)), Press::Confirm);
}
#[test]
fn blur_and_backward_time_do_not_confirm() {
    let mut b = ConfirmButton::default();
    let first = Duration::from_secs(1);
    b.press(first);
    b.blur();
    assert!(!b.is_asking(first));
    assert_eq!(b.press(first), Press::Ask);
    assert_eq!(b.press(Duration::ZERO), Press::Ask);
}
