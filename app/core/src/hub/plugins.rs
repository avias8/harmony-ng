//! Plugins on a Hub that runs Harmony-NG: what it has, what it can get, install, update and
//! remove, through its REST API (`docs/PLUGINS.md`, `payload/source/http_api_plugins.c`).
//!
//! - **Sign-in.** A plugin runs as root, so the Hub refuses installs while its authentication is
//!   off (`403`), and with it on they need an admin session. [`auth`] says which; [`sign_in`]
//!   gets a session token; [`turn_on_sign_in`] makes the admin account and turns authentication
//!   on first. The token is kept by the caller, in memory only.
//! - **The library.** The plugins built into this app ([`built_in`], `plugins.json`: pinned
//!   download URLs and SHA-256s), then the Hub's own marketplace (its repositories), then what
//!   the Hub has that neither lists. [`library`] merges them by id, the first list winning.
//! - **Install and update** are the same request: the Hub downloads the archive itself, checks its
//!   SHA-256, unpacks it beside the old one and swaps them (pairings in `plugin-data` stay). It
//!   needs the unpacked size plus [`RESERVE`] free on `/data` while the old copy is still there;
//!   [`fits`] checks that first, for an entry that knows its size.
//! - **Remove**: the plugin's files go; its data stays in `plugin-data`.

use std::cmp::Ordering;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::net::{self, Host, NetError, Request, Response};

/// What the Hub keeps free on `/data` beyond a plugin's files (`PLUGIN_FLASH_RESERVE`).
pub const RESERVE: u64 = 256 * 1024;

/// An ordinary request.
const TIMEOUT: Duration = Duration::from_secs(10);
/// An install: the Hub downloads for up to two minutes (`FETCH_ARCHIVE_MAX_MS`), then unpacks.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(180);

/// Why a plugin request failed.
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error(transparent)]
    Net(#[from] NetError),
    /// The Hub installs no plugin while its authentication is off.
    #[error("the Hub's sign-in is off: turn it on to install plugins (a plugin runs as root)")]
    SignInOff,
    /// The request needs a session, or the session ended.
    #[error("sign in to the Hub first")]
    SignInNeeded,
    #[error("wrong user name or password")]
    WrongPassword,
    /// Too many wrong passwords from this address.
    #[error("too many wrong passwords: wait {seconds} seconds")]
    Locked { seconds: u64 },
    /// The Hub answered with an error of its own.
    #[error("the Hub refused: {message}")]
    Refused { status: u16, message: String },
    /// The answer is not what the Hub sends.
    #[error("the Hub's answer was not understood: {0}")]
    BadAnswer(String),
}

/// The caller's standing on the Hub (`GET /api/auth/me`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Auth {
    pub auth_enabled: bool,
    pub authenticated: bool,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

/// A Hub and the session token used with it.
#[derive(Clone)]
pub struct Session {
    pub host: Host,
    port: u16,
    token: Option<String>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // never the token itself
        f.debug_struct("Session")
            .field("host", &self.host)
            .field("signed_in", &self.token.is_some())
            .finish()
    }
}

impl Session {
    /// A session with no token: for reading a Hub whose authentication is off.
    pub fn open(host: Host) -> Self {
        Self {
            host,
            port: net::API_PORT,
            token: None,
        }
    }

    /// A signed-in session that is never sent anywhere: for an app's simulated Hub, which
    /// answers in memory.
    pub fn simulated(host: Host) -> Self {
        Self {
            host,
            port: net::API_PORT,
            token: Some(String::new()),
        }
    }

    /// Signed in.
    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    /// The session token, for another of the Hub's routes or its WebSocket. Never log it.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref().filter(|t| !t.is_empty())
    }

    fn send(&self, request: Request<'_>, timeout: Duration) -> Result<Response, PluginError> {
        Ok(net::request(
            &self.host,
            self.port,
            &request.with_token(self.token.as_deref()),
            timeout,
        )?)
    }
}

/// The Hub's `{"ok": false, "error": "..."}`, or the status alone.
fn hub_error(response: &Response) -> String {
    serde_json::from_slice::<serde_json::Value>(&response.body)
        .ok()
        .and_then(|v| v.get("error")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("HTTP {}", response.status))
}

/// The answer's JSON, or why not: `401` means a session is needed.
fn answer<T: for<'de> Deserialize<'de>>(response: Response) -> Result<T, PluginError> {
    match response.status {
        200 => serde_json::from_slice(&response.body)
            .map_err(|e| PluginError::BadAnswer(e.to_string())),
        401 => Err(PluginError::SignInNeeded),
        status => Err(PluginError::Refused {
            status,
            message: hub_error(&response),
        }),
    }
}

/// Whether the Hub's authentication is on, and what an unsigned caller is.
pub fn auth(host: &Host) -> Result<Auth, PluginError> {
    auth_with(&Session::open(host.clone()))
}

fn auth_with(open: &Session) -> Result<Auth, PluginError> {
    answer(open.send(Request::get("/api/auth/me"), TIMEOUT)?)
}

/// Signs in; the session lasts 24 hours on the Hub.
pub fn sign_in(host: &Host, username: &str, password: &str) -> Result<Session, PluginError> {
    sign_in_with(Session::open(host.clone()), username, password)
}

fn sign_in_with(open: Session, username: &str, password: &str) -> Result<Session, PluginError> {
    let body = json!({ "username": username, "password": password }).to_string();
    let response = open.send(Request::post("/api/auth/token", &body), TIMEOUT)?;
    match response.status {
        401 => return Err(PluginError::WrongPassword),
        429 => {
            let seconds = serde_json::from_slice::<serde_json::Value>(&response.body)
                .ok()
                .and_then(|v| v.get("retry_after")?.as_u64())
                .unwrap_or(2);
            return Err(PluginError::Locked { seconds });
        }
        _ => {}
    }
    #[derive(Deserialize)]
    struct Token {
        access_token: String,
    }
    let token: Token = answer(response)?;
    Ok(Session {
        token: Some(token.access_token),
        ..open
    })
}

/// Turns the Hub's authentication on with this admin account, then signs in with it. Only for a
/// Hub whose authentication is off: every LAN client is admin there, so the request needs none.
pub fn turn_on_sign_in(
    host: &Host,
    username: &str,
    password: &str,
) -> Result<Session, PluginError> {
    turn_on_with(Session::open(host.clone()), username, password)
}

fn turn_on_with(open: Session, username: &str, password: &str) -> Result<Session, PluginError> {
    let body = json!({
        "action": "auth",
        "authEnabled": true,
        "authUsername": username,
        "authPassword": password,
    })
    .to_string();
    let response = open.send(Request::post("/api/system-action", &body), TIMEOUT)?;
    let _: serde_json::Value = answer(response)?;
    sign_in_with(open, username, password)
}

/// A plugin the Hub has (`GET /api/plugins`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub running: bool,
    /// `false`: built for another platform; the Hub does not start it.
    #[serde(default = "yes")]
    pub compatible: bool,
}

fn yes() -> bool {
    true
}

/// The Hub's plugin storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Storage {
    pub free_bytes: u64,
    pub total_bytes: u64,
}

/// What the Hub has.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OnHub {
    pub plugins: Vec<Installed>,
    #[serde(default)]
    pub storage: Option<Storage>,
}

pub fn on_hub(session: &Session) -> Result<OnHub, PluginError> {
    answer(session.send(Request::get("/api/plugins"), TIMEOUT)?)
}

/// How a plugin pairs with something outside the Hub, for the help shown after its install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pairing {
    /// A Matter bridge: Apple Home, Google Home (its code is in its log: [`MATTER_CODE_COMMAND`]).
    Matter,
}

/// Where an offer comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// Built into this app.
    #[default]
    BuiltIn,
    /// The Hub's marketplace.
    Hub,
}

/// A plugin that can be installed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub download_url: String,
    pub sha256: String,
    /// The Hub can run it (its platform and version); the marketplace says.
    #[serde(default = "yes")]
    pub compatible: bool,
    #[serde(default)]
    pub incompatible_reason: Option<String>,
    /// The files' size once unpacked, for [`fits`]; built-in entries know it.
    #[serde(default)]
    pub unpacked_bytes: Option<u64>,
    #[serde(default)]
    pub pairing: Option<Pairing>,
    #[serde(skip)]
    pub source: Source,
}

/// The plugins built into this app (`plugins.json`).
pub fn built_in() -> Vec<Offer> {
    serde_json::from_str(include_str!("plugins.json")).expect("plugins.json is valid")
}

/// The Hub's marketplace: what its repositories list. An empty list when it cannot reach them.
pub fn marketplace(session: &Session) -> Result<Vec<Offer>, PluginError> {
    #[derive(Deserialize)]
    struct Catalog {
        #[serde(default)]
        marketplace: Vec<serde_json::Value>,
    }
    let catalog: Catalog =
        answer(session.send(Request::get("/api/plugins/marketplace"), TIMEOUT)?)?;
    // an entry this app cannot install (no URL or checksum) is left out rather than failing all
    Ok(catalog
        .marketplace
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Offer>(v).ok())
        .filter(|o| o.sha256.len() == 64)
        .map(|o| Offer {
            source: Source::Hub,
            ..o
        })
        .collect())
}

/// Compares two versions part by part (`0.10.0` after `0.9.1`); a part that is not a number
/// compares as text.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let mut left = a.trim_start_matches('v').split(['.', '-', '+']);
    let mut right = b.trim_start_matches('v').split(['.', '-', '+']);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (Some(_), None) => return Ordering::Greater,
            (None, Some(_)) => return Ordering::Less,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    _ => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// A plugin of the library: what can be installed, what the Hub has, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub offer: Option<Offer>,
    pub installed: Option<Installed>,
}

/// What can be done with an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Not on the Hub.
    Available,
    /// On the Hub at the offered version or later.
    Current,
    /// On the Hub, older than offered.
    UpdateAvailable { installed: String },
    /// On the Hub, offered nowhere: it can only be removed.
    InstalledOnly,
}

impl Entry {
    pub fn id(&self) -> &str {
        self.offer
            .as_ref()
            .map(|o| o.id.as_str())
            .or(self.installed.as_ref().map(|i| i.id.as_str()))
            .unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        self.installed
            .as_ref()
            .map(|i| i.name.as_str())
            .or(self.offer.as_ref().map(|o| o.name.as_str()))
            .unwrap_or_default()
    }

    pub fn description(&self) -> &str {
        self.offer
            .as_ref()
            .map(|o| o.description.as_str())
            .filter(|d| !d.is_empty())
            .or(self
                .installed
                .as_ref()
                .and_then(|i| i.description.as_deref()))
            .unwrap_or_default()
    }

    pub fn state(&self) -> State {
        match (&self.offer, &self.installed) {
            (_, None) => State::Available,
            (None, Some(_)) => State::InstalledOnly,
            (Some(offer), Some(installed)) => {
                if compare_versions(&installed.version, &offer.version) == Ordering::Less {
                    State::UpdateAvailable {
                        installed: installed.version.clone(),
                    }
                } else {
                    State::Current
                }
            }
        }
    }
}

/// The library: `built_in` first, then `market` (the first offer of an id wins), then what the
/// Hub has that neither offers.
pub fn library(built_in: Vec<Offer>, market: Vec<Offer>, on_hub: &OnHub) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for offer in built_in.into_iter().chain(market) {
        if entries.iter().any(|e| e.id() == offer.id) {
            continue;
        }
        let installed = on_hub.plugins.iter().find(|p| p.id == offer.id).cloned();
        entries.push(Entry {
            offer: Some(offer),
            installed,
        });
    }
    for plugin in &on_hub.plugins {
        if !entries.iter().any(|e| e.id() == plugin.id) {
            entries.push(Entry {
                offer: None,
                installed: Some(plugin.clone()),
            });
        }
    }
    entries
}

/// Not enough room on the Hub for an install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRoom {
    /// The files and [`RESERVE`].
    pub need: u64,
    pub free: u64,
}

/// Whether `offer` fits in `storage`. An offer of unknown size passes: the Hub checks again.
pub fn fits(offer: &Offer, storage: Option<Storage>) -> Result<(), NoRoom> {
    let (Some(size), Some(storage)) = (offer.unpacked_bytes, storage) else {
        return Ok(());
    };
    let need = size + RESERVE;
    if need > storage.free_bytes {
        Err(NoRoom {
            need,
            free: storage.free_bytes,
        })
    } else {
        Ok(())
    }
}

/// Installs or updates `offer`: the Hub downloads and checks the archive itself.
pub fn install(session: &Session, offer: &Offer) -> Result<(), PluginError> {
    let body = json!({ "url": offer.download_url, "sha256": offer.sha256 }).to_string();
    let response = session.send(
        Request::post("/api/plugins/install", &body),
        INSTALL_TIMEOUT,
    )?;
    if response.status == 403 && hub_error(&response).starts_with("Enable authentication") {
        return Err(PluginError::SignInOff);
    }
    let _: serde_json::Value = answer(response)?;
    Ok(())
}

/// Removes a plugin's files (its data in `plugin-data` stays). The Hub refuses while a device
/// uses it.
pub fn remove(session: &Session, id: &str) -> Result<(), PluginError> {
    let body = json!({ "id": id }).to_string();
    let response = session.send(Request::post("/api/plugins/uninstall", &body), TIMEOUT)?;
    let _: serde_json::Value = answer(response)?;
    Ok(())
}

/// Over SSH: the Matter bridge's pairing code, from its log (printed at its first start, while
/// it is not paired).
pub const MATTER_CODE_COMMAND: &str =
    "grep 'Manual pairing code:' /tmp/plugins/harmony-matter.log 2>/dev/null | tail -n 1";

/// The pairing code in the output of [`MATTER_CODE_COMMAND`].
pub fn matter_code(output: &str) -> Option<String> {
    let code = output.rsplit("Manual pairing code:").next()?.trim();
    let ok = output.contains("Manual pairing code:")
        && (11..=21).contains(&code.len())
        && code.chars().all(|c| c.is_ascii_digit() || c == '-');
    ok.then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::fake;

    fn offer(id: &str, version: &str) -> Offer {
        Offer {
            id: id.to_owned(),
            name: id.to_owned(),
            version: version.to_owned(),
            description: String::new(),
            download_url: format!("https://example.invalid/{id}.tar.gz"),
            sha256: "0".repeat(64),
            compatible: true,
            incompatible_reason: None,
            unpacked_bytes: None,
            pairing: None,
            source: Source::Hub,
        }
    }

    fn installed(id: &str, version: &str) -> Installed {
        Installed {
            id: id.to_owned(),
            name: format!("{id} on the Hub"),
            version: version.to_owned(),
            description: None,
            enabled: true,
            running: true,
            compatible: true,
        }
    }

    #[test]
    fn the_built_in_list_parses_and_pins_its_archives() {
        let list = built_in();
        assert_eq!(list[0].id, "harmony-matter", "Matter comes first");
        for o in &list {
            assert_eq!(o.sha256.len(), 64, "{}", o.id);
            assert!(o.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{}", o.id);
            assert!(o.download_url.starts_with("https://"), "{}", o.id);
            assert!(o.unpacked_bytes.is_some(), "{}: fits needs it", o.id);
            assert_eq!(o.source, Source::BuiltIn);
        }
        assert_eq!(list[0].pairing, Some(Pairing::Matter));
    }

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(compare_versions("0.10.0", "0.9.1"), Ordering::Greater);
        assert_eq!(compare_versions("v1.2", "1.2.0"), Ordering::Less);
        assert_eq!(compare_versions("1.2.0", "1.2.0"), Ordering::Equal);
        assert_eq!(compare_versions("0.3.0", "0.3.1"), Ordering::Less);
    }

    #[test]
    fn the_library_merges_by_id_built_in_first() {
        let on_hub = OnHub {
            plugins: vec![
                installed("harmony-matter", "0.0.9"),
                installed("local-only", "1.0.0"),
            ],
            storage: None,
        };
        let entries = library(
            vec![offer("harmony-matter", "0.1.0")],
            vec![offer("hue", "2.0.0"), offer("harmony-matter", "9.9.9")],
            &on_hub,
        );
        let ids: Vec<&str> = entries.iter().map(Entry::id).collect();
        assert_eq!(ids, ["harmony-matter", "hue", "local-only"]);
        assert_eq!(
            entries[0].state(),
            State::UpdateAvailable {
                installed: "0.0.9".to_owned()
            }
        );
        assert_eq!(
            entries[0].offer.as_ref().unwrap().version,
            "0.1.0",
            "the built-in offer wins"
        );
        assert_eq!(entries[1].state(), State::Available);
        assert_eq!(entries[2].state(), State::InstalledOnly);
        assert_eq!(entries[2].name(), "local-only on the Hub");
    }

    #[test]
    fn a_newer_install_is_current() {
        let entry = Entry {
            offer: Some(offer("x", "1.0.0")),
            installed: Some(installed("x", "1.1.0")),
        };
        assert_eq!(entry.state(), State::Current);
    }

    #[test]
    fn room_counts_the_reserve() {
        let mut o = offer("x", "1");
        let storage = Some(Storage {
            free_bytes: 2_000_000,
            total_bytes: 8_000_000,
        });
        assert_eq!(fits(&o, storage), Ok(()), "unknown size: the Hub decides");
        o.unpacked_bytes = Some(2_000_000 - RESERVE);
        assert_eq!(fits(&o, storage), Ok(()));
        o.unpacked_bytes = Some(2_000_000);
        assert_eq!(
            fits(&o, storage),
            Err(NoRoom {
                need: 2_000_000 + RESERVE,
                free: 2_000_000
            })
        );
        assert_eq!(fits(&o, None), Ok(()));
    }

    #[test]
    fn the_matter_code_is_read_from_its_log_line() {
        assert_eq!(
            matter_code("[bridge] Manual pairing code: 3497-011-2332\n").as_deref(),
            Some("3497-011-2332")
        );
        assert_eq!(matter_code(""), None);
        assert_eq!(matter_code("Manual pairing code: not a code"), None);
    }

    #[test]
    fn the_session_never_shows_its_token() {
        let session = Session {
            token: Some("hht_secret".to_owned()),
            ..Session::open(Host::parse("192.168.1.50").unwrap())
        };
        let shown = format!("{session:?}");
        assert!(!shown.contains("hht_secret"), "{shown}");
        assert!(shown.contains("signed_in: true"), "{shown}");
    }

    fn local() -> Host {
        Host::parse("127.0.0.1").unwrap()
    }

    /// A session on a fake Hub that answers `answer` once; the thread gives back the request.
    fn fake_hub(answer: &'static [u8]) -> (Session, std::thread::JoinHandle<String>) {
        let (port, server) = fake::serve_once(answer);
        (
            Session {
                host: local(),
                port,
                token: None,
            },
            server,
        )
    }

    #[test]
    fn sign_in_sends_the_login_and_keeps_the_token() {
        let (open, server) = fake_hub(
            b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"ok\":true,\"access_token\":\"hht_1\",\"token_type\":\"Bearer\"}",
        );
        let session = sign_in_with(open, "admin", "pw").unwrap();
        assert!(session.signed_in());
        assert_eq!(session.token.as_deref(), Some("hht_1"));
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /api/auth/token "), "{request}");
        assert!(request.contains(r#""username":"admin""#), "{request}");
        assert!(request.contains(r#""password":"pw""#), "{request}");
        assert!(!request.contains("Authorization"), "{request}");
    }

    #[test]
    fn a_wrong_password_and_a_lockout_are_told_apart() {
        let (open, _s) = fake_hub(
            b"HTTP/1.1 401 Unauthorized\r\nConnection: close\r\n\r\n{\"ok\":false,\"error\":\"Invalid username or password\"}",
        );
        assert!(matches!(
            sign_in_with(open, "a", "b"),
            Err(PluginError::WrongPassword)
        ));
        let (open, _s) = fake_hub(
            b"HTTP/1.1 429 Too Many Requests\r\nConnection: close\r\n\r\n{\"ok\":false,\"retry_after\":2}",
        );
        assert!(matches!(
            sign_in_with(open, "a", "b"),
            Err(PluginError::Locked { seconds: 2 })
        ));
    }

    #[test]
    fn an_install_sends_the_url_checksum_and_token() {
        let (open, server) = fake_hub(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"ok\":true}");
        let session = Session {
            token: Some("hht_1".to_owned()),
            ..open
        };
        install(&session, &built_in()[0]).unwrap();
        let request = server.join().unwrap();
        assert!(
            request.starts_with("POST /api/plugins/install "),
            "{request}"
        );
        assert!(
            request.contains("Authorization: Bearer hht_1\r\n"),
            "{request}"
        );
        assert!(request.contains(&built_in()[0].sha256), "{request}");
        assert!(request.contains("releases/download/"), "{request}");
    }

    #[test]
    fn an_install_with_sign_in_off_says_so() {
        let (open, _s) = fake_hub(
            b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n{\"ok\":false,\"error\":\"Enable authentication before installing plugins or changing repositories: a plugin runs as root on the Hub\"}",
        );
        assert!(matches!(
            install(&open, &built_in()[0]),
            Err(PluginError::SignInOff)
        ));
    }

    #[test]
    fn turning_sign_in_on_sends_the_account_then_signs_in() {
        let (port, server) = fake::serve(vec![
            b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"ok\":true,\"auth_enabled\":true}",
            b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"ok\":true,\"access_token\":\"hht_2\"}",
        ]);
        let open = Session {
            host: local(),
            port,
            token: None,
        };
        let session = turn_on_with(open, "admin", "a long password").unwrap();
        assert_eq!(session.token.as_deref(), Some("hht_2"));
        let seen = server.join().unwrap();
        assert!(
            seen[0].starts_with("POST /api/system-action "),
            "{}",
            seen[0]
        );
        assert!(seen[0].contains(r#""authEnabled":true"#), "{}", seen[0]);
        assert!(seen[1].starts_with("POST /api/auth/token "), "{}", seen[1]);
    }

    #[test]
    fn auth_reads_the_callers_standing() {
        let (open, _s) = fake_hub(
            b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"ok\":true,\"auth_enabled\":false,\"authenticated\":true,\"username\":\"\",\"role\":\"admin\"}",
        );
        let a = auth_with(&open).unwrap();
        assert!(!a.auth_enabled);
    }

    #[test]
    fn answers_map_to_errors() {
        let bad = |status: u16, body: &str| Response {
            status,
            body: body.as_bytes().to_vec(),
        };
        assert!(matches!(
            answer::<serde_json::Value>(bad(401, "{}")),
            Err(PluginError::SignInNeeded)
        ));
        match answer::<serde_json::Value>(bad(
            400,
            r#"{"ok":false,"error":"Cannot delete plugin 'x': currently in use by device 'Lamp'"}"#,
        )) {
            Err(PluginError::Refused { status, message }) => {
                assert_eq!(status, 400);
                assert!(message.contains("in use by device"), "{message}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            answer::<serde_json::Value>(bad(502, "")),
            Err(PluginError::Refused { status: 502, .. })
        ));
    }

    #[test]
    fn the_hub_lists_parse() {
        let on: OnHub = serde_json::from_str(
            r#"{"ok":true,"plugins":[{"id":"harmony-matter","name":"Matter","version":"0.3.0",
                "enabled":true,"running":true,"stopped":false,"restarts":0,"compatible":true}],
                "storage":{"total_bytes":8388608,"free_bytes":1900000,"used_bytes":1,
                "total_formatted":"8 MB","free_formatted":"1.8 MB","used_formatted":"x"}}"#,
        )
        .unwrap();
        assert_eq!(on.plugins[0].version, "0.3.0");
        assert_eq!(on.storage.unwrap().free_bytes, 1_900_000);
    }
}
