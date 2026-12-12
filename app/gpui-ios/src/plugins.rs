//! Plugins on the Hub: what it has, what it can get, install, update and remove (docs/PLUGINS.md),
//! in step with the desktop setup app's plugin library (`app/desktop/src/plugins.rs` and
//! `hng_core::hub::plugins` on `app/desktop-gpui`). Both apps read the same catalog,
//! `app/core/src/hub/plugins.json`, follow the same rules and say the same words; a change to one
//! is made to the other in the same round.
//!
//! - **Sign-in.** A plugin runs as root, so the Hub refuses installs while its authentication is
//!   off (`403`). The phone already holds an admin token for a Hub with sign-in on; a Hub with it
//!   off is offered to turn it on with an admin account made here.
//! - **The library.** The plugins built into the app ([`built_in`]: pinned download URLs and
//!   SHA-256s), then the Hub's marketplace, then what the Hub has that neither lists, merged by id,
//!   the first list winning ([`library`]).
//! - **Install and update** are the same request: the Hub downloads the archive itself and checks
//!   its SHA-256, so the phone needs no TLS client. It needs the unpacked size plus [`RESERVE`]
//!   free; [`fits`] checks that first.
//! - **Remove**: the plugin's files go; its settings stay on the Hub.

use std::cmp::Ordering;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::hub::{Hub, HubError, HubResult};

/// The catalog the desktop app has: one file for both apps.
const CATALOG: &str = include_str!("../../core/src/hub/plugins.json");

/// What the Hub keeps free on `/data` beyond a plugin's files (`PLUGIN_FLASH_RESERVE`).
pub const RESERVE: u64 = 256 * 1024;

/// An install: the Hub downloads for up to two minutes (`FETCH_ARCHIVE_MAX_MS`), then unpacks.
pub const INSTALL_WAIT: Duration = Duration::from_secs(180);

fn yes() -> bool {
    true
}

/// A plugin the Hub has (`GET /api/plugins`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// The Hub's plugin storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Storage {
    pub free_bytes: u64,
    pub total_bytes: u64,
}

/// What the Hub has.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct OnHub {
    #[serde(default)]
    pub plugins: Vec<Installed>,
    #[serde(default)]
    pub storage: Option<Storage>,
}

/// How a plugin pairs with something outside the Hub, for the help shown after its install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pairing {
    /// A Matter bridge: Apple Home, Google Home.
    Matter,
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
    /// The Hub can run it; the marketplace says.
    #[serde(default = "yes")]
    pub compatible: bool,
    #[serde(default)]
    pub incompatible_reason: Option<String>,
    /// The files' size once unpacked, for [`fits`]; built-in entries know it.
    #[serde(default)]
    pub unpacked_bytes: Option<u64>,
    #[serde(default)]
    pub pairing: Option<Pairing>,
}

/// The plugins built into the app (`plugins.json`).
pub fn built_in() -> Vec<Offer> {
    serde_json::from_str(CATALOG).expect("plugins.json is valid")
}

/// The marketplace entries this app can install (a URL and a full checksum); others are left out
/// rather than failing all.
fn market_offers(answer: &Value) -> Vec<Offer> {
    answer
        .get("marketplace")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| serde_json::from_value::<Offer>(v.clone()).ok())
        .filter(|o| o.sha256.len() == 64)
        .collect()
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

    /// The line under its name, as the desktop app words it.
    pub fn line(&self) -> String {
        let offered = self.offer.as_ref().map(|o| o.version.as_str());
        let installed = self
            .installed
            .as_ref()
            .map(|i| i.version.as_str())
            .unwrap_or_default();
        match (self.state(), offered) {
            (State::Available, Some(v)) => format!("Version {v} · not installed"),
            (State::Current, _) => format!("Installed, version {installed}"),
            (State::UpdateAvailable { installed }, Some(v)) => {
                format!("Installed, version {installed} · {v} is available")
            }
            (State::InstalledOnly, _) => {
                format!("Installed, version {installed} · not offered by any catalog")
            }
            _ => String::new(),
        }
    }

    /// Why the Hub cannot run it, when the marketplace says so.
    pub fn incompatible(&self) -> Option<String> {
        self.offer.as_ref().filter(|o| !o.compatible).map(|o| {
            sentence(
                o.incompatible_reason
                    .as_deref()
                    .unwrap_or("This Hub cannot run it."),
            )
        })
    }

    /// The install button's label, when it has one.
    pub fn install_label(&self) -> Option<&'static str> {
        match self.state() {
            State::Available => Some("Install"),
            State::UpdateAvailable { .. } => Some("Update"),
            _ => None,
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

/// Sizes as people read them: "1.8 MB", "640 KB".
pub fn shown_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// A message as a sentence: a capital first letter and a full stop.
pub fn sentence(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

// ---- The Hub ------------------------------------------------------------------------------------

/// Why a plugin request failed, in the desktop app's terms.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginError {
    Hub(HubError),
    /// The Hub installs no plugin while its authentication is off.
    SignInOff,
    /// The Hub's Harmony-NG predates plugins (`/api/auth/me` or `/api/plugins` is not there).
    NoPlugins,
}

impl From<HubError> for PluginError {
    fn from(e: HubError) -> Self {
        PluginError::Hub(e)
    }
}

/// A title and a sentence or two, as the screens show a problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop {
    pub title: String,
    pub detail: String,
}

impl Stop {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Stop {
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// What the screens say about a request that failed; `doing` finishes "The Hub did not …".
/// The words are the desktop app's (`stop_for`), with "this computer" read as "this phone".
pub fn stop_for(error: &PluginError, doing: &str) -> Stop {
    match error {
        PluginError::Hub(HubError::Unreachable(e)) => Stop::new(
            "The Hub did not answer",
            format!(
                "{}. Check that it is on and on this network, then try again.",
                sentence(e).trim_end_matches('.')
            ),
        ),
        PluginError::SignInOff => Stop::new(
            "The Hub's sign-in is off",
            "It installs plugins only with sign-in on, because a plugin runs with full rights \
             on the Hub. Go back and look at the Hub again to turn it on.",
        ),
        PluginError::Hub(HubError::Unauthorized) => Stop::new(
            "Signed out",
            "The Hub ended the session (after 24 hours, or a change of accounts). Sign in again.",
        ),
        PluginError::Hub(HubError::Locked(seconds)) => Stop::new(
            "Too many wrong passwords",
            format!(
                "The Hub waits {} seconds before it takes another try from this phone.",
                seconds.unwrap_or(2)
            ),
        ),
        PluginError::Hub(HubError::Status(status, message)) => Stop::new(
            format!("The Hub did not {doing}"),
            if message.is_empty() {
                format!("HTTP {status}.")
            } else {
                sentence(message)
            },
        ),
        PluginError::Hub(HubError::Bad(detail)) => Stop::new(
            "The Hub's answer was not understood",
            format!(
                "{} Its Harmony-NG may be older than this app: update it first.",
                sentence(detail)
            ),
        ),
        PluginError::NoPlugins => Stop::new(
            "This Hub's Harmony-NG has no plugins",
            "It is older than the plugin support: update it first, with the Harmony-NG setup app.",
        ),
    }
}

/// The wrong-password stop of a sign-in.
pub fn wrong_password() -> Stop {
    Stop::new(
        "Wrong user name or password",
        "Use the account of the Hub's web UI, an admin. Letters are case-sensitive.",
    )
}

/// The turn-on form checked before anything is sent.
pub fn check_turn_on(username: &str, password: &str, confirm: &str) -> Option<Stop> {
    let (title, detail) = if username.is_empty() {
        ("Type a user name", "The account's name, such as admin.")
    } else if password.is_empty() {
        (
            "Type the password",
            "The sign-in needs the account's password.",
        )
    } else if password.chars().count() < 8 {
        (
            "Use a longer password",
            "At least 8 characters: the account can install software on the Hub.",
        )
    } else if password != confirm {
        (
            "The two passwords differ",
            "Type the same password in both fields.",
        )
    } else {
        return None;
    };
    Some(Stop::new(title, detail))
}

/// The no-room stop, before anything is sent.
pub fn no_room(name: &str, no_room: NoRoom) -> Stop {
    Stop::new(
        format!("Not enough room on the Hub for {name}"),
        format!(
            "It needs {} free and the Hub has {}. Remove a plugin you do not use, or the custom \
             icons you uploaded, then try again. Nothing was changed.",
            shown_size(no_room.need),
            shown_size(no_room.free)
        ),
    )
}

/// The line after a removal.
pub fn removed(name: &str) -> String {
    format!("{name} was removed. Its settings stay on the Hub, for a later install.")
}

/// Whether the Hub's sign-in is on (`GET /api/auth/me`, with no token). With its sign-in on, the
/// Hub answers `401` to every `/api/` request without a credential, `/api/auth/me` included: that
/// means "on", not "signed out" (as `hng_plugins::api::read_auth` reads it). The phone's own token
/// then lists the plugins.
pub fn sign_in_on(hub: &Hub) -> Result<bool, PluginError> {
    match hub.with_token(None).get("/api/auth/me") {
        Ok(me) => Ok(me
            .get("auth_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true)),
        Err(HubError::Unauthorized) => Ok(true),
        Err(HubError::Status(404, _)) => Err(PluginError::NoPlugins),
        Err(e) => Err(e.into()),
    }
}

/// What the Hub has and can get. The marketplace is optional: a Hub that cannot reach its
/// repositories still has the plugins built into the app.
pub fn lists(hub: &Hub) -> Result<(OnHub, Vec<Entry>), PluginError> {
    let on_hub: OnHub = match hub.get("/api/plugins") {
        Ok(v) => serde_json::from_value(v).map_err(|e| HubError::Bad(e.to_string()))?,
        Err(HubError::Status(404, _)) => return Err(PluginError::NoPlugins),
        Err(e) => return Err(e.into()),
    };
    let market = hub
        .get("/api/plugins/marketplace")
        .map(|v| market_offers(&v))
        .unwrap_or_default();
    let entries = library(built_in(), market, &on_hub);
    Ok((on_hub, entries))
}

/// Installs or updates `offer`: the Hub downloads and checks the archive itself.
pub fn install(hub: &Hub, offer: &Offer) -> Result<(), PluginError> {
    let body = json!({ "url": offer.download_url, "sha256": offer.sha256 });
    match hub.post_waiting("/api/plugins/install", body, INSTALL_WAIT) {
        Ok(_) => Ok(()),
        Err(HubError::Status(403, message)) if message.starts_with("Enable authentication") => {
            Err(PluginError::SignInOff)
        }
        Err(e) => Err(e.into()),
    }
}

/// Removes a plugin's files (its settings stay). The Hub refuses while a device uses it.
pub fn remove(hub: &Hub, id: &str) -> Result<(), PluginError> {
    hub.post("/api/plugins/uninstall", json!({ "id": id }))?;
    Ok(())
}

/// Turns the Hub's authentication on with this admin account. Only for a Hub whose
/// authentication is off: every LAN client is admin there, so the request needs no token.
pub fn turn_on_sign_in(hub: &Hub, username: &str, password: &str) -> HubResult<()> {
    hub.with_token(None).post(
        "/api/system-action",
        json!({
            "action": "auth",
            "authEnabled": true,
            "authUsername": username,
            "authPassword": password,
        }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        }
    }

    fn installed(id: &str, version: &str) -> Installed {
        Installed {
            id: id.to_owned(),
            name: format!("{id} on the Hub"),
            version: version.to_owned(),
            description: None,
        }
    }

    #[test]
    fn the_catalog_is_the_desktop_apps() {
        let list = built_in();
        assert_eq!(list[0].id, "harmony-matter", "Matter comes first");
        assert_eq!(list[0].version, "0.3.1");
        assert_eq!(
            list[0].sha256,
            "e7d99a938537f8f4fb61ca4b8f3adf66d35e93ca1c0c06fbc035d161c4971e9d"
        );
        assert_eq!(list[0].pairing, Some(Pairing::Matter));
        for o in &list {
            assert_eq!(o.sha256.len(), 64, "{}", o.id);
            assert!(o.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{}", o.id);
            assert!(o.download_url.starts_with("https://"), "{}", o.id);
            assert!(o.unpacked_bytes.is_some(), "{}: fits needs it", o.id);
        }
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
            entries[0].line(),
            "Installed, version 0.0.9 · 0.1.0 is available"
        );
        assert_eq!(entries[0].install_label(), Some("Update"));
        assert_eq!(entries[1].line(), "Version 2.0.0 · not installed");
        assert_eq!(entries[1].install_label(), Some("Install"));
        assert_eq!(
            entries[2].line(),
            "Installed, version 1.0.0 · not offered by any catalog"
        );
        assert_eq!(entries[2].install_label(), None);
        assert_eq!(entries[2].name(), "local-only on the Hub");
    }

    #[test]
    fn a_newer_install_is_current() {
        let entry = Entry {
            offer: Some(offer("x", "1.0.0")),
            installed: Some(installed("x", "1.1.0")),
        };
        assert_eq!(entry.state(), State::Current);
        assert_eq!(entry.line(), "Installed, version 1.1.0");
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
        let err = fits(&o, storage).unwrap_err();
        assert_eq!(err.need, 2_000_000 + RESERVE);
        assert_eq!(
            no_room("Matter", err).detail,
            "It needs 2.2 MB free and the Hub has 1.9 MB. Remove a plugin you do not use, or the \
             custom icons you uploaded, then try again. Nothing was changed."
        );
    }

    #[test]
    fn sizes_read_as_people_say_them() {
        assert_eq!(shown_size(1_900_000), "1.8 MB");
        assert_eq!(shown_size(640 * 1024), "640 KB");
        assert_eq!(shown_size(1), "1 KB");
    }

    #[test]
    fn marketplace_entries_without_a_checksum_are_left_out() {
        let answer = json!({"marketplace": [
            {"id": "a", "name": "A", "version": "1", "download_url": "https://x/a", "sha256": "1".repeat(64)},
            {"id": "b", "name": "B", "version": "1", "download_url": "https://x/b", "sha256": "short"},
            {"id": "c", "name": "C", "version": "1"},
        ]});
        let ids: Vec<String> = market_offers(&answer).into_iter().map(|o| o.id).collect();
        assert_eq!(ids, ["a"]);
    }

    #[test]
    fn the_turn_on_form_is_checked_first() {
        assert_eq!(
            check_turn_on("", "x", "x").unwrap().title,
            "Type a user name"
        );
        assert_eq!(
            check_turn_on("admin", "", "").unwrap().title,
            "Type the password"
        );
        assert_eq!(
            check_turn_on("admin", "short", "short").unwrap().title,
            "Use a longer password"
        );
        assert_eq!(
            check_turn_on("admin", "a long password", "a long passw0rd")
                .unwrap()
                .title,
            "The two passwords differ"
        );
        assert_eq!(
            check_turn_on("admin", "a long password", "a long password"),
            None
        );
    }

    #[test]
    fn hub_answers_read_as_the_desktop_words_them() {
        let refused = PluginError::Hub(HubError::Status(
            400,
            "Cannot delete plugin 'x': currently in use by device 'Lamp'".into(),
        ));
        let stop = stop_for(&refused, "remove it");
        assert_eq!(stop.title, "The Hub did not remove it");
        assert_eq!(
            stop.detail,
            "Cannot delete plugin 'x': currently in use by device 'Lamp'."
        );
        assert_eq!(
            stop_for(&PluginError::Hub(HubError::Unauthorized), "x").title,
            "Signed out"
        );
        assert_eq!(
            stop_for(&PluginError::SignInOff, "x").title,
            "The Hub's sign-in is off"
        );
        assert_eq!(
            removed("Hello plugin"),
            "Hello plugin was removed. Its settings stay on the Hub, for a later install."
        );
    }

    #[test]
    fn the_hub_lists_parse() {
        let on: OnHub = serde_json::from_str(
            r#"{"ok":true,"plugins":[{"id":"harmony-matter","name":"Matter","version":"0.3.0",
                "enabled":true,"running":true,"stopped":false,"restarts":0,"compatible":true}],
                "storage":{"total_bytes":8388608,"free_bytes":1900000,"used_bytes":1}}"#,
        )
        .unwrap();
        assert_eq!(on.plugins[0].version, "0.3.0");
        assert_eq!(on.storage.unwrap().free_bytes, 1_900_000);
    }
}
