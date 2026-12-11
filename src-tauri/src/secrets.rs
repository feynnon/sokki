//! Small secrets (sign-in tokens) in the system's own store: the login
//! Keychain on macOS, the Credential Manager on Windows (a generic
//! credential named `<service>/<account>`, readable only by this Windows
//! user). Elsewhere nothing is stored.

/// The secret stored for `service` and `account`.
pub fn get(service: &str, account: &str) -> Option<Vec<u8>> {
    imp::get(service, account)
}

/// Stores `secret` for `service` and `account`, replacing an older one.
pub fn set(service: &str, account: &str, secret: &[u8]) -> Result<(), String> {
    imp::set(service, account, secret)
}

/// Deletes the secret for `service` and `account`, if there is one.
pub fn delete(service: &str, account: &str) {
    imp::delete(service, account)
}

#[cfg(target_os = "macos")]
mod imp {
    use security_framework::passwords;

    pub fn get(service: &str, account: &str) -> Option<Vec<u8>> {
        passwords::get_generic_password(service, account).ok()
    }

    pub fn set(service: &str, account: &str, secret: &[u8]) -> Result<(), String> {
        passwords::set_generic_password(service, account, secret).map_err(|e| e.to_string())
    }

    pub fn delete(service: &str, account: &str) {
        let _ = passwords::delete_generic_password(service, account);
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    fn target(service: &str, account: &str) -> HSTRING {
        HSTRING::from(format!("{service}/{account}"))
    }

    pub fn get(service: &str, account: &str) -> Option<Vec<u8>> {
        let name = target(service, account);
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `cred` receives a buffer Windows allocates; freed below.
        unsafe { CredReadW(&name, CRED_TYPE_GENERIC, None, &mut cred) }.ok()?;
        if cred.is_null() {
            return None;
        }
        // SAFETY: CredReadW succeeded, so `cred` points at a CREDENTIALW
        // whose blob holds `CredentialBlobSize` bytes.
        let bytes = unsafe {
            let c = &*cred;
            if c.CredentialBlob.is_null() {
                Vec::new()
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
            }
        };
        // SAFETY: the buffer CredReadW returned, freed once.
        unsafe { CredFree(cred as *const _) };
        Some(bytes)
    }

    pub fn set(service: &str, account: &str, secret: &[u8]) -> Result<(), String> {
        let mut name: Vec<u16> = format!("{service}/{account}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut user: Vec<u16> = account.encode_utf16().chain(Some(0)).collect();
        let mut blob = secret.to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            UserName: PWSTR(user.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: every pointer in `cred` lives until the call returns.
        unsafe { CredWriteW(&cred, 0) }.map_err(|e| e.to_string())
    }

    pub fn delete(service: &str, account: &str) {
        let name = target(service, account);
        // SAFETY: plain call with a valid wide string.
        let _ = unsafe { CredDeleteW(&name, CRED_TYPE_GENERIC, None) };
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn stores_reads_and_deletes() {
            let (service, account) = ("org.sokki.test", "secrets-roundtrip");
            super::delete(service, account);
            assert_eq!(super::get(service, account), None);
            super::set(service, account, b"one").unwrap();
            super::set(service, account, b"token-two").unwrap();
            assert_eq!(
                super::get(service, account).as_deref(),
                Some(&b"token-two"[..])
            );
            super::delete(service, account);
            assert_eq!(super::get(service, account), None);
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    pub fn get(_service: &str, _account: &str) -> Option<Vec<u8>> {
        None
    }

    pub fn set(_service: &str, _account: &str, _secret: &[u8]) -> Result<(), String> {
        Err("No secret store on this system".into())
    }

    pub fn delete(_service: &str, _account: &str) {}
}
