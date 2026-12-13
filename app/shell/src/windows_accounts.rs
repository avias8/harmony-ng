//! Windows only. The renderer uses a short-lived handle per sign-in. Passwords go
//! straight to the selected local Hub. Vault records are never loaded by JS.
use hng_hub_account::{
    self as hub, Access, Accounts, App, Attempt, Error, Mode, Profile, SystemVault, Target, Wire,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    net::IpAddr,
    sync::{LazyLock, Mutex},
    time::Duration,
};
use zeroize::Zeroizing;

const CLIENT: App = App::Shell;
static VAULT: LazyLock<SystemVault> = LazyLock::new(SystemVault::default);
static SELECTION: LazyLock<Mutex<View>> = LazyLock::new(|| Mutex::new(View::default()));

struct Local;
impl Wire for Local {
    fn exchange(
        &self,
        ip: IpAddr,
        method: &'static str,
        path: &str,
        token: Option<&str>,
        body: Option<&str>,
    ) -> Result<(u16, Vec<u8>), Error> {
        if !hub::local(ip) || !valid_path(path) {
            return Err(Error::Address);
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(Duration::from_secs(9)))
            .http_status_as_error(false)
            .build()
            .into();
        let url = format!(
            "http://{}{}",
            std::net::SocketAddr::new(ip, hub::PORT),
            path
        );
        macro_rules! auth {
            ($req:expr) => {{
                let r = $req;
                if let Some(t) = token {
                    r.header("authorization", format!("Bearer {t}"))
                } else {
                    r
                }
            }};
        }
        let mut reply = match method {
            "GET" => auth!(agent.get(&url)).call(),
            "POST" => auth!(agent.post(&url))
                .content_type("application/json")
                .send(body.unwrap_or_default()),
            "PUT" => auth!(agent.put(&url))
                .content_type("application/json")
                .send(body.unwrap_or_default()),
            "PATCH" => auth!(agent.patch(&url))
                .content_type("application/json")
                .send(body.unwrap_or_default()),
            "DELETE" => auth!(agent.delete(&url)).call(),
            _ => return Err(Error::Invalid),
        }
        .map_err(|_| Error::Unreachable)?;
        let status = reply.status().as_u16();
        if (300..400).contains(&status) {
            return Err(Error::Address);
        }
        let bytes = reply
            .body_mut()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| Error::Invalid)?;
        Ok((status, bytes))
    }
}
fn api() -> Accounts<'static> {
    Accounts {
        app: CLIENT,
        wire: &Local,
        vault: &*VAULT,
    }
}
fn valid_path(path: &str) -> bool {
    (path == "/health" || path.starts_with("/api/"))
        && !path.contains(['\\', '#', '\r', '\n'])
        && !path.contains("/../")
        && !path.split('?').next().unwrap_or_default().contains('%')
}

/// Never accept a scheme, port override, credential, path or query as the
/// hostname. The legacy shell capability is limited to local HTTP on 8089.
fn host(origin: &str) -> Result<&str, Error> {
    let bare = origin
        .strip_prefix("http://")
        .and_then(|v| v.strip_suffix(":8089"))
        .ok_or(Error::Address)?;
    let value = bare
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(bare);
    if value.is_empty()
        || value.trim() != value
        || value.contains(['@', '/', '?', '#', '\\'])
        || hub::reserved(value)
        || (value.contains(':') && value.parse::<std::net::Ipv6Addr>().is_err())
    {
        return Err(Error::Address);
    }
    Ok(value)
}

#[derive(Default)]
struct View {
    generation: u64,
    target: Option<Target>,
    attempt: Attempt,
    login: Option<Access>,
    serial: u64,
}
impl View {
    fn change(&mut self) -> (u64, Attempt) {
        self.attempt.cancel();
        self.generation += 1;
        self.target = None;
        self.login = None;
        self.attempt = Attempt::default();
        (self.generation, self.attempt.clone())
    }
    fn check(&self, epoch: u64) -> Result<&Target, Error> {
        if epoch != self.generation || !self.attempt.active() {
            return Err(Error::Cancelled);
        }
        self.target.as_ref().ok_or(Error::Cancelled)
    }
    fn marker(&self) -> String {
        format!("native-{}-{}", self.generation, self.serial)
    }
    fn access(
        &self,
        epoch: u64,
        origin: &str,
        marker: Option<&str>,
    ) -> Result<(Target, Option<Access>), Error> {
        let target = self.check(epoch)?;
        if target.origin() != origin {
            return Err(Error::Changed);
        }
        let grant = if let Some(id) = marker {
            if id != self.marker() {
                return Err(Error::Revoked);
            }
            let access = self.login.as_ref().ok_or(Error::Revoked)?;
            if access.target() != target {
                return Err(Error::Changed);
            }
            Some(access.clone())
        } else {
            None
        };
        Ok((target.clone(), grant))
    }
}
fn state() -> Result<std::sync::MutexGuard<'static, View>, Error> {
    SELECTION.lock().map_err(|_| Error::Cancelled)
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    Select {
        origin: String,
        unit: Option<String>,
    },
    Profiles,
    SignIn {
        epoch: u64,
        username: String,
        password: String,
        remember: bool,
    },
    Restore {
        epoch: u64,
        profile: Option<Profile>,
    },
    Forget {
        profile: Profile,
    },
    SignOut {
        epoch: u64,
        marker: String,
    },
    Cancel {
        epoch: u64,
    },
    Http {
        epoch: u64,
        origin: String,
        marker: Option<String>,
        method: String,
        path: String,
        body: Option<String>,
    },
    Socket {
        epoch: u64,
        origin: String,
        marker: Option<String>,
    },
}

fn select(origin: &str, unit: Option<&str>) -> Result<Value, Error> {
    let (epoch, attempt) = state()?.change();
    let name = host(origin)?;
    let ip = hub::local_address(name)?;
    let chosen = if let Some(id) = unit {
        let IpAddr::V4(address) = ip else {
            return Err(Error::Address);
        };
        Some(hub::mdns::FoundHub {
            address,
            id: id.into(),
            name: String::new(),
            version: None,
            auth: false,
        })
    } else {
        None
    };
    let target = Target::select(&ip.to_string(), chosen.as_ref())?;
    let (status, bytes) = Local.exchange(ip, "GET", "/health", None, None)?;
    let info: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
    if status != 200 || info["service"] != "hub_daemon" || info["status"] != "ok" {
        return Err(Error::Invalid);
    }
    let profiles = api().for_hub(&target);
    let reply = json!({"epoch":epoch,"name":target.name(),"origin":target.origin(),
        "canRemember":target.identified()&&profiles.is_ok(),"saved":profiles.unwrap_or_default(),
        "autoFill":hub::AUTOFILL_URL,"warning":hub::HTTP_WARNING});
    let mut view = state()?;
    if !view.attempt.current(&attempt) {
        return Err(Error::Cancelled);
    }
    view.target = Some(target);
    Ok(reply)
}
fn sign(
    epoch: u64,
    login: impl FnOnce(&Target, &Attempt) -> Result<Option<Access>, Error>,
) -> Result<Value, Error> {
    let (target, attempt) = {
        let mut view = state()?;
        let t = view.check(epoch)?.clone();
        view.attempt.cancel();
        view.attempt = Attempt::default();
        view.login = None;
        (t, view.attempt.clone())
    };
    let Some(access) = login(&target, &attempt)? else {
        return Ok(Value::Null);
    };
    let mut view = state()?;
    if !view.attempt.current(&attempt) || view.check(epoch)? != access.target() {
        return Err(Error::Cancelled);
    }
    view.serial += 1;
    let reply = json!({"token":view.marker(),"tokenId":Value::Null,"username":access.username(),"role":access.role(),
        "notice":access.notice,"remembered":access.profile().is_some()});
    view.login = Some(access);
    Ok(reply)
}

fn checked(
    epoch: u64,
    origin: &str,
    marker: Option<&str>,
) -> Result<(Target, Option<Access>), Error> {
    let (target, access) = state()?.access(epoch, origin, marker)?;
    if let Some(a) = &access {
        a.target().verify()?
    }
    // Check again after the blocking identity probe.
    state()?.access(epoch, origin, marker)?;
    Ok((target, access))
}

fn run(action: Action) -> Result<Value, Error> {
    match action {
        Action::Select { origin, unit } => select(&origin, unit.as_deref()),
        Action::Profiles => Ok(json!(api().profiles()?)),
        Action::Forget { profile } => {
            if !api().profiles()?.contains(&profile) {
                return Err(Error::Changed);
            }
            api().forget(&profile)?;
            Ok(Value::Null)
        }
        Action::Cancel { epoch } => {
            let mut view = state()?;
            if epoch == view.generation {
                view.change();
            }
            Ok(Value::Null)
        }
        Action::SignIn {
            epoch,
            username,
            password,
            remember,
        } => {
            let secret = Zeroizing::new(password);
            let mode = if remember { Mode::Remember } else { Mode::Once };
            sign(epoch, |target, attempt| {
                api()
                    .sign_in(target, &username, &secret, mode, attempt)
                    .map(Some)
            })
        }
        Action::Restore { epoch, profile } => sign(epoch, |target, attempt| {
            api().restore(target, profile.as_ref(), attempt)
        }),
        Action::SignOut { epoch, marker } => {
            let access = {
                let mut view = state()?;
                view.check(epoch)?;
                if marker != view.marker() {
                    return Err(Error::Cancelled);
                }
                view.attempt.cancel();
                view.attempt = Attempt::default();
                view.login.take().ok_or(Error::Revoked)?
            };
            api().sign_out(&access)?;
            Ok(Value::Null)
        }
        Action::Http {
            epoch,
            origin,
            marker,
            method,
            path,
            body,
        } => {
            let method = match method.as_str() {
                "GET" => "GET",
                "POST" => "POST",
                "PUT" => "PUT",
                "PATCH" => "PATCH",
                "DELETE" if body.is_none() => "DELETE",
                _ => return Err(Error::Invalid),
            };
            if path.starts_with("/api/auth/") && !(path == "/api/auth/me" && method == "GET") {
                return Err(Error::Permission);
            }
            let (target, grant) = checked(epoch, &origin, marker.as_deref())?;
            let (status, bytes) = Local.exchange(
                target.ip(),
                method,
                &path,
                grant.as_ref().map(Access::bearer),
                body.as_deref(),
            )?;
            let mut view = state()?;
            view.access(epoch, &origin, marker.as_deref())?;
            // A rejection belongs exclusively to the grant used for this
            // request. A late 401 must never forget a newer login. No retry.
            if status == 401 && grant.is_some() {
                view.login = None;
                drop(view);
                if let Some(profile) = grant.as_ref().and_then(Access::profile) {
                    let _ = api().forget(profile);
                }
            }
            let text = if status >= 400 {
                String::from("{}")
            } else {
                String::from_utf8(bytes).map_err(|_| Error::Invalid)?
            };
            Ok(json!({"status":status,"body":text}))
        }
        Action::Socket {
            epoch,
            origin,
            marker,
        } => {
            // Only transiently passed to tauri-plugin-websocket in a header.
            // No grant belongs in a URL, WebView storage or console output.
            let (_, access) = checked(epoch, &origin, marker.as_deref())?;
            Ok(json!(access.as_ref().map(Access::bearer)))
        }
    }
}

#[derive(serde::Serialize)]
pub struct Problem {
    prompt: &'static str,
}

// Match the Apple picker's local-view boundary. Never return a grant or
// native response to a WebView that navigated away while we were waiting.
fn account_window(label: &str, url: &tauri::Url) -> bool {
    if label != "main" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let packaged = matches!(url.scheme(), "http" | "https")
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none();
    let dev = cfg!(debug_assertions)
        && url.scheme() == "http"
        && url.host_str() == Some("localhost")
        && url.port() == Some(5173);
    packaged || dev
}

#[tauri::command]
pub async fn windows_account(
    window: tauri::WebviewWindow,
    action: Action,
) -> Result<Value, Problem> {
    let local = || {
        window
            .url()
            .is_ok_and(|url| account_window(window.label(), &url))
    };
    let cancelled = || Problem {
        prompt: Error::Cancelled.message(),
    };
    if !local() {
        return Err(cancelled());
    }
    let reply = tauri::async_runtime::spawn_blocking(move || {
        run(action).map_err(|e| Problem {
            prompt: e.message(),
        })
    })
    .await
    .map_err(|_| cancelled())?;
    if !local() {
        return Err(cancelled());
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_packaged_main_window_can_use_the_native_account_command() {
        let valid = |label: &str, url: &str| account_window(label, &url.parse().unwrap());
        assert!(valid("main", "http://tauri.localhost/"));
        assert!(valid("main", "https://tauri.localhost/index.html#/control"));
        assert!(!valid("aux", "http://tauri.localhost/"));
        for url in [
            "http://tauri.localhost:8089/",
            "https://tauri.localhost.example/",
            "https://user@tauri.localhost/",
            hub::AUTOFILL_URL,
            "http://192.168.1.25:8089/",
        ] {
            assert!(!valid("main", url));
        }
    }
    #[test]
    fn origin_and_route_are_separate_and_never_accept_identifier_or_gateway() {
        assert_eq!(host("http://hub.local:8089"), Ok("hub.local"));
        for value in [
            "http://name@hub:8089",
            "https://hub.local:8089",
            "http://hub.local:8090",
            "http://hub.local:8089/path",
            "http://HARMONY-NG.downwithmusk.CA.:8089",
            hub::AUTOFILL_URL,
        ] {
            assert!(host(value).is_err())
        }
        assert!(valid_path("/api/activity"));
        assert!(!valid_path("//other-host/health"));
        assert!(!valid_path("/api/path\r\nX-Test"));
    }
    #[test]
    fn changing_view_cancels_native_attempt_and_rejects_stale_commands() {
        let mut view = View::default();
        let (first, a) = view.change();
        let (second, b) = view.change();
        assert!(!a.active() && b.active() && first != second);
        assert!(view.check(first).is_err());
        assert!(view
            .access(second, "http://192.168.1.10:8089", Some("native-1-2"))
            .is_err());
    }
}
