use ring::{digest, hmac};
use url::Url;

/// Hash algorithm used by a site's time-based one-time password configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotpAlgorithm {
    Sha1,
    Sha256,
    Sha512,
}

/// Configuration for RFC 6238 time-based codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpConfig {
    /// Base32 secret, uppercase and without spaces or padding.
    pub secret: String,
    pub digits: u8,
    pub period: u32,
    pub algorithm: TotpAlgorithm,
}

/// A generated authenticator code and its countdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpCode {
    pub code: String,
    pub period: u32,
    pub remaining: u32,
}

pub fn base32_decode(secret: &str) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::with_capacity(secret.len() * 5 / 8);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in secret.bytes() {
        let value = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'2'..=b'7' => (byte - b'2' + 26) as u32,
            _ => return Err("Not base32"),
        };
        buffer = buffer.wrapping_shl(5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Ok(bytes)
}

pub fn truncate_hmac(bytes: &[u8], digits: u8) -> Result<String, &'static str> {
    let offset = (*bytes.last().ok_or("Empty HMAC")? & 0x0f) as usize;
    let slice = bytes.get(offset..offset + 4).ok_or("Invalid HMAC length")?;
    let value = (u32::from(slice[0] & 0x7f) << 24)
        | (u32::from(slice[1]) << 16)
        | (u32::from(slice[2]) << 8)
        | u32::from(slice[3]);
    let modulus = 10u32.pow(u32::from(digits));
    Ok(format!(
        "{:0width$}",
        value % modulus,
        width = digits as usize
    ))
}

/// The eight-byte big-endian counter signed by HOTP.
pub fn counter_bytes(counter: u64) -> [u8; 8] {
    counter.to_be_bytes()
}

/// Generates an RFC 6238 code for the supplied configuration and Unix time in milliseconds.
pub fn totp_code(config: &TotpConfig, now_ms: u64) -> Result<TotpCode, &'static str> {
    if !(6..=8).contains(&config.digits) || config.period == 0 {
        return Err("Invalid TOTP configuration");
    }
    let secret = base32_decode(&config.secret)?;
    let algorithm = match config.algorithm {
        TotpAlgorithm::Sha1 => &hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        TotpAlgorithm::Sha256 => &hmac::HMAC_SHA256,
        TotpAlgorithm::Sha512 => &hmac::HMAC_SHA512,
    };
    let key = hmac::Key::new(*algorithm, &secret);
    let counter = now_ms / 1_000 / u64::from(config.period);
    let signed = hmac::sign(&key, &counter_bytes(counter));
    let code = truncate_hmac(signed.as_ref(), config.digits)?;
    let elapsed = (now_ms / 1_000) % u64::from(config.period);
    Ok(TotpCode {
        code,
        period: config.period,
        remaining: config.period - elapsed as u32,
    })
}

/// Uppercase SHA-1 hex digest used by the Have I Been Pwned range API.
pub fn leak_hash(password: &str) -> String {
    let hash = digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, password.as_bytes());
    hash.as_ref()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect()
}

/// Parses Have I Been Pwned's range response into suffix/count pairs.
pub fn parse_leak_range(body: &str) -> std::collections::BTreeMap<String, f64> {
    let mut counts = std::collections::BTreeMap::new();
    for line in body.split('\n') {
        let mut fields = line.trim().split(':');
        let suffix = fields.next().unwrap_or_default();
        let count = fields.next().unwrap_or_default();
        if suffix.len() == 35
            && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
            && !count.is_empty()
        {
            let value = count.parse::<f64>().unwrap_or(0.0);
            counts.insert(suffix.to_ascii_uppercase(), value);
        }
    }
    counts
}

const BASE32: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Normalizes a setup key as sites display it. Rejects keys outside the
/// practical RFC 4226 range or containing characters outside Base32.
pub fn clean_totp_secret(input: &str) -> Option<String> {
    let clean = input
        .chars()
        .filter(|character| !character.is_whitespace() && *character != '-')
        .collect::<String>()
        .trim_end_matches('=')
        .to_ascii_uppercase();
    (16..=256).contains(&clean.len()).then_some(())?;
    clean
        .bytes()
        .all(|byte| BASE32.as_bytes().contains(&byte))
        .then_some(clean)
}

/// Reads a Base32 setup key or an otpauth TOTP QR-code address.
pub fn parse_totp(input: &str) -> Option<TotpConfig> {
    let text = input.trim();
    if !text.to_ascii_lowercase().starts_with("otpauth:") {
        return Some(TotpConfig {
            secret: clean_totp_secret(text)?,
            digits: 6,
            period: 30,
            algorithm: TotpAlgorithm::Sha1,
        });
    }

    let url = Url::parse(text).ok()?;
    if !url.host_str()?.eq_ignore_ascii_case("totp") {
        return None;
    }
    let parameter = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let secret = clean_totp_secret(&parameter("secret").unwrap_or_default())?;
    let digits = parameter("digits")
        .unwrap_or_else(|| "6".into())
        .parse::<f64>()
        .ok()?;
    let period = parameter("period")
        .unwrap_or_else(|| "30".into())
        .parse::<f64>()
        .ok()?;
    let algorithm = parameter("algorithm")
        .unwrap_or_else(|| "SHA1".into())
        .to_ascii_uppercase();

    let digits = match digits {
        6.0 => 6,
        7.0 => 7,
        8.0 => 8,
        _ => return None,
    };
    if !period.is_finite() || period.fract() != 0.0 || !(10.0..=300.0).contains(&period) {
        return None;
    }
    let algorithm = match algorithm.as_str() {
        "SHA1" => TotpAlgorithm::Sha1,
        "SHA256" => TotpAlgorithm::Sha256,
        "SHA512" => TotpAlgorithm::Sha512,
        _ => return None,
    };

    Some(TotpConfig {
        secret,
        digits,
        period: period as u32,
        algorithm,
    })
}

fn encode_uri_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Creates the authenticator-app URI for a TOTP configuration.
pub fn totp_uri(config: &TotpConfig, label: &str) -> String {
    let algorithm = match config.algorithm {
        TotpAlgorithm::Sha1 => "SHA1",
        TotpAlgorithm::Sha256 => "SHA256",
        TotpAlgorithm::Sha512 => "SHA512",
    };
    let mut parameters = url::form_urlencoded::Serializer::new(String::new());
    parameters
        .append_pair("secret", &config.secret)
        .append_pair("digits", &config.digits.to_string())
        .append_pair("period", &config.period.to_string())
        .append_pair("algorithm", algorithm);
    format!(
        "otpauth://totp/{}?{}",
        encode_uri_component(label),
        parameters.finish()
    )
}

/// Checks the same structural requirements as the shared TypeScript guard.
pub fn is_totp_config(value: &serde_json::Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let Some(secret) = object.get("secret").and_then(serde_json::Value::as_str) else {
        return false;
    };
    let Some(digits) = object.get("digits").and_then(serde_json::Value::as_f64) else {
        return false;
    };
    let Some(period) = object.get("period").and_then(serde_json::Value::as_f64) else {
        return false;
    };
    let Some(algorithm) = object.get("algorithm").and_then(serde_json::Value::as_str) else {
        return false;
    };
    clean_totp_secret(secret).as_deref() == Some(secret)
        && matches!(digits, 6.0 | 7.0 | 8.0)
        // The shared TypeScript type guard checks only that period is a number;
        // parse_totp applies the stricter 10..=300 integer rule for QR imports.
        && matches!(algorithm, "SHA1" | "SHA256" | "SHA512")
}

/// Which period-second time step contains a millisecond timestamp.
pub fn totp_counter(now_ms: f64, period: f64) -> f64 {
    (now_ms / 1_000.0 / period).floor()
}

/// Seconds remaining before the next time-based code.
pub fn totp_remaining(now_ms: f64, period: f64) -> f64 {
    period - ((now_ms / 1_000.0).floor() % period)
}

/// Splits six- and eight-digit codes into readable halves.
pub fn format_totp(code: &str) -> String {
    match code.len() {
        6 => format!("{} {}", &code[..3], &code[3..]),
        8 => format!("{} {}", &code[..4], &code[4..]),
        _ => code.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(secret: &str) -> TotpConfig {
        TotpConfig {
            secret: secret.into(),
            digits: 8,
            period: 30,
            algorithm: TotpAlgorithm::Sha1,
        }
    }

    const RFC_KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn matches_original_rfc_truncation_example() {
        let hmac = [
            0x1f, 0x86, 0x98, 0x69, 0x0e, 0x02, 0xca, 0x16, 0x61, 0x85, 0x50, 0xef, 0x7f, 0x19,
            0xda, 0x8e, 0x94, 0x5b, 0x55, 0x5a,
        ];
        assert_eq!(truncate_hmac(&hmac, 6), Ok("872921".into()));
    }

    #[test]
    fn matches_original_secret_and_qr_import_boundaries() {
        assert_eq!(parse_totp(""), None);
        assert_eq!(parse_totp("ABCDEFGH"), None);
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&period=9")),
            None
        );
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&period=301")),
            None
        );
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&period=30.5")),
            None
        );
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&digits=7")),
            Some(TotpConfig {
                secret: RFC_KEY.into(),
                digits: 7,
                period: 30,
                algorithm: TotpAlgorithm::Sha1,
            })
        );
        for algorithm in ["sha256", "sha512"] {
            assert!(
                parse_totp(&format!(
                    "otpauth://totp/x?secret={RFC_KEY}&algorithm={algorithm}"
                ))
                .is_some()
            );
        }
    }

    #[test]
    fn type_guard_matches_shared_typescript_structural_checks() {
        let base = serde_json::json!({
            "secret": RFC_KEY,
            "digits": 6,
            "period": 30,
            "algorithm": "SHA1"
        });
        assert!(is_totp_config(&base));
        assert!(is_totp_config(&serde_json::json!({
            "secret": RFC_KEY,
            "digits": 8,
            "period": 0.5,
            "algorithm": "SHA512"
        })));
        for invalid in [
            serde_json::json!(null),
            serde_json::json!([]),
            serde_json::json!({"secret":"bad key","digits":6,"period":30,"algorithm":"SHA1"}),
            serde_json::json!({"secret":RFC_KEY,"digits":5,"period":30,"algorithm":"SHA1"}),
            serde_json::json!({"secret":RFC_KEY,"digits":6,"period":"30","algorithm":"SHA1"}),
            serde_json::json!({"secret":RFC_KEY,"digits":6,"period":30,"algorithm":"MD5"}),
        ] {
            assert!(!is_totp_config(&invalid));
        }
    }

    #[test]
    fn matches_original_rfc_truncation_example() {
        assert_eq!(base32_decode(RFC_KEY).unwrap(), b"12345678901234567890");
        assert_eq!(base32_decode("MZXW6YTBOI").unwrap(), b"foobar");
        assert_eq!(counter_bytes(1), [0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(counter_bytes(2_u64.pow(33)), [0, 0, 0, 2, 0, 0, 0, 0]);
    }

    #[test]
    fn parses_setup_keys_and_otpauth_uris() {
        assert_eq!(
            parse_totp("gezd gnbv-gy3t qojq gezd gnbv gy3t qojq=="),
            Some(TotpConfig {
                secret: RFC_KEY.into(),
                digits: 6,
                period: 30,
                algorithm: TotpAlgorithm::Sha1,
            })
        );
        assert_eq!(
            parse_totp(&format!(
                "otpauth://totp/Example:sam?secret={RFC_KEY}&issuer=Example&digits=8&period=60&algorithm=sha256"
            )),
            Some(TotpConfig {
                secret: RFC_KEY.into(),
                digits: 8,
                period: 60,
                algorithm: TotpAlgorithm::Sha256,
            })
        );
        assert_eq!(parse_totp("not a key!"), None);
        assert_eq!(parse_totp("ABCDEFGH"), None);
        assert_eq!(
            parse_totp(&format!("otpauth://hotp/x?secret={RFC_KEY}&counter=1")),
            None
        );
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&digits=5")),
            None
        );
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&algorithm=MD5")),
            None
        );
        assert_eq!(parse_totp("otpauth://totp/x"), None);
        assert_eq!(
            parse_totp(&format!("otpauth://totp/x?secret={RFC_KEY}&period=301")),
            None
        );
    }

    #[test]
    fn exports_and_validates_totp_configuration() {
        let config = parse_totp(RFC_KEY).unwrap();
        let uri = totp_uri(&config, "example.com:sam");
        assert_eq!(parse_totp(&uri), Some(config.clone()));
        assert!(is_totp_config(&serde_json::json!({
            "secret": config.secret,
            "digits": config.digits,
            "period": config.period,
            "algorithm": "SHA1"
        })));
        assert!(!is_totp_config(&serde_json::json!({
            "secret": "bad key",
            "digits": 6,
            "period": 30,
            "algorithm": "SHA1"
        })));
        assert!(uri.contains("example.com%3Asam"));
    }

    #[test]
    fn counts_and_formats_codes() {
        assert_eq!(totp_counter(59_000.0, 30.0), 1.0);
        assert_eq!(totp_remaining(0.0, 30.0), 30.0);
        assert_eq!(totp_remaining(29_500.0, 30.0), 1.0);
        assert_eq!(totp_remaining(30_000.0, 30.0), 30.0);
        assert_eq!(format_totp("123456"), "123 456");
        assert_eq!(format_totp("12345678"), "1234 5678");
        assert_eq!(format_totp("1234567"), "1234567");
    }

    #[test]
    fn matches_rfc_6238_sha1_vector_and_countdown() {
        let code = totp_code(&config("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"), 59_000).unwrap();
        assert_eq!(code.code, "94287082");
        assert_eq!(code.period, 30);
        assert_eq!(code.remaining, 1);
        assert_eq!(
            totp_code(&config("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"), 60_000)
                .unwrap()
                .remaining,
            30
        );
    }

    #[test]
    fn rejects_invalid_secrets_and_configuration() {
        let mut bad = config("NOT BASE32");
        assert_eq!(totp_code(&bad, 0), Err("Not base32"));
        bad.secret = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into();
        bad.digits = 5;
        assert_eq!(totp_code(&bad, 0), Err("Invalid TOTP configuration"));
    }

    #[test]
    fn hashes_passwords_and_parses_leak_ranges() {
        assert_eq!(
            leak_hash("password"),
            "5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8"
        );
        let suffix = "A".repeat(35);
        let body = format!("{suffix}:42\ninvalid:8\n{}:not-a-number\n", "B".repeat(35));
        let parsed = parse_leak_range(&body);
        assert_eq!(parsed.get(&suffix).copied(), Some(42.0));
        assert_eq!(parsed.get(&"B".repeat(35)).copied(), Some(0.0));
        assert_eq!(parsed.len(), 2);
    }
}
