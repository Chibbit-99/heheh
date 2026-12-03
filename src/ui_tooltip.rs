//! Clock-injected hosted-tooltip state and a passive, escaped tooltip bubble.

use crate::spinner::push_escaped;
use std::time::Duration;

pub const SHOW_DELAY: Duration = Duration::from_millis(500);
pub const SKIP_WINDOW: Duration = Duration::from_millis(300);
pub const OFFSET_PX: u8 = 6;
pub const CSS: &str = r#"
.sc-tooltip-bubble { display:flex; align-items:center; gap:.5rem; white-space:nowrap; pointer-events:none;
    border-radius:var(--sc-radius-md); background:var(--sc-surface); color:var(--sc-text);
    font-size:var(--sc-text-xs); padding:.25rem .5rem; box-shadow:var(--sc-shadow-2); }
.sc-tooltip-bubble kbd { font-family:var(--sc-font-sans); font-size:var(--sc-text-2xs); color:var(--sc-text-faint); }
"#;

pub type Target = u64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    PointerEnter,
    PointerLeave,
    PointerDown,
    FocusVisible,
    FocusNotVisible,
    Blur,
    Unmount,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Transition {
    /// A host should process hide before show if both are present.
    pub hide: Option<Target>,
    pub show: Option<Target>,
}

#[derive(Debug, Default)]
pub struct Timing {
    pending: Option<(Target, Duration)>,
    visible: Option<Target>,
    last_hidden_at: Option<Duration>,
}

impl Timing {
    /// All event and poll timestamps must come from the same monotonic clock.
    pub fn event(&mut self, target: Target, event: Event, now: Duration) -> Transition {
        match event {
            Event::PointerEnter | Event::FocusVisible => self.start(target, now),
            Event::FocusNotVisible => Transition::default(),
            Event::PointerLeave | Event::PointerDown | Event::Blur | Event::Unmount => {
                if self.pending.is_some_and(|(waiting, _)| waiting == target) {
                    self.pending = None;
                }
                if self.visible == Some(target) {
                    self.visible = None;
                    self.last_hidden_at = Some(now);
                    Transition {
                        hide: Some(target),
                        show: None,
                    }
                } else {
                    Transition::default()
                }
            }
        }
    }

    /// An external timer may poll this, but it never completes a canceled or replaced request.
    pub fn poll(&mut self, now: Duration) -> Transition {
        let Some((target, since)) = self.pending else {
            return Transition::default();
        };
        if now
            .checked_sub(since)
            .is_some_and(|elapsed| elapsed >= SHOW_DELAY)
        {
            self.pending = None;
            self.visible = Some(target);
            Transition {
                hide: None,
                show: Some(target),
            }
        } else {
            Transition::default()
        }
    }

    fn start(&mut self, target: Target, now: Duration) -> Transition {
        // Pointer entry plus keyboard-focus signals must not create stale, duplicate timers.
        if self.visible == Some(target)
            || self.pending.is_some_and(|(waiting, _)| waiting == target)
        {
            return Transition::default();
        }
        let hide = self.visible.take();
        if hide.is_some() {
            self.last_hidden_at = Some(now);
        }
        self.pending = None;
        let show = if self
            .last_hidden_at
            .and_then(|since| now.checked_sub(since))
            .is_some_and(|elapsed| elapsed < SKIP_WINDOW)
        {
            self.visible = Some(target);
            Some(target)
        } else {
            self.pending = Some((target, now));
            None
        };
        Transition { hide, show }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Side {
    Top,
    #[default]
    Bottom,
    Left,
    Right,
}

/// Side and offset are presentation hints; the caller owns overlay placement and aria-describedby.
pub fn render(id: &str, label: &str, shortcut: Option<&str>, side: Side) -> String {
    let side = match side {
        Side::Top => "top",
        Side::Bottom => "bottom",
        Side::Left => "left",
        Side::Right => "right",
    };
    let mut html = format!(
        r#"<div class="sc-tooltip-bubble" role="tooltip" data-side="{side}" data-offset="{OFFSET_PX}" id=""#
    );
    push_escaped(&mut html, id);
    html.push_str("\">");
    push_escaped(&mut html, label);
    if let Some(shortcut) = shortcut.filter(|value| !value.is_empty()) {
        html.push_str("<kbd>");
        push_escaped(&mut html, shortcut);
        html.push_str("</kbd>");
    }
    html.push_str("</div>");
    html
}
