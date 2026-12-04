//! Pure accent decisions for the fun flags. Timers, DOM state and audio are
//! deliberately left to the application layer.

use std::time::Duration;

pub const ACCENT_CHROMA: f64 = 0.15;
pub const DAY_REFRESH: Duration = Duration::from_secs(600);
pub const DISCO_REFRESH: Duration = Duration::from_secs(1);
const DISCO_PERIOD_MS: f64 = 120_000.0;
const DAY: [(f64, f64); 7] = [
    (0.0, 265.0),
    (6.0, 320.0),
    (8.0, 30.0),
    (12.0, 200.0),
    (17.0, 60.0),
    (20.0, 300.0),
    (24.0, 265.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentMode {
    Daylight,
    Disco,
}

impl AccentMode {
    pub fn refresh_interval(self) -> Duration {
        match self {
            Self::Daylight => DAY_REFRESH,
            Self::Disco => DISCO_REFRESH,
        }
    }
}

pub fn accent_mode(flags: &[&str], prefers_reduced_motion: bool) -> Option<AccentMode> {
    if flags.contains(&"disco-accent") {
        // Match the reference precedence: when both flags are enabled,
        // reduced motion suppresses disco without falling back to daylight.
        (!prefers_reduced_motion).then_some(AccentMode::Disco)
    } else {
        flags.contains(&"day-cycle").then_some(AccentMode::Daylight)
    }
}

/// Computes the reference linear interpolation for a local decimal hour.
pub fn hue_at(hour: f64) -> Option<u16> {
    if !(0.0..24.0).contains(&hour) {
        return None;
    }
    for window in DAY.windows(2) {
        let [(from_hour, from_hue), (to_hour, to_hue)] = [window[0], window[1]];
        if hour < to_hour {
            let hue = from_hue + ((to_hue - from_hue) * (hour - from_hour)) / (to_hour - from_hour);
            return Some(hue.round() as u16);
        }
    }
    None
}

/// Paints only from the local clock's hour and minute, like the original.
pub fn daylight_hue(hour: u8, minute: u8) -> Option<u16> {
    if minute >= 60 {
        return None;
    }
    hue_at(f64::from(hour) + f64::from(minute) / 60.0)
}

/// One turn every two minutes, based on wall-clock Unix milliseconds.
pub fn disco_hue(unix_ms: u64) -> u16 {
    (((unix_ms as f64 / DISCO_PERIOD_MS) % 1.0) * 360.0).round() as u16
}

pub fn valid_flag_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn root_flag_attributes<'a>(flags: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    flags
        .into_iter()
        .filter(|flag| valid_flag_id(flag) && seen.insert(*flag))
        .map(|flag| format!("data-flag-{flag}"))
        .collect()
}

pub const FUN_FLAGS_CSS: &str = r#"
.sc-aurora, .sc-sparkles, .sc-snow, .sc-stars { display: none; }
html[data-flag-retro-screen] body::after {
  content: '';
  position: fixed;
  inset: 0;
  z-index: 9999;
  pointer-events: none;
  background:
    repeating-linear-gradient(to bottom, oklch(0 0 0 / 0.07) 0 1px, transparent 1px 3px),
    radial-gradient(ellipse at center, transparent 62%, oklch(0 0 0 / 0.14));
}
html[data-flag-wobbly-tabs] [role='tab']:hover {
  animation: sc-wobble 0.45s ease-out;
}
@keyframes sc-wobble {
  25% { rotate: -1.4deg; }
  60% { rotate: 1deg; }
  85% { rotate: -0.4deg; }
}
html[data-flag-site-colours] .sc-site-tint {
  background: color-mix(in oklab, var(--sc-site-colour, transparent) 24%, transparent);
}
html[data-flag-rainbow-loading] .sc-tab-spinner {
  border-color: oklch(0.7 0.18 20) oklch(0.75 0.16 90) oklch(0.7 0.15 160) oklch(0.65 0.18 260);
}
html[data-flag-squishy-buttons] button:active:not(:disabled) {
  scale: 0.93;
  transition: scale 80ms ease-out;
}
html[data-flag-typewriter] {
  --sc-font-sans: var(--sc-font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
  font-family: var(--sc-font-mono, ui-monospace, SFMono-Regular, Menlo, monospace);
}
@media (prefers-reduced-motion: reduce) {
  html[data-flag-wobbly-tabs] [role='tab']:hover,
  html[data-flag-aurora] .sc-aurora,
  html[data-flag-snowfall] .sc-snow,
  html[data-flag-starry-night] .sc-stars,
  .sc-sparkles i {
    animation: none;
  }
}
"#;

/// Builds a self-contained DOM + CSS custom-property updater matching
/// `applyFunFlags(flags)` in `funFlags.ts`.
pub fn apply_fun_flags_script(flags: &[&str]) -> String {
    let clean: Vec<&str> = flags
        .iter()
        .copied()
        .filter(|id| valid_flag_id(id))
        .collect();
    let serialized = serde_json::to_string(&clean).unwrap_or_else(|_| "[]".into());
    format!(
        r#"(() => {{
  const flags = {serialized};
  const root = document.documentElement;
  for (const attr of Array.from(root.attributes)) {{
    if (attr.name.startsWith('data-flag-')) root.removeAttribute(attr.name);
  }}
  for (const flag of flags) root.setAttribute('data-flag-' + flag, '');
  if (window.__scFunFlagsTimer) {{ clearInterval(window.__scFunFlagsTimer); window.__scFunFlagsTimer = 0; }}
  const DAY = [[0,265],[6,320],[8,30],[12,200],[17,60],[20,300],[24,265]];
  const hueAt = (hour) => {{
    const end = DAY.findIndex(([at]) => at > hour);
    const [fh, fv] = DAY[end - 1];
    const [th, tv] = DAY[end];
    return Math.round(fv + ((tv - fv) * (hour - fh)) / (th - fh));
  }};
  if (flags.includes('disco-accent')) {{
    if (!window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {{
      const paint = () => {{
        root.style.setProperty('--sc-hue', String(Math.round(((Date.now() / 120000) % 1) * 360)));
        root.style.setProperty('--sc-chroma', '0.15');
      }};
      paint();
      window.__scFunFlagsTimer = setInterval(paint, 1000);
    }}
  }} else if (flags.includes('day-cycle')) {{
    const paint = () => {{
      const now = new Date();
      root.style.setProperty('--sc-hue', String(hueAt(now.getHours() + now.getMinutes() / 60)));
      root.style.setProperty('--sc-chroma', '0.15');
    }};
    paint();
    window.__scFunFlagsTimer = setInterval(paint, 600000);
  }}
}})()"#
    )
}

/// Builds the `clack()` high-passed noise-burst script from `funFlags.ts` for
/// `clicky-keys` typing feedback in the address bar.
pub fn clack_script() -> &'static str {
    r#"(() => {
  try {
    if (!document.documentElement.hasAttribute('data-flag-clicky-keys')) return;
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    const ctx = (window.__scClackCtx ??= new Ctx());
    if (ctx.state === 'suspended') void ctx.resume();
    let tick = window.__scClackTick;
    if (!tick) {
      tick = ctx.createBuffer(1, Math.round(ctx.sampleRate * 0.004), ctx.sampleRate);
      const data = tick.getChannelData(0);
      for (let i = 0; i < data.length; i++) data[i] = (Math.random() * 2 - 1) * Math.exp(-i / (data.length * 0.25));
      window.__scClackTick = tick;
    }
    const source = ctx.createBufferSource();
    const filter = ctx.createBiquadFilter();
    const gain = ctx.createGain();
    source.buffer = tick;
    filter.type = 'highpass';
    filter.frequency.value = 1800;
    gain.gain.value = 0.035;
    source.connect(filter).connect(gain).connect(ctx.destination);
    source.start();
  } catch {}
})()"#
}
