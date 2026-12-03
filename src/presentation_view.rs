//! Passive slide cursor and text presentation; no rendering or native actions.

use crate::reports::slides::{Slide, SlideLine};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlideNavigation {
    Next,
    Previous,
    First,
    Last,
}

/// Interpret only slide movement. Native close/fullscreen and other shortcuts
/// belong to the caller, not the presentation model.
pub fn navigation_key(key: &str) -> Option<SlideNavigation> {
    match key {
        "ArrowRight" | "ArrowDown" | "PageDown" | " " => Some(SlideNavigation::Next),
        "ArrowLeft" | "ArrowUp" | "PageUp" => Some(SlideNavigation::Previous),
        "Home" => Some(SlideNavigation::First),
        "End" => Some(SlideNavigation::Last),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PresentationCursor {
    index: usize,
    count: usize,
}

impl PresentationCursor {
    pub fn new(count: usize) -> Self {
        Self { index: 0, count }
    }

    pub fn set_slide_count(&mut self, count: usize) {
        self.count = count;
        self.index = self.index.min(count.saturating_sub(1));
    }

    pub fn index(&self) -> Option<usize> {
        (self.count > 0).then_some(self.index)
    }

    pub fn can_go_previous(&self) -> bool {
        self.index > 0
    }

    pub fn can_go_next(&self) -> bool {
        self.index < self.count.saturating_sub(1)
    }

    pub fn status_label(&self) -> String {
        self.index().map_or_else(
            || "No slides".into(),
            |index| format!("Slide {} of {}", index + 1, self.count),
        )
    }

    /// Returns whether the selected slide changed.
    pub fn navigate(&mut self, navigation: SlideNavigation) -> bool {
        let last = self.count.saturating_sub(1);
        let next = match navigation {
            SlideNavigation::Next => self.index.saturating_add(1).min(last),
            SlideNavigation::Previous => self.index.saturating_sub(1),
            SlideNavigation::First => 0,
            SlideNavigation::Last => last,
        };
        let changed = next != self.index;
        self.index = next;
        changed
    }

    /// Returns whether this key is a slide-navigation key, even at a boundary.
    pub fn handle_key(&mut self, key: &str) -> bool {
        if let Some(navigation) = navigation_key(key) {
            self.navigate(navigation);
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineMarker {
    Bullet,
    Number(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextScale {
    Standard,
    Large,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PresentedLine<'a> {
    pub line: &'a SlideLine,
    pub marker: Option<LineMarker>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextSlideView<'a> {
    pub title: &'a str,
    pub scale: TextScale,
    pub lines: Vec<PresentedLine<'a>>,
}

/// Project a generated text slide as labels, markers and borrowed plain text.
/// Other slide kinds already have their own structured data.
pub fn text_slide_view(slide: &Slide) -> Option<TextSlideView<'_>> {
    let Slide::Text { title, lines } = slide else {
        return None;
    };
    let scale = if lines.len() <= 4 {
        TextScale::Large
    } else {
        TextScale::Standard
    };
    let mut number = 0;
    let lines = lines
        .iter()
        .map(|line| {
            let marker = if line.numbered {
                number += 1;
                Some(LineMarker::Number(number))
            } else {
                // An indented follow-up does not end the parent numbered list.
                if line.level != 1 {
                    number = 0;
                }
                line.bullet.then_some(LineMarker::Bullet)
            };
            PresentedLine { line, marker }
        })
        .collect();
    Some(TextSlideView {
        title,
        scale,
        lines,
    })
}
