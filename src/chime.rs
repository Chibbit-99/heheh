//! Pure oscillator schedule for the focus timer's completion chime.
//! The application owns playback and should keep its visual notification if
//! the host cannot play audio.

const LEAD_MS: u16 = 20;
const ATTACK_MS: u16 = 15;
const TAIL_MS: u16 = 50;
const FLOOR_GAIN: f64 = 0.0001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChimeSound {
    None,
    Chime,
    Bell,
    Soft,
}

impl ChimeSound {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "chime" => Some(Self::Chime),
            "bell" => Some(Self::Bell),
            "soft" => Some(Self::Soft),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Chime => "chime",
            Self::Bell => "bell",
            Self::Soft => "soft",
        }
    }

    fn preset(self) -> Option<(Wave, &'static [Note])> {
        match self {
            Self::None => None,
            Self::Chime => Some((Wave::Sine, &[(784, 0, 900), (1175, 180, 1100)])),
            Self::Bell => Some((
                Wave::Triangle,
                &[(659, 0, 1600), (1318, 0, 900), (1976, 0, 500)],
            )),
            Self::Soft => Some((Wave::Sine, &[(523, 0, 700), (392, 220, 900)])),
        }
    }
}

// Frequency in Hz, note offset in ms, note length in ms.
type Note = (u16, u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
}

impl Wave {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Triangle => "triangle",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub frequency_hz: u16,
    /// Milliseconds relative to the audio host's current time.
    pub start_ms: u16,
    pub attack_end_ms: u16,
    pub release_end_ms: u16,
    pub stop_ms: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChimeSchedule {
    pub wave: Wave,
    /// Each voice starts and returns to this nonzero gain because the
    /// reference gain envelope uses exponential ramps.
    pub floor_gain: f64,
    pub peak_gain_per_voice: f64,
    pub tones: Vec<Tone>,
}

pub fn chime_schedule(sound: ChimeSound, volume: f64) -> Option<ChimeSchedule> {
    if !volume.is_finite() || volume <= 0.0 {
        return None;
    }

    let (wave, notes) = sound.preset()?;
    let peak = (volume / 100.0).min(1.0) * 0.25;
    Some(ChimeSchedule {
        wave,
        floor_gain: FLOOR_GAIN,
        peak_gain_per_voice: peak / notes.len() as f64 + FLOOR_GAIN,
        tones: notes
            .iter()
            .map(|&(frequency_hz, offset_ms, length_ms)| {
                let start_ms = LEAD_MS + offset_ms;
                let release_end_ms = start_ms + length_ms;
                Tone {
                    frequency_hz,
                    start_ms,
                    attack_end_ms: start_ms + ATTACK_MS,
                    release_end_ms,
                    stop_ms: release_end_ms + TAIL_MS,
                }
            })
            .collect(),
    })
}

/// Builds a self-contained WebAudio synthesis script matching `chime.ts` for
/// execution in a Chromium `Frame` (`execute_java_script`). Returns `None` when
/// muted (`ChimeSound::None`) or `volume <= 0`.
pub fn chime_playback_script(sound: ChimeSound, volume: f64) -> Option<String> {
    let schedule = chime_schedule(sound, volume)?;
    let wave = schedule.wave.as_str();
    let floor = schedule.floor_gain;
    let peak = schedule.peak_gain_per_voice;
    let tones = schedule
        .tones
        .iter()
        .map(|tone| {
            format!(
                "[{},{},{},{},{}]",
                tone.frequency_hz,
                f64::from(tone.start_ms) / 1000.0,
                f64::from(tone.attack_end_ms) / 1000.0,
                f64::from(tone.release_end_ms) / 1000.0,
                f64::from(tone.stop_ms) / 1000.0,
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    Some(format!(
        "(() => {{ try {{ const Ctx = window.AudioContext || window.webkitAudioContext; if (!Ctx) return; const ctx = (window.__scChimeCtx ??= new Ctx()); if (ctx.state === 'suspended') void ctx.resume(); const base = ctx.currentTime; for (const [hz, at, attack, release, stop] of [{tones}]) {{ const osc = ctx.createOscillator(); const gain = ctx.createGain(); osc.type = '{wave}'; osc.frequency.value = hz; gain.gain.setValueAtTime({floor}, base + at); gain.gain.exponentialRampToValueAtTime({peak}, base + attack); gain.gain.exponentialRampToValueAtTime({floor}, base + release); osc.connect(gain).connect(ctx.destination); osc.start(base + at); osc.stop(base + stop); }} }} catch {{}} }})()"
    ))
}
