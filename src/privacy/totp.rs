use ring::{digest, hmac};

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

fn base32_decode(secret: &str) -> Result<Vec<u8>, &'static str> {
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

fn truncate_hmac(bytes: &[u8], digits: u8) -> Result<String, &'static str> {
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
    let signed = hmac::sign(&key, &counter.to_be_bytes());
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
