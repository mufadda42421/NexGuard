//! Authenticated encryption (AES-256-GCM) for sensitive stored values such as
//! device keys and remote pairing secrets.
//!
//! The 256-bit master key lives in `<data_dir>/secret.key`. On Windows the key
//! bytes are wrapped with DPAPI (machine scope) so they are bound to the
//! machine. On other platforms (development / tests) the raw key is stored in
//! a file with owner-only permissions.

use std::fs;
use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rand::RngCore;

use crate::error::{AppError, AppResult};

const PREFIX: &str = "enc:v1:";

pub fn random_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut key);
    key
}

/// Load the master key from `data_dir/secret.key`, creating it on first use.
pub fn load_or_create_key(data_dir: &Path) -> AppResult<[u8; 32]> {
    fs::create_dir_all(data_dir)?;
    let path = data_dir.join("secret.key");
    if path.exists() {
        let raw = fs::read(&path)?;
        if raw.len() == 32 {
            return Ok(raw.try_into().expect("length checked"));
        }
        // Wrapped with DPAPI on Windows.
        let unwrapped = crate::windows::dpapi::unprotect(&raw)?;
        if unwrapped.len() != 32 {
            return Err(AppError::Crypto("stored key has invalid length".into()));
        }
        return Ok(unwrapped.try_into().expect("length checked"));
    }

    let key = random_key();
    let stored = crate::windows::dpapi::protect(&key)?;
    fs::write(&path, stored)?;
    restrict_file_permissions(&path)?;
    Ok(key)
}

#[cfg(not(windows))]
fn restrict_file_permissions(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

#[cfg(windows)]
fn restrict_file_permissions(_path: &Path) -> AppResult<()> {
    // DPAPI already binds the key to the machine. NTFS ACLs on %ProgramData%
    // are tightened by the service installer (icacls).
    Ok(())
}

/// Encrypt `plaintext`. Output is `enc:v1:<base64(nonce || ciphertext)>`.
pub fn encrypt(key: &[u8; 32], plaintext: &[u8]) -> AppResult<String> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let mut nonce_bytes = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| AppError::Crypto("encryption failed".into()))?;
    let mut out = Vec::with_capacity(12 + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(format!("{PREFIX}{}", B64.encode(out)))
}

pub fn decrypt(key: &[u8; 32], value: &str) -> AppResult<Vec<u8>> {
    let Some(encoded) = value.strip_prefix(PREFIX) else {
        return Err(AppError::Crypto("value is not encrypted".into()));
    };
    let raw = B64
        .decode(encoded)
        .map_err(|_| AppError::Crypto("invalid base64".into()))?;
    if raw.len() < 13 {
        return Err(AppError::Crypto("ciphertext too short".into()));
    }
    let (nonce_bytes, ciphertext) = raw.split_at(12);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    cipher
        .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
        .map_err(|_| AppError::Crypto("decryption failed (wrong key or tampered data)".into()))
}

pub fn encrypt_string(key: &[u8; 32], plaintext: &str) -> AppResult<String> {
    encrypt(key, plaintext.as_bytes())
}

pub fn decrypt_string(key: &[u8; 32], value: &str) -> AppResult<String> {
    let bytes = decrypt(key, value)?;
    String::from_utf8(bytes).map_err(|_| AppError::Crypto("plaintext is not UTF-8".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_tamper_detection() {
        let key = random_key();
        let enc = encrypt_string(&key, "device-secret").unwrap();
        assert!(enc.starts_with(PREFIX));
        assert_ne!(enc, encrypt_string(&key, "device-secret").unwrap());
        assert_eq!(decrypt_string(&key, &enc).unwrap(), "device-secret");

        let other = random_key();
        assert!(decrypt_string(&other, &enc).is_err());

        let mut tampered = enc.clone().into_bytes();
        let last = tampered.len() - 2;
        tampered[last] = if tampered[last] == b'A' { b'B' } else { b'A' };
        assert!(decrypt_string(&key, &String::from_utf8(tampered).unwrap()).is_err());
        assert!(decrypt_string(&key, "plain").is_err());
    }
}
