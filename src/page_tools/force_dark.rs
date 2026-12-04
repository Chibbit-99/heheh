pub const DARK_CSS: &str = r#"
html { filter: invert(1) hue-rotate(180deg) contrast(0.9) !important; background: #fff !important; }
img, video, picture, canvas, iframe, embed, object, svg image, [style*="background-image"] {
  filter: contrast(1.111) hue-rotate(180deg) invert(1) !important;
}
picture img, picture video { filter: none !important; }
"#;

pub const SAMPLE_POINTS: [(f64, f64); 9] = [
    (0.5, 0.5),
    (0.25, 0.25),
    (0.75, 0.25),
    (0.25, 0.75),
    (0.75, 0.75),
    (0.5, 0.08),
    (0.5, 0.92),
    (0.08, 0.5),
    (0.92, 0.5),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub opacity: f64,
}

impl Color {
    pub fn luminance(self) -> Option<f64> {
        (self.opacity >= 0.5)
            .then_some((0.2126 * self.red + 0.7152 * self.green + 0.0722 * self.blue) / 255.0)
    }
}

#[derive(Default)]
pub struct PaintSample {
    pub backdrop: Option<Color>,
    pub text: Option<Color>,
    pub points: Vec<Option<Color>>,
    pub declares_dark: bool,
    pub declares_light: bool,
    pub prefers_dark: bool,
}

impl PaintSample {
    pub fn already_dark(&self) -> bool {
        let canvas = if self.declares_dark && (self.prefers_dark || !self.declares_light) {
            0.1
        } else {
            1.0
        };
        let backdrop = self.backdrop.and_then(Color::luminance).unwrap_or(canvas);
        if self.points.is_empty() {
            return backdrop < 0.45;
        }
        let dark = self
            .points
            .iter()
            .filter(|paint| paint.and_then(Color::luminance).unwrap_or(backdrop) < 0.45)
            .count();
        dark > self.points.len() - dark
            || (dark > 0
                && self
                    .text
                    .and_then(Color::luminance)
                    .is_some_and(|text| text > 0.75))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DarkUpdate {
    Apply,
    Remove,
    Keep,
}

pub fn dark_update(
    url: &url::Url,
    preference: bool,
    sample: Option<&PaintSample>,
    applied: bool,
) -> DarkUpdate {
    let wanted = preference
        && matches!(url.scheme(), "https" | "http" | "file")
        && sample.is_some_and(|sample| !sample.already_dark());
    match (wanted, applied) {
        (true, false) => DarkUpdate::Apply,
        (false, true) => DarkUpdate::Remove,
        _ => DarkUpdate::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn already_dark_covers_declared_canvas_opacity_and_bright_text_fallbacks() {
        assert_eq!(SAMPLE_POINTS.len(), 9);
        let transparent_black = Color {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            opacity: 0.49,
        };
        assert_eq!(transparent_black.luminance(), None);

        // Declares dark without light -> dark canvas fallback (0.1) even with empty sample points.
        let declared_dark = PaintSample {
            declares_dark: true,
            declares_light: false,
            ..PaintSample::default()
        };
        assert!(declared_dark.already_dark());

        // Declares both light and dark without prefers_dark -> light canvas (1.0).
        let dual_light = PaintSample {
            declares_dark: true,
            declares_light: true,
            prefers_dark: false,
            ..PaintSample::default()
        };
        assert!(!dual_light.already_dark());

        // Single dark sample point + bright body text (> 0.75) counts as already dark.
        let dark_point = Color {
            red: 20.0,
            green: 20.0,
            blue: 20.0,
            opacity: 1.0,
        };
        let white = Color {
            red: 250.0,
            green: 250.0,
            blue: 250.0,
            opacity: 1.0,
        };
        let mut points = vec![Some(white); 9];
        points[0] = Some(dark_point);
        let hero_dark = PaintSample {
            text: Some(white),
            points,
            ..PaintSample::default()
        };
        assert!(hero_dark.already_dark());

        // Internal sc:// pages are never force-darkened, and applied styles are removed.
        let internal = url::Url::parse("sc://settings/").unwrap();
        assert_eq!(
            dark_update(&internal, true, Some(&dual_light), true),
            DarkUpdate::Remove
        );
        assert_eq!(
            dark_update(&internal, true, Some(&dual_light), false),
            DarkUpdate::Keep
        );
    }
}
