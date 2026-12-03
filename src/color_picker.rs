//! Color conversion and input state for the original in-page color picker.
//! Widget rendering, pointer capture, and persistence are separate.

pub const PRESETS: [&str; 8] = [
    "#111827", "#1f2937", "#334155", "#0f3d3e", "#3b1f47", "#7c2d12", "#e5e7eb", "#f5efe6",
];
const ARROW_STEP: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    hue: f64,
    saturation: f64,
    brightness: f64,
}

impl Hsv {
    pub fn new(hue: f64, saturation: f64, brightness: f64) -> Option<Self> {
        ((0.0..=360.0).contains(&hue)
            && (0.0..=1.0).contains(&saturation)
            && (0.0..=1.0).contains(&brightness))
        .then_some(Self {
            hue,
            saturation,
            brightness,
        })
    }

    pub fn hue(self) -> f64 {
        self.hue
    }

    pub fn saturation(self) -> f64 {
        self.saturation
    }

    pub fn brightness(self) -> f64 {
        self.brightness
    }
}

pub fn hex_to_hsv(hex: &str) -> Option<Hsv> {
    if !hex.starts_with('#')
        || hex.len() != 7
        || !hex.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
    {
        return None;
    }

    let channel = |i| u8::from_str_radix(&hex[i..i + 2], 16).expect("validated hex") as f64 / 255.0;
    let [r, g, b] = [1, 3, 5].map(channel);
    let max = r.max(g).max(b);
    let range = max - r.min(g).min(b);
    let turn = if range == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / range + 6.0) % 6.0
    } else if max == g {
        (b - r) / range + 2.0
    } else {
        (r - g) / range + 4.0
    };

    Hsv::new(turn * 60.0, if max == 0.0 { 0.0 } else { range / max }, max)
}

pub fn hsv_to_hex(hsv: Hsv) -> String {
    let channel = |n: f64| {
        let k = (n + hsv.hue / 60.0) % 6.0;
        ((hsv.brightness - hsv.brightness * hsv.saturation * k.min(4.0 - k).clamp(0.0, 1.0))
            * 255.0)
            .round() as u8
    };
    let [r, g, b] = [5.0, 3.0, 1.0].map(channel);
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorPicker {
    hsv: Hsv,
    color: String,
    draft: Option<String>,
}

impl ColorPicker {
    pub fn new(value: &str) -> Option<Self> {
        Some(Self {
            hsv: hex_to_hsv(value)?,
            color: value.to_owned(),
            draft: None,
        })
    }

    pub fn hsv(&self) -> Hsv {
        self.hsv
    }

    pub fn color(&self) -> &str {
        &self.color
    }

    pub fn text(&self) -> &str {
        self.draft.as_deref().unwrap_or(self.color())
    }

    pub fn blur(&mut self) {
        self.draft = None;
    }

    /// Records invalid partial input as a draft, but only commits complete hex.
    pub fn type_hex(&mut self, value: &str) -> Option<&str> {
        let text =
            value.trim_matches(|c: char| (c.is_whitespace() && c != '\u{0085}') || c == '\u{feff}');
        self.draft = Some(text.to_owned());
        self.hsv = hex_to_hsv(text)?;
        self.color = text.to_ascii_lowercase();
        Some(self.color())
    }

    pub fn choose_preset(&mut self, index: usize) -> Option<&str> {
        let color = *PRESETS.get(index)?;
        self.hsv = hex_to_hsv(color).expect("valid preset");
        self.color = color.to_owned();
        self.draft = None;
        Some(self.color())
    }

    pub fn set_hue(&mut self, hue: f64) -> Option<&str> {
        self.hsv = Hsv::new(hue, self.hsv.saturation, self.hsv.brightness)?;
        Some(self.commit_hsv())
    }

    pub fn pick_point(&mut self, x: f64, y: f64, rect: Rect) -> Option<&str> {
        if ![x, y, rect.left, rect.top, rect.width, rect.height]
            .iter()
            .all(|v| v.is_finite())
            || rect.width <= 0.0
            || rect.height <= 0.0
        {
            return None;
        }
        self.hsv.saturation = ((x - rect.left) / rect.width).clamp(0.0, 1.0);
        self.hsv.brightness = (1.0 - (y - rect.top) / rect.height).clamp(0.0, 1.0);
        Some(self.commit_hsv())
    }

    pub fn step(&mut self, arrow: Arrow) -> &str {
        let (s, v) = match arrow {
            Arrow::Left => (-ARROW_STEP, 0.0),
            Arrow::Right => (ARROW_STEP, 0.0),
            Arrow::Up => (0.0, ARROW_STEP),
            Arrow::Down => (0.0, -ARROW_STEP),
        };
        self.hsv.saturation = (self.hsv.saturation + s).clamp(0.0, 1.0);
        self.hsv.brightness = (self.hsv.brightness + v).clamp(0.0, 1.0);
        self.commit_hsv()
    }

    fn commit_hsv(&mut self) -> &str {
        // Keep the HSV directly: reconstructing it from white or black would
        // lose the hue selected by the slider.
        self.color = hsv_to_hex(self.hsv);
        self.draft = None;
        self.color()
    }
}
