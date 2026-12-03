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
