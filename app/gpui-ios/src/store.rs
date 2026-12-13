//! What the app keeps between launches: the Hubs it knows and the one in use (small files in
//! Application Support) and one sign-in token per Hub (the Keychain, as `app/shell/src/credentials.rs` does). The password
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

/// A Hub the phone knows: the Hubs screen lists them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedHub {
    /// `http://10.0.0.245:8089`
    pub origin: String,
    /// The Hub's own name when it gave one, else its address.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ram_mb: Option<u8>,
}

impl SavedHub {
    pub fn ram_label(&self) -> &'static str {
        match self.ram_mb {
            Some(32) => "32 MB RAM",
            Some(64) => "64 MB RAM",
            _ => "RAM unknown",
        }
    }
}

/// The Hubs this phone knows, the last used first. The Hub of an older version of the app (the
/// `hub` file alone) is one of them.
pub fn saved_hubs() -> Vec<SavedHub> {
    let kept = data_dir()
        .and_then(|d| std::fs::read(d.join("hubs.json")).ok())
        .and_then(|b| serde_json::from_slice::<Vec<SavedHub>>(&b).ok())
        .unwrap_or_default();
    match saved_hub() {
        Some(origin) if !kept.iter().any(|h| h.origin == origin) => with_hub(kept, &origin, None),
        _ => kept,
    }
}

fn write_hubs(list: &[SavedHub]) {
    let Some(dir) = data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(bytes) = serde_json::to_vec_pretty(list) {
        let _ = std::fs::write(dir.join("hubs.json"), bytes);
    }
}

/// Keeps `origin` first in the list, with its name when one is given.
pub fn remember_hub(origin: &str, name: Option<&str>) {
    write_hubs(&with_hub(saved_hubs(), origin, name));
}

/// Gives a known Hub its own name, where it is in the list.
pub fn name_hub(origin: &str, name: &str, ram: &str) {
    let name = name.trim();
    let mut list = saved_hubs();
    let Some(hub) = list.iter_mut().find(|h| h.origin == origin) else {
        return;
    };
    let reading = match ram {
        "32 MB RAM" => Some(32),
        "64 MB RAM" => Some(64),
        _ => None,
    };
    if name.is_empty() || (hub.name == name && hub.ram_mb == reading) {
        return;
    }
    hub.name = name.to_string();
    hub.ram_mb = reading;
    write_hubs(&list);
}

/// Forgets a Hub: out of the list, its token out of the Keychain, no longer the one in use.
pub fn forget_hub(origin: &str) -> bool {
    write_hubs(&without_hub(saved_hubs(), origin));
    let removed = forget_login(origin);
    if saved_hub().as_deref() == Some(origin) {
        save_hub(None);
    }
    removed
}

/// The address shown for an origin: `10.0.0.245`, with the port only when it is not 8089.
pub fn shown_address(origin: &str) -> String {
    let rest = origin
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    rest.strip_suffix(":8089").unwrap_or(rest).to_string()
}

fn with_hub(mut list: Vec<SavedHub>, origin: &str, name: Option<&str>) -> Vec<SavedHub> {
    let old = list
        .iter()
        .position(|h| h.origin == origin)
        .map(|i| list.remove(i));
    let ram_mb = old.as_ref().and_then(|h| h.ram_mb);
    let name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .or(old.map(|h| h.name))
        .unwrap_or_else(|| shown_address(origin));
    list.insert(
        0,
        SavedHub {
            origin: origin.to_string(),
            ram_mb,
            name,
        },
    );
    list
}

fn without_hub(list: Vec<SavedHub>, origin: &str) -> Vec<SavedHub> {
    list.into_iter().filter(|h| h.origin != origin).collect()
}

#[cfg(target_vendor = "apple")]
mod keychain {
    use security_framework::passwords::{delete_generic_password, get_generic_password};

    /// `errSecItemNotFound`
    const NOT_FOUND: i32 = -25300;

    #[cfg(target_os = "ios")]
    const LOCKED: &str = "com.harmony.hubcontrol.hub-token.user-presence";

    fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
        match get_generic_password(service, account) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(format!("keychain error {}", e.code())),
        }
    }

    #[cfg(target_os = "ios")]
    pub fn get(account: &str) -> Result<Option<Vec<u8>>, String> {
        // Migrate older tokens before use. Never return the unprotected copy,
        // including after cancellation of the system authentication prompt.
        if let Some(bytes) = read(LOCKED, account)? {
            return Ok(Some(bytes));
        }
        if let Some(old) = read(super::SERVICE, account)? {
            set(account, &old)?;
            return read(LOCKED, account);
        }
        Ok(None)
    }

    #[cfg(target_os = "ios")]
    pub fn set(account: &str, value: &[u8]) -> Result<(), String> {
        use security_framework::{
            access_control::{ProtectionMode, SecAccessControl},
            passwords::{AccessControlOptions, PasswordOptions, set_generic_password_options},
        };
        let mut options = PasswordOptions::new_generic_password(LOCKED, account);
        let acl = SecAccessControl::create_with_protection(
            Some(ProtectionMode::AccessibleWhenPasscodeSetThisDeviceOnly),
            AccessControlOptions::USER_PRESENCE.bits(),
        )
        .map_err(|e| e.to_string())?;
        options.set_access_control(acl);
        // Replace the previous item with a fresh access control policy.
        let _ = delete_generic_password(LOCKED, account);
        set_generic_password_options(value, options).map_err(|e| e.to_string())?;
        let _ = delete_generic_password(super::SERVICE, account);
        Ok(())
    }

    #[cfg(not(target_os = "ios"))]
    pub fn get(account: &str) -> Result<Option<Vec<u8>>, String> {
        read(super::SERVICE, account)
    }

    #[cfg(not(target_os = "ios"))]
    pub fn set(account: &str, value: &[u8]) -> Result<(), String> {
        security_framework::passwords::set_generic_password(super::SERVICE, account, value)
            .map_err(|e| format!("keychain error {}", e.code()))
    }

    pub fn delete(account: &str) -> bool {
        let remove = |service| match delete_generic_password(service, account) {
            Ok(()) => true,
            Err(e) => e.code() == NOT_FOUND,
        };
        let removed = remove(super::SERVICE);
        #[cfg(target_os = "ios")]
        let removed = remove(LOCKED) && removed;
        removed
    }
}

/// May display the system Face ID / passcode prompt. Call off the UI thread.
pub fn load_login(origin: &str) -> Result<Option<StoredLogin>, String> {
    #[cfg(target_vendor = "apple")]
    {
        keychain::get(origin)?
            .map(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()))
            .transpose()
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = origin;
        Ok(None)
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

pub fn forget_login(origin: &str) -> bool {
    #[cfg(target_vendor = "apple")]
    {
        keychain::delete(origin)
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = origin;
        true
    }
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
    use super::*;

    #[test]
    fn the_hub_list_keeps_the_last_used_first() {
        let list = with_hub(Vec::new(), "http://10.0.0.5:8089", None);
        assert_eq!(list[0].name, "10.0.0.5");
        let list = with_hub(list, "http://10.0.0.9:8089", Some("Den"));
        let list = with_hub(list, "http://10.0.0.5:8089", Some("Living room"));
        let names: Vec<_> = list.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Living room", "Den"]);
        // a later open without a name keeps the one it had
        let list = with_hub(list, "http://10.0.0.9:8089", None);
        assert_eq!(list[0].name, "Den");
        let list = without_hub(list, "http://10.0.0.9:8089");
        assert_eq!(list.len(), 1);
        assert_eq!(shown_address("http://hub.local:8080"), "hub.local:8080");
    }

    #[test]
    fn picker_memory_follows_the_address_only() {
        let mut list: Vec<SavedHub> = serde_json::from_str(r#"[{"origin":"http://a","name":"Den"}]"#).unwrap();
        assert_eq!(list[0].ram_label(), "RAM unknown");
        list[0].ram_mb = Some(32);
        let list = with_hub(list, "http://b", Some("Den"));
        assert_eq!(list[0].ram_label(), "RAM unknown");
        let list = with_hub(list, "http://a", None);
        assert_eq!(list[0].ram_label(), "32 MB RAM");
        let list = with_hub(without_hub(list, "http://a"), "http://a", None);
        assert_eq!(list[0].ram_label(), "RAM unknown");
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_798), (2026, 12, 11));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
