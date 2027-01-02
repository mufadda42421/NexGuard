//! Security primitives: password hashing, authenticated encryption, role
//! based access control and input validation.

pub mod crypto;
pub mod password;
pub mod rbac;
pub mod validation;

use rand::RngCore;
use sha2::{Digest, Sha256};

/// Generate `n` cryptographically secure random bytes (hex encoded).
pub fn random_hex(n: usize) -> String {
    let mut buf = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

/// Hash an opaque token (session token, device key) for storage.
pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Constant-time comparison helper for secrets.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
