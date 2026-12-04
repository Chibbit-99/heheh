use scterra::chime::{ChimeSound, Tone, Wave, chime_schedule};

fn tone(
    frequency_hz: u16,
    start_ms: u16,
    attack_end_ms: u16,
    release_end_ms: u16,
    stop_ms: u16,
) -> Tone {
    Tone {
        frequency_hz,
        start_ms,
        attack_end_ms,
        release_end_ms,
        stop_ms,
    }
}

#[test]
fn accepts_only_the_original_sound_names() {
    for (name, sound) in [
        ("none", ChimeSound::None),
        ("chime", ChimeSound::Chime),
        ("bell", ChimeSound::Bell),
        ("soft", ChimeSound::Soft),
    ] {
        assert_eq!(ChimeSound::parse(name), Some(sound));
    }
    for bad in ["", "Bell", " chime", "beep"] {
        assert_eq!(ChimeSound::parse(bad), None);
    }
}

#[test]
fn chime_uses_the_original_rising_sine_notes_and_envelope() {
    let schedule = chime_schedule(ChimeSound::Chime, 80.0).unwrap();
    assert_eq!(schedule.wave, Wave::Sine);
    assert_eq!(
        schedule.tones,
        [
            tone(784, 20, 35, 920, 970),
            tone(1175, 200, 215, 1300, 1350)
        ]
    );
    assert!((schedule.peak_gain_per_voice - 0.1001).abs() < 1e-12);
    assert_eq!(schedule.floor_gain, 0.0001);
}

#[test]
fn bell_has_three_triangle_voices_and_caps_peak_volume() {
    let full = chime_schedule(ChimeSound::Bell, 100.0).unwrap();
    assert_eq!(chime_schedule(ChimeSound::Bell, 150.0).unwrap(), full);
    assert_eq!(full.wave, Wave::Triangle);
    assert_eq!(
        full.tones,
        [
            tone(659, 20, 35, 1620, 1670),
            tone(1318, 20, 35, 920, 970),
            tone(1976, 20, 35, 520, 570)
        ]
    );
    assert!((full.peak_gain_per_voice - (0.25 / 3.0 + 0.0001)).abs() < 1e-12);
}

#[test]
fn soft_uses_two_falling_sine_notes() {
    let schedule = chime_schedule(ChimeSound::Soft, 10.0).unwrap();
    assert_eq!(schedule.wave, Wave::Sine);
    assert_eq!(
        schedule.tones,
        [tone(523, 20, 35, 720, 770), tone(392, 240, 255, 1140, 1190)]
    );
    assert!((schedule.peak_gain_per_voice - 0.0126).abs() < 1e-12);
}

#[test]
fn muted_or_invalid_requests_schedule_no_tones() {
    use scterra::chime::chime_playback_script;

    assert_eq!(chime_schedule(ChimeSound::None, 80.0), None);
    assert_eq!(chime_playback_script(ChimeSound::None, 80.0), None);
    for volume in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(chime_schedule(ChimeSound::Chime, volume), None);
        assert_eq!(chime_playback_script(ChimeSound::Chime, volume), None);
    }

    let script = chime_playback_script(ChimeSound::Bell, 80.0).unwrap();
    assert!(script.contains("osc.type = 'triangle'"));
    assert!(script.contains("[659,0.02,0.035,1.62,1.67]"));
    assert!(script.contains("ctx.state === 'suspended'"));
    assert_eq!(ChimeSound::Bell.as_str(), "bell");
    assert_eq!(Wave::Sine.as_str(), "sine");
}
