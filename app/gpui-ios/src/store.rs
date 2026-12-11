//! What the app keeps between launches: the chosen Hub (a small file in Application Support) and
//! one sign-in token per Hub (the Keychain, as `app/shell/src/credentials.rs` does). The password
//! is never stored.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::hub::StoredLogin;

/// Keychain service of every Hub token.
const SERVICE: &str = "com.harmony.hubcontrol.hub-token";

pub fn data_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join("Library/Application Support/hng-gpui"))
}

pub fn saved_hub() -> Option<String> {
    let text = std::fs::read_to_string(data_dir()?.join("hub")).ok()?;
    let origin = text.trim().to_string();
    (!origin.is_empty()).then_some(origin)
}

pub fn save_hub(origin: Option<&str>) {
    let Some(dir) = data_dir() else { return };
    let path = dir.join("hub");
    match origin {
        Some(origin) => {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(path, origin);
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(target_vendor = "apple")]
mod keychain {
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };

    /// `errSecItemNotFound`
    const NOT_FOUND: i32 = -25300;

    pub fn get(account: &str) -> Result<Option<Vec<u8>>, String> {
        match get_generic_password(super::SERVICE, account) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(format!("keychain error {}", e.code())),
        }
    }

    pub fn set(account: &str, value: &[u8]) -> Result<(), String> {
        set_generic_password(super::SERVICE, account, value)
            .map_err(|e| format!("keychain error {}", e.code()))
    }

    pub fn delete(account: &str) {
        let _ = delete_generic_password(super::SERVICE, account);
    }
}

pub fn load_login(origin: &str) -> Option<StoredLogin> {
    #[cfg(target_vendor = "apple")]
    {
        let bytes = keychain::get(origin).ok()??;
        serde_json::from_slice(&bytes).ok()
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = origin;
        None
    }
}

pub fn save_login(origin: &str, login: &StoredLogin) -> Result<(), String> {
    #[cfg(target_vendor = "apple")]
    {
        let bytes = serde_json::to_vec(login).map_err(|e| e.to_string())?;
        keychain::set(origin, &bytes)
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = (origin, login);
        Err("unsupported".into())
    }
}

pub fn forget_login(origin: &str) {
    #[cfg(target_vendor = "apple")]
    keychain::delete(origin);
    #[cfg(not(target_vendor = "apple"))]
    let _ = origin;
}

/// A name for the access token, so the Hub's token list says which device holds it.
pub fn device_name() -> String {
    if cfg!(target_os = "ios") {
        // UIDevice.name is generic since iOS 16 without an entitlement.
        return "iPhone or iPad".into();
    }
    let mut buf = [0u8; 256];
    let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
    let name = if ok {
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    } else {
        String::new()
    };
    let name = name.trim_end_matches(".local").trim().to_string();
    if name.is_empty() { "Mac".into() } else { name }
}

/// Today's date (UTC) as `YYYY-MM-DD`.
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::civil_from_days;

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_798), (2026, 12, 11));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
