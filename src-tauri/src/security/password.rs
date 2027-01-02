use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::rngs::OsRng;

use crate::error::{AppError, AppResult};

/// Argon2id with the OWASP baseline (19 MiB, 2 iterations, 1 lane).
/// Debug builds (tests) use lighter parameters so the test suite stays fast;
/// release builds always use the strong baseline.
fn argon2() -> AppResult<Argon2<'static>> {
    #[cfg(debug_assertions)]
    let params = Params::new(8 * 1024, 1, 1, None)
        .map_err(|e| AppError::Crypto(format!("invalid argon2 params: {e}")))?;
    #[cfg(not(debug_assertions))]
    let params = Params::new(19 * 1024, 2, 1, None)
        .map_err(|e| AppError::Crypto(format!("invalid argon2 params: {e}")))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = argon2()?
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Crypto(format!("hash failed: {e}")))?;
    Ok(hash.to_string())
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    match argon2() {
        Ok(a) => a.verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify() {
        let h = hash_password("Sup3rSecret!").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password(&h, "Sup3rSecret!"));
        assert!(!verify_password(&h, "wrong"));
        assert_ne!(h, hash_password("Sup3rSecret!").unwrap());
    }
}
