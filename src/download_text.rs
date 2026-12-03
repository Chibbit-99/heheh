#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    Progressing,
    Paused,
    Completed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownloadText {
    pub state: DownloadState,
    pub received_bytes: f64,
    /// Zero indicates an unknown transfer size.
    pub total_bytes: f64,
    pub speed: Option<f64>,
}

fn number_label(value: f64) -> String {
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into();
    }
    if value == 0.0 {
        return "0".into();
    }
    if value.abs() < 1e-6 || value.abs() >= 1e21 {
        let exponent = format!("{value:e}");
        if let Some((coefficient, power)) = exponent.split_once('e') {
            if value.abs() >= 1e21 {
                return format!("{coefficient}e+{power}");
            }
        }
        return exponent;
    }
    value.to_string()
}

fn round_positive(value: f64) -> f64 {
    // Avoid adding 0.5, which can round up to the next integer too soon.
    let down = value.floor();
    if value - down >= 0.5 {
        down + 1.0
    } else {
        down
    }
}

fn one_decimal(value: f64) -> String {
    // Match Number.toFixed(1): round the exact f64, not the product of an
    // already rounded floating-point multiplication by ten. value is [1, 10).
    let bits = value.to_bits();
    let significand = (bits & ((1 << 52) - 1)) | (1 << 52);
    let shift = 1075 - ((bits >> 52) & 0x7ff);
    let tenths = (10 * significand + (1 << (shift - 1))) >> shift;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// Compact binary sizes with the same labels as scTerra's download rows.
pub fn short_bytes(count: f64) -> String {
    if count < 1024.0 {
        return format!("{} B", number_label(count));
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut value = count / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let size = if value < 10.0 {
        one_decimal(value)
    } else {
        number_label(round_positive(value))
    };
    format!("{size} {}", units[unit])
}

fn time_left(seconds: f64) -> String {
    let (number, unit) = if seconds < 60.0 {
        (round_positive(seconds).max(1.0), "s")
    } else if seconds < 3600.0 {
        (round_positive(seconds / 60.0), "min")
    } else {
        (round_positive(seconds / 3600.0), "h")
    };
    format!("{} {unit} left", number_label(number))
}

/// The status caption: amount transferred, optional rate and ETA, or outcome.
pub fn download_line(download: DownloadText) -> String {
    let DownloadText {
        state,
        received_bytes,
        total_bytes,
        speed,
    } = download;
    match state {
        DownloadState::Completed => {
            let transferred = if total_bytes == 0.0 || total_bytes.is_nan() {
                received_bytes
            } else {
                total_bytes
            };
            return format!("{} · Done", short_bytes(transferred));
        }
        DownloadState::Cancelled => return "Cancelled".into(),
        DownloadState::Interrupted => return "Failed. Try again from the page.".into(),
        DownloadState::Progressing | DownloadState::Paused => {}
    }

    let mut caption = short_bytes(received_bytes);
    if total_bytes > 0.0 {
        caption.push_str(" of ");
        caption.push_str(&short_bytes(total_bytes));
    }
    if state == DownloadState::Paused {
        caption.push_str(" · Paused");
    } else if let Some(speed) = speed.filter(|speed| *speed > 0.0) {
        caption.push_str(" · ");
        caption.push_str(&short_bytes(speed));
        caption.push_str("/s");
        if total_bytes > 0.0 {
            caption.push_str(" · ");
            caption.push_str(&time_left((total_bytes - received_bytes) / speed));
        }
    }
    caption
}
