//! Time-based one-time passwords (RFC 6238) for login items.
//!
//! Secrets are stored in standard base32 form (spaces and separators are
//! ignored). The implementation supports SHA-1 (the common default), SHA-256
//! and SHA-512 with standard 6 or 8 digit codes.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Sha256, Sha512};

use crate::error::VaultError;

/// Hash algorithm used to derive TOTP codes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TotpAlgorithm {
    /// RFC 6238 default, compatible with most services.
    #[default]
    Sha1,
    /// SHA-256 variant.
    Sha256,
    /// SHA-512 variant.
    Sha512,
}

impl TotpAlgorithm {
    /// Stable machine-readable name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
            Self::Sha512 => "sha512",
        }
    }
}

/// Parameters for TOTP generation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct TotpConfig {
    /// Number of decimal digits (6-8).
    pub digits: u32,
    /// Time step in seconds.
    pub period: u64,
    /// Hash algorithm.
    pub algorithm: TotpAlgorithm,
}

impl Default for TotpConfig {
    fn default() -> Self {
        Self {
            digits: 6,
            period: 30,
            algorithm: TotpAlgorithm::Sha1,
        }
    }
}

impl TotpConfig {
    /// Validates the configuration.
    pub fn validate(&self) -> Result<(), VaultError> {
        if !(6..=8).contains(&self.digits) {
            return Err(VaultError::InvalidInput(
                "TOTP digits must be between 6 and 8".to_string(),
            ));
        }
        if !(1..=300).contains(&self.period) {
            return Err(VaultError::InvalidInput(
                "TOTP period must be between 1 and 300 seconds".to_string(),
            ));
        }
        Ok(())
    }
}

/// A generated TOTP code and its remaining validity window.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TotpCode {
    /// Zero-padded numeric code.
    pub code: String,
    /// Seconds until the code rotates (1..=period).
    pub seconds_remaining: u64,
    /// Digits configured for this code.
    pub digits: u32,
    /// Time step in seconds.
    pub period: u64,
}

/// Generates the TOTP code for `timestamp_secs` since the Unix epoch.
pub fn totp_code(
    secret_base32: &str,
    timestamp_secs: u64,
    config: TotpConfig,
) -> Result<TotpCode, VaultError> {
    config.validate()?;
    let secret = decode_base32(secret_base32)?;
    if secret.is_empty() {
        return Err(VaultError::InvalidInput(
            "TOTP secret cannot be empty".to_string(),
        ));
    }

    let counter = timestamp_secs / config.period;
    let digest = hmac_digest(&secret, counter, config.algorithm)?;
    let offset_index = (digest[digest.len() - 1] & 0x0f) as usize;
    if offset_index + 4 > digest.len() {
        return Err(VaultError::Crypto("TOTP digest is too short".to_string()));
    }
    let binary = ((u32::from(digest[offset_index]) & 0x7f) << 24)
        | (u32::from(digest[offset_index + 1]) << 16)
        | (u32::from(digest[offset_index + 2]) << 8)
        | u32::from(digest[offset_index + 3]);
    let modulus = 10u32.pow(config.digits);
    let code = format!(
        "{:0width$}",
        binary % modulus,
        width = config.digits as usize
    );
    let seconds_remaining = config.period - (timestamp_secs % config.period);

    Ok(TotpCode {
        code,
        seconds_remaining,
        digits: config.digits,
        period: config.period,
    })
}

/// Current Unix timestamp in seconds.
pub fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn hmac_digest(
    secret: &[u8],
    counter: u64,
    algorithm: TotpAlgorithm,
) -> Result<Vec<u8>, VaultError> {
    let message = counter.to_be_bytes();
    match algorithm {
        TotpAlgorithm::Sha1 => {
            let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(secret)
                .map_err(|_| VaultError::Crypto("invalid HMAC key".to_string()))?;
            mac.update(&message);
            Ok(mac.finalize().into_bytes().to_vec())
        }
        TotpAlgorithm::Sha256 => {
            let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret)
                .map_err(|_| VaultError::Crypto("invalid HMAC key".to_string()))?;
            mac.update(&message);
            Ok(mac.finalize().into_bytes().to_vec())
        }
        TotpAlgorithm::Sha512 => {
            let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(secret)
                .map_err(|_| VaultError::Crypto("invalid HMAC key".to_string()))?;
            mac.update(&message);
            Ok(mac.finalize().into_bytes().to_vec())
        }
    }
}

/// Decodes a base32 TOTP secret, ignoring spaces, dashes and trailing padding.
pub fn decode_base32(input: &str) -> Result<Vec<u8>, VaultError> {
    let mut output = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    let mut seen_data = false;

    for ch in input.chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            continue;
        }
        if ch == '=' {
            break;
        }
        let value = match ch.to_ascii_uppercase() {
            'A'..='Z' => u32::from(ch.to_ascii_uppercase() as u8 - b'A'),
            '2'..='7' => u32::from(ch as u8 - b'2') + 26,
            _ => {
                return Err(VaultError::InvalidInput(
                    "TOTP secret is not valid base32".to_string(),
                ));
            }
        };
        seen_data = true;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            output.push(((buffer >> bits) & 0xff) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    if !seen_data {
        return Err(VaultError::InvalidInput(
            "TOTP secret cannot be empty".to_string(),
        ));
    }
    if bits > 0 && buffer != 0 {
        return Err(VaultError::InvalidInput(
            "TOTP secret has non-zero trailing bits".to_string(),
        ));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base32_encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let mut out = String::new();
        let mut buffer: u32 = 0;
        let mut bits: u32 = 0;
        for &byte in bytes {
            buffer = (buffer << 8) | u32::from(byte);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
            }
            buffer &= (1 << bits) - 1;
        }
        if bits > 0 {
            out.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
        }
        out
    }

    #[test]
    fn rfc6238_sha1_vectors() {
        let secret = base32_encode(b"12345678901234567890");
        let config = TotpConfig {
            digits: 8,
            period: 30,
            algorithm: TotpAlgorithm::Sha1,
        };
        for (timestamp, expected) in [
            (59u64, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ] {
            let code = totp_code(&secret, timestamp, config).unwrap();
            assert_eq!(code.code, expected, "timestamp {timestamp}");
            assert_eq!(code.digits, 8);
        }
    }

    #[test]
    fn rfc6238_sha256_and_sha512_vectors() {
        let secret_sha256 = base32_encode(b"12345678901234567890123456789012");
        let code = totp_code(
            &secret_sha256,
            59,
            TotpConfig {
                digits: 8,
                period: 30,
                algorithm: TotpAlgorithm::Sha256,
            },
        )
        .unwrap();
        assert_eq!(code.code, "46119246");

        let secret_sha512 =
            base32_encode(b"1234567890123456789012345678901234567890123456789012345678901234");
        let code = totp_code(
            &secret_sha512,
            59,
            TotpConfig {
                digits: 8,
                period: 30,
                algorithm: TotpAlgorithm::Sha512,
            },
        )
        .unwrap();
        assert_eq!(code.code, "90693936");
    }

    #[test]
    fn default_config_is_six_digit_thirty_seconds_and_reports_remaining() {
        let secret = base32_encode(b"12345678901234567890");
        let code = totp_code(&secret, 1_111_111_111, TotpConfig::default()).unwrap();
        assert_eq!(code.code.len(), 6);
        assert_eq!(code.seconds_remaining, 29);
        assert_eq!(code.period, 30);
    }

    #[test]
    fn base32_accepts_lowercase_spaces_and_dashes() {
        let decoded = decode_base32("gezd gnbv-gy3t qojq").unwrap();
        assert_eq!(decoded, b"1234567890");
    }

    #[test]
    fn rejects_invalid_secrets_and_config() {
        assert!(decode_base32("not-base32-0").is_err());
        assert!(decode_base32("").is_err());
        let config = TotpConfig {
            digits: 4,
            period: 30,
            algorithm: TotpAlgorithm::Sha1,
        };
        assert!(config.validate().is_err());
    }
}
