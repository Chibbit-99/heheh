//! Framework-independent state for the original sidebar resize separator.
//! Native event hooks and their cleanup are owned by the UI adapter.

const KEY_STEP: f64 = 16.0;
const RELEASED_MOVES: u8 = 3;
pub const RESET_TITLE: &str = "Drag to resize. Double-click to reset";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

impl Edge {
    fn sign(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }

    pub const fn position_class(self) -> &'static str {
        match self {
            Self::Left => "-left-0.75",
            Self::Right => "-right-0.75",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeparatorView {
    pub role: &'static str,
    pub aria_orientation: &'static str,
    pub aria_label: String,
    pub aria_valuenow: i32,
    pub aria_valuemin: i32,
    pub aria_valuemax: i32,
    pub tabindex: i32,
    pub title: Option<&'static str>,
    pub edge: Edge,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResizeEffect {
    Preview(f64),
    Commit(f64),
    Dragging(bool),
    Reset,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    start_x: f64,
    start_width: f64,
    latest: f64,
    released_moves: u8,
}

#[derive(Clone, Debug)]
pub struct ResizeHandle {
    edge: Edge,
    width: f64,
    min: f64,
    max: f64,
    can_reset: bool,
    drag: Option<Drag>,
}

impl ResizeHandle {
    /// Inputs are the rendered width and the non-negative layout bounds.
    pub fn new(edge: Edge, width: f64, min: f64, max: f64, can_reset: bool) -> Option<Self> {
        if !width.is_finite()
            || !min.is_finite()
            || !max.is_finite()
            || min < 0.0
            || max < min
            || !(min..=max).contains(&width)
        {
            return None;
        }
        Some(Self {
            edge,
            width,
            min,
            max,
            can_reset,
            drag: None,
        })
    }

    pub fn width(&self) -> f64 {
        self.width
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn pointer_down(&mut self, x: f64) -> Vec<ResizeEffect> {
        if !x.is_finite() {
            return Vec::new();
        }

        let mut effects = self.finish();
        self.drag = Some(Drag {
            start_x: x,
            start_width: self.width,
            latest: self.width,
            released_moves: 0,
        });
        effects.push(ResizeEffect::Dragging(true));
        effects
    }

    /// Call on window pointer moves, not only those targeting the separator.
    pub fn pointer_move(&mut self, x: f64, buttons: u16) -> Vec<ResizeEffect> {
        let Some(drag) = &mut self.drag else {
            return Vec::new();
        };
        if buttons == 0 {
            drag.released_moves += 1;
            // Hiding the page can emit an isolated no-button move. A series
            // of them instead means the release occurred outside the window.
            return if drag.released_moves >= RELEASED_MOVES {
                self.finish()
            } else {
                Vec::new()
            };
        }

        drag.released_moves = 0;
        if !x.is_finite() {
            return Vec::new();
        }
        let width = (drag.start_width + (x - drag.start_x) * self.edge.sign())
            .clamp(self.min, self.max)
            .round();
        drag.latest = width;
        self.width = width;
        vec![ResizeEffect::Preview(width)]
    }

    /// Handles release, cancellation, or removal of the UI handle.
    pub fn finish(&mut self) -> Vec<ResizeEffect> {
        match self.drag.take() {
            Some(drag) => vec![
                ResizeEffect::Commit(drag.latest),
                ResizeEffect::Dragging(false),
            ],
            None => Vec::new(),
        }
    }

    pub fn key_step(&mut self, arrow: Arrow) -> [ResizeEffect; 2] {
        let delta = match arrow {
            Arrow::Left => -KEY_STEP,
            Arrow::Right => KEY_STEP,
        };
        self.width = (self.width + delta * self.edge.sign())
            .clamp(self.min, self.max)
            .round();
        [
            ResizeEffect::Preview(self.width),
            ResizeEffect::Commit(self.width),
        ]
    }

    pub fn double_click(&self) -> Option<ResizeEffect> {
        self.can_reset.then_some(ResizeEffect::Reset)
    }

    pub fn set_width(&mut self, width: f64) {
        if width.is_finite() {
            self.width = width.clamp(self.min, self.max).round();
        }
    }

    pub fn separator_view(&self, label: &str) -> SeparatorView {
        SeparatorView {
            role: "separator",
            aria_orientation: "vertical",
            aria_label: label.into(),
            aria_valuenow: self.width.round() as i32,
            aria_valuemin: self.min.round() as i32,
            aria_valuemax: self.max.round() as i32,
            tabindex: 0,
            title: self.can_reset.then_some(RESET_TITLE),
            edge: self.edge,
            active: self.is_dragging(),
        }
    }
}
