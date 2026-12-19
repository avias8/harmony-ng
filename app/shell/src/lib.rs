//! The Tauri 2 shell of the Harmony-NG app.
//!
//! The web UI (`app/ui`) is the whole interface; the shell adds what a page served by the Hub
//! cannot do on its own:
//!
//! - Hub API calls and the WebSocket go through the Rust side (`tauri-plugin-http`,
//!   `tauri-plugin-websocket`), because the Hub refuses requests whose `Origin` is not its own
//!   or `localhost` (docs/API.md, "Requests from web pages"), and the app's origin is
//!   `tauri://localhost`.
//! - Hub discovery (`_harmony-ng._tcp`): through the system's DNS-SD API on macOS and iOS
//!   (`bonjour.rs`; no multicast entitlement needed), over raw mDNS (`mdns-sd`) on Linux and
//!   Windows. Android has none yet and takes the Hub's address by hand.
//! - Apple Keychain in `credentials.rs`, and on Windows a separate local account
//!   bridge in `windows_accounts.rs`. The Windows WebView keeps no persistent grant.

use serde::Serialize;

#[cfg(target_vendor = "apple")]
mod bonjour;
mod credentials;
#[cfg(windows)]
mod windows_accounts;

/// The Bonjour service every Harmony-NG Hub advertises (payload/source mDNS responder).
#[cfg_attr(any(target_vendor = "apple", target_os = "android"), allow(dead_code))]
const HUB_SERVICE: &str = "_harmony-ng._tcp.local.";

/// One Hub found on the network.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredHub {
    /// Stable Hub id from the TXT record (`id=`), or the instance name.
    pub id: String,
    /// Friendly name (`name=`), falling back to the instance name.
    pub name: String,
    /// `http://<ipv4>:<port>`, ready for the UI's `setBaseUrl`.
    pub origin: String,
    /// Firmware version from the TXT record (`ver=`), if present.
    pub version: Option<String>,
    /// Whether sign-in is on (`auth=1`).
    pub auth: bool,
}

/// Blocking Hub browse; `discover_hubs` runs it off the async runtime.
#[cfg(target_vendor = "apple")]
pub fn discover(timeout_ms: u64) -> Result<Vec<DiscoveredHub>, String> {
    bonjour::discover(std::time::Duration::from_millis(
        timeout_ms.clamp(200, 10_000),
    ))
}

/// Blocking Hub browse; `discover_hubs` runs it off the async runtime.
#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
pub fn discover(timeout_ms: u64) -> Result<Vec<DiscoveredHub>, String> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};
    use std::time::{Duration, Instant};

    let daemon = ServiceDaemon::new().map_err(|e| format!("mDNS unavailable: {e}"))?;
    let rx = daemon
        .browse(HUB_SERVICE)
        .map_err(|e| format!("mDNS browse failed: {e}"))?;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(200, 10_000));
    let mut hubs: Vec<DiscoveredHub> = Vec::new();

    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(event) = rx.recv_timeout(left) else {
            break;
        };
        let ServiceEvent::ServiceResolved(info) = event else {
            continue;
        };
        // Prefer IPv4: the Hub's link-local IPv6 needs a zone id a URL cannot carry portably.
        let Some(ip) = info
            .get_addresses()
            .iter()
            .find(|a| a.is_ipv4())
            .or_else(|| info.get_addresses().iter().next())
            .copied()
        else {
            continue;
        };
        let host = match ip {
            std::net::IpAddr::V4(v4) => v4.to_string(),
            std::net::IpAddr::V6(v6) => format!("[{v6}]"),
        };
        let instance = info
            .get_fullname()
            .strip_suffix(&format!(".{HUB_SERVICE}"))
            .unwrap_or(info.get_fullname())
            .to_string();
        let txt = |k: &str| info.get_property_val_str(k).map(str::to_string);
        let hub = DiscoveredHub {
            id: txt("id").unwrap_or_else(|| instance.clone()),
            name: txt("name").unwrap_or(instance),
            origin: format!("http://{host}:{}", info.get_port()),
            version: txt("ver"),
            auth: txt("auth").as_deref() == Some("1"),
        };
        if !hubs.iter().any(|h| h.id == hub.id) {
            hubs.push(hub);
        }
    }
    let _ = daemon.shutdown();
    hubs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(hubs)
}

#[cfg(target_os = "android")]
pub fn discover(_timeout_ms: u64) -> Result<Vec<DiscoveredHub>, String> {
    Err("unsupported".into())
}

/// Browses for Hubs for `timeout_ms` (default 2500) and returns what answered.
/// Fails with `"unsupported"` where the platform has no discovery yet (Android).
/// iOS asks `NWBrowser` first (plugin `hng-bonjour`) and falls back to DNS-SD.
#[tauri::command]
async fn discover_hubs<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    timeout_ms: Option<u64>,
) -> Result<Vec<DiscoveredHub>, String> {
    let timeout = timeout_ms.unwrap_or(2500);
    #[cfg(not(target_os = "ios"))]
    let _ = &app;
    let result = tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "ios")]
        {
            let nw = ios_browse(&app, timeout);
            #[cfg(debug_assertions)]
            debug_log(&format!("nwbrowser: {nw:?}"));
            if let Ok(hubs) = &nw {
                if !hubs.is_empty() {
                    return nw;
                }
            }
        }
        discover(timeout)
    })
    .await
    .map_err(|e| e.to_string())?;
    #[cfg(debug_assertions)]
    debug_log(&format!("discover_hubs({timeout} ms): {result:?}"));
    result
}

#[cfg(target_os = "ios")]
fn ios_browse<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    timeout_ms: u64,
) -> Result<Vec<DiscoveredHub>, String> {
    use tauri_plugin_hng_bonjour::HngBonjourExt;
    let plugin = app.hng_bonjour().ok_or("hng-bonjour not loaded")?;
    let found = plugin.browse(timeout_ms).map_err(|e| e.to_string())?;
    let mut hubs: Vec<DiscoveredHub> = found
        .into_iter()
        .map(|h| DiscoveredHub {
            id: h
                .txt
                .get("id")
                .cloned()
                .unwrap_or_else(|| h.instance.clone()),
            name: h.txt.get("name").cloned().unwrap_or(h.instance),
            origin: h.origin,
            version: h.txt.get("ver").cloned(),
            auth: h.txt.get("auth").map(String::as_str) == Some("1"),
        })
        .collect();
    hubs.sort_by(|a, b| a.name.cmp(&b.name));
    hubs.dedup_by(|a, b| a.id == b.id);
    Ok(hubs)
}

/// Debug builds: stderr and a line in `$TMPDIR/hng-app.log` (the iOS simulator drops stderr).
#[cfg(debug_assertions)]
pub(crate) fn debug_log(line: &str) {
    use std::io::Write;
    eprintln!("{line}");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("hng-app.log"))
    {
        let _ = writeln!(f, "{line}");
    }
}

/// Debug builds only: the Hub origin in the `HNG_HUB` environment variable, so a test run can
/// open straight onto a Hub (`SIMCTL_CHILD_HNG_HUB=http://10.0.0.5:8089 xcrun simctl launch …`).
/// Release builds always answer `None`.
#[tauri::command]
fn shell_hub_override() -> Option<String> {
    if cfg!(debug_assertions) {
        std::env::var("HNG_HUB").ok().filter(|v| !v.is_empty())
    } else {
        None
    }
}

/// The platform the shell runs on, so the UI can word its hints (`macos`, `ios`, ...).
#[tauri::command]
fn shell_platform() -> &'static str {
    std::env::consts::OS
}

// The Hub-served web UI and remote pages must never receive native credentials.
// Only the bundled main view may ask, and the OS confirms the user's selection.
#[tauri::command]
async fn pick_hub_password(window: tauri::WebviewWindow) -> Result<Option<(String, String)>, ()> {
    #[cfg(target_vendor = "apple")]
    {
        let local = || {
            window.label() == "main"
                && window
                    .url()
                    .is_ok_and(|url| url.scheme() == "tauri" && url.host_str() == Some("localhost"))
        };
        if !local() {
            return Err(());
        }
        let picked = hng_apple_passwords::pick().await.map_err(|_| ())?;
        if !local() {
            return Err(());
        }
        Ok(picked.map(|login| (login.username, login.password)))
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = window;
        Err(())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "ios")]
    let builder = builder.plugin(tauri_plugin_hng_bonjour::init());
    let builder = builder
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_websocket::init())
        .invoke_handler(tauri::generate_handler![
            discover_hubs,
            #[cfg(windows)]
            windows_accounts::windows_account,
            shell_platform,
            pick_hub_password,
            shell_hub_override,
            credentials::credential_get,
            credentials::credential_set,
            credentials::credential_delete,
            credentials::shell_device_name
        ]);

    #[cfg(desktop)]
    let builder = builder.setup(|app| {
        desktop::install_menu(app)?;
        Ok(())
    });

    builder
        .run(tauri::generate_context!())
        .expect("error while running the Harmony-NG app");
}

#[cfg(desktop)]
mod desktop {
    use serde::{Deserialize, Serialize};
    use std::path::PathBuf;
    use tauri::menu::{Menu, MenuItem, Submenu};
    use tauri::{App, Manager, PhysicalPosition, PhysicalSize, WindowEvent};

    const MIN_WIDTH: u32 = 380;
    const MIN_HEIGHT: u32 = 480;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub(super) struct SavedWindowState {
        pub x: i32,
        pub y: i32,
        pub width: u32,
        pub height: u32,
    }

    impl SavedWindowState {
        pub(super) fn is_valid_size(&self) -> bool {
            self.width >= MIN_WIDTH && self.height >= MIN_HEIGHT
        }

        pub(super) fn intersects_rect(
            &self,
            rx: i32,
            ry: i32,
            rw: u32,
            rh: u32,
        ) -> bool {
            let right = i64::from(self.x) + i64::from(self.width);
            let bottom = i64::from(self.y) + i64::from(self.height);
            let r_right = i64::from(rx) + i64::from(rw);
            let r_bottom = i64::from(ry) + i64::from(rh);
            i64::from(self.x) < r_right
                && right > i64::from(rx)
                && i64::from(self.y) < r_bottom
                && bottom > i64::from(ry)
        }
    }

    fn state_path(app: &App) -> Option<PathBuf> {
        app.path()
            .app_config_dir()
            .ok()
            .map(|dir| dir.join("window-state.json"))
    }

    fn load_window_state(path: &PathBuf) -> Option<SavedWindowState> {
        let text = std::fs::read_to_string(path).ok()?;
        let state: SavedWindowState = serde_json::from_str(&text).ok()?;
        state.is_valid_size().then_some(state)
    }

    fn save_window_state(path: &PathBuf, win: &tauri::WebviewWindow) {
        if win.is_minimized().unwrap_or(false) {
            return;
        }
        let (Ok(pos), Ok(size)) = (win.outer_position(), win.inner_size()) else {
            return;
        };
        let state = SavedWindowState {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
        };
        if !state.is_valid_size() {
            return;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&state) {
            let _ = std::fs::write(path, json);
        }
    }

    /// Restore the saved main window position/size when it falls on a connected display and save updates.
    fn attach_window_state(app: &App) {
        let Some(path) = state_path(app) else {
            return;
        };
        let Some(win) = app.get_webview_window("main") else {
            return;
        };
        if let Some(saved) = load_window_state(&path) {
            let on_screen = win
                .available_monitors()
                .ok()
                .map(|monitors| {
                    monitors.iter().any(|m| {
                        let p = m.position();
                        let s = m.size();
                        saved.intersects_rect(p.x, p.y, s.width, s.height)
                    })
                })
                .unwrap_or(false);
            if on_screen {
                let _ = win.set_size(PhysicalSize::new(saved.width, saved.height));
                let _ = win.set_position(PhysicalPosition::new(saved.x, saved.y));
            }
        }
        let win_handle = win.clone();
        win.on_window_event(move |event| match event {
            WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::CloseRequested { .. } => {
                save_window_state(&path, &win_handle);
            }
            _ => {}
        });
    }

    /// The default menu (keeps Edit > Copy/Paste) plus a Hub menu with "Switch Hub…".
    pub fn install_menu(app: &mut App) -> tauri::Result<()> {
        let handle = app.handle();
        let menu = Menu::default(handle)?;
        let switch = MenuItem::with_id(
            handle,
            "switch-hub",
            "Switch Hub…",
            true,
            Some("CmdOrCtrl+Shift+H"),
        )?;
        menu.append(&Submenu::with_items(handle, "Hub", true, &[&switch])?)?;
        app.set_menu(menu)?;
        app.on_menu_event(|app, event| {
            if event.id() == "switch-hub" {
                if let Some(win) = app.get_webview_window("main") {
                    // Same key as app/ui/src/lib/platform/shell.ts.
                    let _ = win.eval("localStorage.removeItem('hng.shell.hub');location.reload()");
                }
            }
        });
        attach_window_state(app);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovered_hub_serialises_camel_case() {
        let hub = DiscoveredHub {
            id: "x".into(),
            name: "Theatre Hub".into(),
            origin: "http://10.0.0.2:8089".into(),
            version: Some("4.0.0".into()),
            auth: true,
        };
        let json = serde_json::to_value(&hub).unwrap();
        assert_eq!(json["origin"], "http://10.0.0.2:8089");
        assert_eq!(json["auth"], true);
    }

    #[cfg(desktop)]
    #[test]
    fn saved_window_state_round_trips_and_checks_bounds() {
        let state = desktop::SavedWindowState {
            x: 120,
            y: 80,
            width: 1090,
            height: 730,
        };
        let json = serde_json::to_string(&state).unwrap();
        let decoded: desktop::SavedWindowState = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, state);
        assert!(decoded.is_valid_size());
        assert!(decoded.intersects_rect(0, 0, 1920, 1080));
        assert!(!decoded.intersects_rect(2000, 0, 1920, 1080));
        let tiny = desktop::SavedWindowState {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        assert!(!tiny.is_valid_size());
    }
}
