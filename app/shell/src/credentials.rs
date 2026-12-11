//! Sign-in tokens, one per Hub, in the operating system's credential store.
//!
//! The UI signs in with the password once, makes a personal access token on the Hub (as the
//! Android app does, docs/API.md 11.3) and hands only that token to the shell, which keeps it in
//! the Keychain on macOS and iOS (generic password, service [`SERVICE`], account = the Hub key the
//! UI chose). The password is never stored. Other platforms have no store here yet: the commands
//! answer `unsupported` and the UI keeps the token in its own storage instead.

/// Keychain service of every Hub token; the same id as the app bundle.
#[cfg_attr(not(target_vendor = "apple"), allow(dead_code))]
pub const SERVICE: &str = "com.harmony.hubcontrol.hub-token";

/// Longest value accepted: a JSON record with a token, its id, the user and the role.
const MAX_VALUE_BYTES: usize = 4096;

fn check_account(account: &str) -> Result<(), String> {
    if account.is_empty() || account.len() > 256 {
        return Err("invalid account".into());
    }
    Ok(())
}

#[cfg(target_vendor = "apple")]
mod store {
    use security_framework::base::Error;
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };

    /// `errSecItemNotFound`
    const NOT_FOUND: i32 = -25300;

    fn describe(err: Error) -> String {
        format!("keychain error {}", err.code())
    }

    pub fn get(account: &str) -> Result<Option<String>, String> {
        match get_generic_password(super::SERVICE, account) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| "stored value is not UTF-8".to_string()),
            Err(err) if err.code() == NOT_FOUND => Ok(None),
            Err(err) => Err(describe(err)),
        }
    }

    pub fn set(account: &str, value: &str) -> Result<(), String> {
        set_generic_password(super::SERVICE, account, value.as_bytes()).map_err(describe)
    }

    pub fn delete(account: &str) -> Result<(), String> {
        match delete_generic_password(super::SERVICE, account) {
            Ok(()) => Ok(()),
            Err(err) if err.code() == NOT_FOUND => Ok(()),
            Err(err) => Err(describe(err)),
        }
    }
}

#[cfg(not(target_vendor = "apple"))]
mod store {
    pub fn get(_account: &str) -> Result<Option<String>, String> {
        Err("unsupported".into())
    }

    pub fn set(_account: &str, _value: &str) -> Result<(), String> {
        Err("unsupported".into())
    }

    pub fn delete(_account: &str) -> Result<(), String> {
        Err("unsupported".into())
    }
}

#[tauri::command]
pub fn credential_get(account: String) -> Result<Option<String>, String> {
    check_account(&account)?;
    store::get(&account)
}

#[tauri::command]
pub fn credential_set(account: String, value: String) -> Result<(), String> {
    check_account(&account)?;
    if value.len() > MAX_VALUE_BYTES {
        return Err("value too long".into());
    }
    store::set(&account, &value)
}

#[tauri::command]
pub fn credential_delete(account: String) -> Result<(), String> {
    check_account(&account)?;
    store::delete(&account)
}

/// A short name for this device, for the token's name on the Hub (`Harmony-NG app (<device>,
/// <date>)`), so an admin can tell the devices apart in the token list. The computer's name on
/// desktops; on phones the OS name (iOS hides the device name from apps without an entitlement).
#[tauri::command]
pub fn shell_device_name() -> String {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 256];
        // SAFETY: the buffer is valid for its length; gethostname NUL-terminates within it or
        // fails, and the slice is cut at the first NUL.
        let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
        if ok {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            let name = String::from_utf8_lossy(&buf[..end]);
            let name = name.trim_end_matches(".local").trim();
            if !name.is_empty() {
                return name.to_string();
            }
        }
    }
    match std::env::consts::OS {
        "macos" => "Mac",
        "ios" => "iPhone or iPad",
        "android" => "Android",
        "windows" => "Windows",
        other => other,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_accounts() {
        assert!(check_account("").is_err());
        assert!(check_account(&"x".repeat(257)).is_err());
        assert!(check_account("http://10.0.0.5:8089").is_ok());
    }

    /// Writes, reads and deletes one item in the login keychain; run by hand:
    /// `cargo test -- --ignored keychain_round_trip`.
    #[cfg(target_vendor = "apple")]
    #[test]
    #[ignore = "touches the user's keychain"]
    fn keychain_round_trip() {
        let account = "hng-app-test://round-trip".to_string();
        credential_delete(account.clone()).unwrap();
        assert_eq!(credential_get(account.clone()).unwrap(), None);
        credential_set(account.clone(), "{\"token\":\"pat_x\"}".into()).unwrap();
        credential_set(account.clone(), "{\"token\":\"pat_y\"}".into()).unwrap();
        assert_eq!(
            credential_get(account.clone()).unwrap().as_deref(),
            Some("{\"token\":\"pat_y\"}")
        );
        credential_delete(account.clone()).unwrap();
        assert_eq!(credential_get(account).unwrap(), None);
    }

    #[test]
    fn device_name_is_not_empty() {
        assert!(!shell_device_name().is_empty());
    }
}
