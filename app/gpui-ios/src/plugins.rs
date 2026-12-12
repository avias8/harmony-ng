//! Plugins on the Hub: what it has, what it can get, install, update and remove (docs/PLUGINS.md),
//! in step with the desktop setup app's plugin library (`app/desktop/src/plugins.rs` and
//! `hng_core::hub::plugins` on `app/desktop-gpui`). Both apps read the same catalog,
//! `app/plugins/plugins.json`, and use the shared library model and source checks in
//! `hng-plugins`. The phone supplies its own HTTP transport.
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

use std::time::Duration;

use crate::hub::{Hub, HubError, HubResult};
use serde_json::{Value, json};

pub use hng_plugins::text::{removed, sentence};
pub use hng_plugins::{Entry, Offer, OnHub, Pairing, State, built_in, fits, library, shown_size};
#[cfg(test)]
use hng_plugins::{Installed, RESERVE, Storage, compare_versions};

/// The Hub may spend two minutes fetching an archive before unpacking it.
pub const INSTALL_WAIT: Duration = hng_plugins::api::INSTALL_TIMEOUT;

fn market_offers(answer: &Value) -> Vec<Offer> {
    hng_plugins::api::read_marketplace(200, &serde_json::to_vec(answer).unwrap_or_default())
        .unwrap_or_default()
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
    hng_plugins::text::check_account(username, password, confirm, true)
        .err()
        .map(|m| Stop::new(m.title, m.detail))
}

/// The shared free-space message, before anything is sent.
pub fn no_room(name: &str, no_room: hng_plugins::NoRoom) -> Stop {
    let message = hng_plugins::text::no_room(name, no_room);
    Stop::new(message.title, message.detail)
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
    use std::cmp::Ordering;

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
            homepage: None,
            author: None,
            source: hng_plugins::Source::default(),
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
            device_definition: None,
            manifest: None,
        }
    }

    #[test]
    fn phone_never_offers_update_from_another_repository() {
        let mut offered = offer("example", "2.0.0");
        offered.homepage = Some("https://github.com/new-owner/example".into());
        let mut on_hub = installed("example", "1.0.0");
        on_hub.manifest = Some(hng_plugins::Manifest {
            homepage: Some("https://github.com/original-owner/example".into()),
            ..Default::default()
        });
        let entries = library(
            vec![offered],
            vec![],
            &OnHub {
                platform: Some("v4".into()),
                ipv6_available: true,
                plugins: vec![on_hub],
                storage: None,
            },
        );
        assert!(matches!(entries[0].state(), State::OtherSource { .. }));
        assert_eq!(hng_plugins::text::install_button(&entries[0]), None);
    }

    #[test]
    fn phone_marketplace_uses_shared_checksum_validation() {
        let invalid = json!({"marketplace": [{
            "id": "example", "name": "Example", "version": "1.0",
            "download_url": "https://example.invalid/plugin.tar.gz",
            "sha256": "z".repeat(64)
        }]});
        assert!(market_offers(&invalid).is_empty());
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
        let apple = list.iter().find(|o| o.id == "apple-tv").unwrap();
        assert_eq!(apple.version, "1.1.0");
        assert_eq!(
            apple.sha256,
            "53684a8873d3c7eb674917b2eac8a4f5877c87bf8fc52eb856483435b7f73df8"
        );
        assert!(apple.download_url.starts_with(
            "https://github.com/avias8/harmony-ng-plugins/releases/download/apple-tv-v"
        ));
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
            platform: Some("v4".into()),
            ipv6_available: true,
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
            hng_plugins::text::row_line(&entries[0]),
            "Installed, version 0.0.9 · 0.1.0 is available"
        );
        assert_eq!(
            hng_plugins::text::install_button(&entries[0]),
            Some("Update")
        );
        assert_eq!(
            hng_plugins::text::row_line(&entries[1]),
            "Version 2.0.0 · not installed"
        );
        assert_eq!(
            hng_plugins::text::install_button(&entries[1]),
            Some("Install")
        );
        assert_eq!(
            hng_plugins::text::row_line(&entries[2]),
            "Installed, version 1.0.0 · not offered by any catalog"
        );
        assert_eq!(hng_plugins::text::install_button(&entries[2]), None);
        assert_eq!(entries[2].name(), "local-only on the Hub");
    }

    #[test]
    fn a_newer_install_is_current() {
        let entry = Entry {
            offer: Some(offer("x", "1.0.0")),
            installed: Some(installed("x", "1.1.0")),
        };
        assert_eq!(entry.state(), State::Current);
        assert_eq!(
            hng_plugins::text::row_line(&entry),
            "Installed, version 1.1.0"
        );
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
