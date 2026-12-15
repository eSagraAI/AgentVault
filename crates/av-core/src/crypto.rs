use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};

use crate::error::VaultError;

/// Length of the KDF salt in bytes.
pub const SALT_LEN: usize = 16;
/// Length of the AEAD nonce in bytes (XChaCha20 uses 192-bit nonces).
pub const NONCE_LEN: usize = 24;
/// Length of the symmetric key in bytes.
pub const KEY_LEN: usize = 32;
/// Envelope format identifier.
pub const VAULT_FORMAT: &str = "agentvault";
/// Envelope format version (v2 wraps a random DEK with the password-derived KEK).
pub const VAULT_FORMAT_VERSION: u32 = 2;

/// Argon2id cost parameters stored in the envelope header.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory cost in KiB.
    pub m_cost_kib: u32,
    /// Iterations.
    pub t_cost: u32,
    /// Degree of parallelism.
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // OWASP-grade interactive parameters: 64 MiB, 3 iterations, 4 lanes.
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

impl KdfParams {
    /// Validates the parameters before passing them to Argon2.
    pub fn validate(&self) -> Result<(), VaultError> {
        if !(8..=1_048_576).contains(&self.m_cost_kib) {
            return Err(VaultError::InvalidFormat(format!(
                "KDF memory cost {} KiB is out of range",
                self.m_cost_kib
            )));
        }
        if !(1..=32).contains(&self.t_cost) {
            return Err(VaultError::InvalidFormat(format!(
                "KDF iteration cost {} is out of range",
                self.t_cost
            )));
        }
        if !(1..=16).contains(&self.p_cost) {
            return Err(VaultError::InvalidFormat(format!(
                "KDF parallelism {} is out of range",
                self.p_cost
            )));
        }
        if self.m_cost_kib < 8 * self.p_cost {
            return Err(VaultError::InvalidFormat(
                "KDF memory cost must be at least 8 KiB per lane".to_string(),
            ));
        }
        Ok(())
    }
}

/// Fills a fixed-size buffer using the operating system CSPRNG.
pub fn random_bytes<const N: usize>() -> Result<[u8; N], VaultError> {
    let mut buf = [0u8; N];
    let mut rng = OsRng;
    rng.try_fill_bytes(&mut buf)
        .map_err(|err| VaultError::Crypto(format!("OS random source failed: {err}")))?;
    Ok(buf)
}

/// Derives a 256-bit vault key from the master password with Argon2id.
pub fn derive_key(
    password: &str,
    salt: &[u8; SALT_LEN],
    params: &KdfParams,
) -> Result<[u8; KEY_LEN], VaultError> {
    params.validate()?;
    let argon_params = Params::new(
        params.m_cost_kib,
        params.t_cost,
        params.p_cost,
        Some(KEY_LEN),
    )
    .map_err(|err| VaultError::Crypto(format!("invalid Argon2 parameters: {err}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = [0u8; KEY_LEN];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|err| VaultError::Crypto(format!("key derivation failed: {err}")))?;
    Ok(key)
}

/// Encrypts `plaintext` with XChaCha20-Poly1305, returning a fresh nonce and ciphertext.
pub fn encrypt_payload(
    plaintext: &[u8],
    key: &[u8; KEY_LEN],
    aad: &[u8],
) -> Result<([u8; NONCE_LEN], Vec<u8>), VaultError> {
    let nonce = random_bytes::<NONCE_LEN>()?;
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| VaultError::Crypto("invalid encryption key length".to_string()))?;
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| VaultError::Crypto("encryption failed".to_string()))?;
    Ok((nonce, ciphertext))
}

/// Decrypts an XChaCha20-Poly1305 ciphertext.
///
/// Authentication failures intentionally collapse wrong password and tampering
/// into the same error so callers cannot distinguish them.
pub fn decrypt_payload(
    nonce: &[u8; NONCE_LEN],
    ciphertext: &[u8],
    key: &[u8; KEY_LEN],
    aad: &[u8],
) -> Result<Vec<u8>, VaultError> {
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| VaultError::Crypto("invalid encryption key length".to_string()))?;
    cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| VaultError::InvalidPassword)
}
