//! DPAPI wrapper used to bind the NexGuard master key to the Windows machine.

use crate::error::AppResult;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::error::AppError;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_LOCAL_MACHINE,
    };

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    pub fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
        unsafe {
            let input = blob(data);
            let mut output = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_LOCAL_MACHINE,
                &mut output,
            )
            .map_err(|e| AppError::Crypto(format!("DPAPI protect failed: {e}")))?;
            let out = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(output.pbData as *mut core::ffi::c_void));
            Ok(out)
        }
    }

    pub fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
        unsafe {
            let input = blob(data);
            let mut output = CRYPT_INTEGER_BLOB::default();
            CryptUnprotectData(&input, None, None, None, None, 0, &mut output)
                .map_err(|e| AppError::Crypto(format!("DPAPI unprotect failed: {e}")))?;
            let out = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(output.pbData as *mut core::ffi::c_void));
            Ok(out)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    /// On non-Windows hosts there is no DPAPI. The key file is protected with
    /// owner-only permissions instead (see `security::crypto`).
    pub fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
        Ok(data.to_vec())
    }

    pub fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
        Ok(data.to_vec())
    }
}

pub use imp::{protect, unprotect};
