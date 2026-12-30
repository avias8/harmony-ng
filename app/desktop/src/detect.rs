//! The Hub, as the screens see it: found on USB, read, and given its Wi-Fi.
//!
//! Each look opens the Hub, reads its status (`hng_core::hub::status::over_usb`, the code of
//! `hng hub status --usb`) and lets it go again, so a Hub plugged in, unplugged or restarting
//! is seen within a second or two. Looks only read; the one write is the Wi-Fi settings, after
//! the person pressed Connect.
//!
//! `HNG_SIMULATE=1` puts a made-up Hub in place of USB: a factory-reset stock Hub without
//! Wi-Fi, which joins any network but one with "5G" in its name (a Hub has 2.4 GHz only). It is
//! for trying the screens and taking pictures of them without a Hub, or without changing one.

use std::time::Duration;

use hng_core::hub::status::{self, HubStatus, System, Wifi};
use hng_core::hub::wifi::{self, Credentials, Outcome, WifiChange, WifiError};
use hng_core::usb::device::Model;
use hng_core::usb::UsbError;

use crate::wifi_scan::{self, Scan, Security};
use hng_core::hub::find::{self, FoundHub};

/// How long the Hub may take to join a network, as `hng hub wifi --wait` and the root tool.
pub const WIFI_WAIT: Duration = Duration::from_secs(40);

/// What the last look found.
#[derive(Debug, Clone)]
pub enum Detection {
    /// No Hub on USB (yet).
    Looking,
    /// A Hub answered.
    Found(HubStatus),
    /// A Hub is there, but it cannot be used as things are.
    Problem {
        /// One short line.
        title: &'static str,
        /// What to do, in a sentence or two.
        detail: String,
    },
}

/// A stock Hub confirmed over LAN (Ethernet or Wi-Fi without USB).
/// Kept separate from `HubStatus` so USB model/Wi-Fi state is never fabricated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanStock {
    pub ip: std::net::Ipv4Addr,
    pub unit: hng_core::hub::unit_id::UnitId,
    pub skin: String,
    pub model: &'static str,
    pub firmware: Option<String>,
    /// True when the Hub already switched to Linux 6.18 and is awaiting Harmony-NG deploy.
    pub switched_618: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanProbeError {
    pub title: &'static str,
    pub detail: String,
}

impl LanProbeError {
    fn new(title: &'static str, detail: impl Into<String>) -> Self {
        Self {
            title,
            detail: detail.into(),
        }
    }
}

/// Where the Hub is: on USB, or simulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Usb,
    Simulated,
}

impl Backend {
    pub fn from_env() -> Self {
        #[cfg(target_os = "android")]
        if cfg!(feature = "lab") {
            return Self::Simulated;
        }
        if std::env::var_os("HNG_SIMULATE").is_some_and(|v| v == "1")
            || std::env::args_os().any(|arg| arg == "--preview")
        {
            Self::Simulated
        } else {
            Self::Usb
        }
    }

    /// One look; blocking (a few USB reports), so it runs off the UI thread.
    pub fn look(self) -> Detection {
        match self {
            Self::Usb => look_usb(),
            // HNG_DEMO=connect-none: no Hub ever shows up, for the help that comes after a while;
            // start-unplugged: the start screen with nothing on USB
            Self::Simulated
                if std::env::var("HNG_DEMO")
                    .is_ok_and(|d| d == "connect-none" || d == "start-unplugged") =>
            {
                Detection::Looking
            }
            Self::Simulated if std::env::args_os().any(|arg| arg == "--preview") => {
                let hub = simulated_hub(Some("Home Wi-Fi".to_owned()));
                #[cfg(desktop_owner)]
                let hub = {
                    let mut hub = hub;
                    hub.unit = hng_core::hub::unit_id::UnitId::from_serial("20200101000000-123456");
                    if std::env::var("HNG_DEMO").as_deref() == Ok("start-upgraded") {
                        hub.system = System::HarmonyNg;
                    }
                    hub
                };
                Detection::Found(hub)
            }
            Self::Simulated => Detection::Found(simulated_hub(None)),
        }
    }

    /// Sends the settings and waits for the Hub's attempt; blocking, up to [`WIFI_WAIT`] and a
    /// little more.
    pub fn set_wifi(
        self,
        credentials: &Credentials,
        _selected: Option<hng_core::hub::unit_id::UnitId>,
    ) -> Result<WifiChange, WifiError> {
        match self {
            #[cfg(not(any(target_os = "linux", desktop_owner)))]
            Self::Usb => wifi::set_over_usb(credentials, WIFI_WAIT, || {}),
            #[cfg(any(target_os = "linux", desktop_owner))]
            Self::Usb => {
                let opened = hng_core::usb::device::open_hub()?;
                let mut client = hng_core::usb::client::Client::new(opened.transport);
                let hub = status::read(opened.model, &mut client)?;
                // Keep this exact handle until the settings have been sent. A Hub
                // swapped after selection must never get the network password.
                #[cfg(desktop_owner)]
                let supported = crate::owner_files::supported(&hub);
                #[cfg(not(desktop_owner))]
                let supported = hub.standard_stock_hub();
                if !supported || hub.unit != _selected {
                    return Err(UsbError::Os {
                        detail: "Could not confirm the selected Hub. Reconnect it and go back to the USB step.".into(),
                    }.into());
                }
                wifi::set(
                    opened.model,
                    &mut client,
                    credentials,
                    WIFI_WAIT,
                    wifi::POLL_INTERVAL,
                    || {},
                )
            }
            Self::Simulated => {
                std::thread::sleep(Duration::from_secs(4));
                Ok(simulated_change(credentials.ssid()))
            }
        }
    }
}

impl Backend {
    /// The Harmony-NG Hubs on the network, by name; blocking, about a second and a half.
    /// Simulated: two made-up Hubs.
    pub fn find_hubs(self) -> Vec<FoundHub> {
        match self {
            Self::Usb => {
                let found = find::discover(find::LISTEN);
                #[cfg(desktop_owner)]
                let found = {
                    let mut found = found;
                    found.retain(|h| h.address != hng_core::remote::usb_net::HUB_IP);
                    if let Some(usb) = direct_hub() {
                        found.insert(0, usb);
                    }
                    found
                };
                found
            }
            Self::Simulated => {
                std::thread::sleep(Duration::from_millis(800));
                let hub = |id: &str, name: &str, last| FoundHub {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    address: std::net::Ipv4Addr::new(192, 168, 1, last),
                    version: Some(crate::install::preview_version().to_owned()),
                    auth: true,
                    ram: hng_core::hub::account::mdns::RamHint::new(
                        if last == 50 { 32 } else { 64 },
                        120,
                    ),
                };
                vec![hub("a1", "Living Room", 50), hub("b2", "Theatre Hub", 51)]
            }
        }
    }

    /// The 2.4 GHz networks near this computer; blocking, a few seconds. Simulated: made-up
    /// neighbours, this computer on a 5 GHz network (`HNG_DEMO=wifi-pick-location`: Windows
    /// without location access).
    pub fn scan_wifi(self) -> Scan {
        match self {
            Self::Usb => wifi_scan::scan(),
            Self::Simulated => {
                std::thread::sleep(Duration::from_millis(1500));
                if std::env::var("HNG_DEMO").is_ok_and(|d| d == "wifi-pick-location") {
                    return Scan::LocationOff;
                }
                let row = |ssid: &str, rssi, security| wifi_scan::Network {
                    ssid: ssid.to_owned(),
                    rssi,
                    security,
                    current: false,
                };
                Scan::Networks {
                    rows: vec![
                        row("MyHomeWiFi", -48, Security::Personal),
                        row("Neighbours", -71, Security::Personal),
                        row("Cafe Guest", -78, Security::Open),
                        row("Upstairs", -62, Security::Wpa3Only),
                    ],
                    own_not_on_2_4: true,
                }
            }
        }
    }

    /// Probes a stock Hub over LAN, confirming private IPv4, factory serial, and model/skin.
    pub fn probe_stock_lan(
        self,
        address: &str,
        serial: &str,
        expected_model: &str,
        owner: Option<(std::path::PathBuf, std::path::PathBuf)>,
    ) -> Result<LanStock, LanProbeError> {
        use hng_core::hub::stock_export::lan::Selection;
        use hng_core::hub::unit_id::UnitId;

        let invalid = || {
            LanProbeError::new(
            "Check the Hub details",
            "Use a private IPv4 address. A manual serial must have 14 digits, a hyphen and 6 digits.",
        )
        };
        let ip = address
            .trim()
            .parse::<std::net::Ipv4Addr>()
            .ok()
            .filter(std::net::Ipv4Addr::is_private)
            .ok_or_else(invalid)?;
        let host = hng_core::net::Host::parse(&ip.to_string()).map_err(|_| invalid())?;
        let selection = if serial.trim().is_empty() && expected_model == "pro-2400" {
            let unit = if self == Self::Simulated {
                UnitId::from_serial("00000000000000-000002").unwrap()
            } else {
                trusted_lan_unit(&host, owner.clone())?
            };
            Selection::with_unit(address, unit, expected_model)
        } else {
            Selection::new(address, serial, expected_model)
        }
        .ok_or_else(invalid)?;

        if self == Self::Simulated {
            let expected = match expected_model {
                "pro-2400" => ("192.168.1.51", "00000000000000-000002", "115"),
                _ => ("192.168.1.50", "00000000000000-000001", "106"),
            };
            let simulated = Selection::new(expected.0, expected.1, expected_model)
                .expect("valid simulated LAN selection");
            if selection.ip() != simulated.ip() {
                return Err(LanProbeError::new(
                    "No stock Hub answered at that address",
                    format!(
                        "In preview mode, use {} for {}.",
                        expected.0,
                        selection.model()
                    ),
                ));
            }
            if selection.unit() != simulated.unit() {
                return Err(LanProbeError::new(
                    "The factory serial did not match",
                    "The Hub at this address reported a different factory serial.",
                ));
            }
            return Ok(LanStock {
                ip: selection.ip(),
                unit: selection.unit(),
                skin: expected.2.to_owned(),
                model: selection.model(),
                firmware: Some("4.15.600".to_owned()),
                switched_618: false,
            });
        }

        if let Ok(found) = status::over_network(&host) {
            if found.system == System::HarmonyNg {
                return Err(LanProbeError::new(
                    "This Hub runs Harmony-NG already",
                    "Go back to the start screen and choose Upgrade Harmony-NG.",
                ));
            }
        }
        match hng_core::hub::lan_control::probe_stock_over_lan(&host) {
            Ok(probe) => verify_lan_probe(selection, probe),
            Err(stock_err) => {
                if let Some((key, hosts)) = owner {
                    match probe_switched_lan(&host, &selection, key, hosts) {
                        Ok(stock) => return Ok(stock),
                        Err(err)
                            if matches!(
                                err.title,
                                "This Hub runs Harmony-NG already"
                                    | "Hub model mismatch"
                                    | "The factory serial did not match"
                                    | "This Hub's SSH host key changed"
                                    | "Owner key not accepted"
                                    | "No trusted host record for this address"
                                    | "Could not read owner files"
                            ) =>
                        {
                            return Err(err);
                        }
                        Err(_) => {}
                    }
                }
                Err(LanProbeError::new(
                    "Could not verify a stock Hub at that address",
                    stock_err.to_string(),
                ))
            }
        }
    }
}

fn probe_switched_lan(
    host: &hng_core::net::Host,
    selection: &hng_core::hub::stock_export::lan::Selection,
    key: std::path::PathBuf,
    hosts: std::path::PathBuf,
) -> Result<LanStock, LanProbeError> {
    use hng_core::hub::{lan_root, system, unit_id::UnitId};
    use hng_core::hub_ssh::Remote;
    use std::time::Duration;

    let fail = |title: &'static str, detail: String| LanProbeError::new(title, detail);
    #[cfg(desktop_owner)]
    let mut session = crate::install::selected_ssh(key, hosts)
        .map_err(|e| fail("Could not read owner files", e.detail))?
        .connect_existing(host)
        .map_err(|e| lan_ssh_error(&e))?;
    #[cfg(not(desktop_owner))]
    let mut session = {
        #[cfg(factory_install)]
        let res = hng_core::hub_ssh::Session::connect_trusted_or_relocated(host, &key, &hosts);
        #[cfg(not(factory_install))]
        let res = hng_core::hub_ssh::Session::connect_trusted(host, &key, &hosts);
        res.map_err(|e| lan_ssh_error(&e))?
    };
    let unit = UnitId::from_lan_session(&mut session).map_err(|e| lan_ssh_error(&e))?;
    if unit != Some(selection.unit()) {
        return Err(fail(
            "The factory serial did not match",
            "The Hub at this address reported a different factory serial.".to_owned(),
        ));
    }
    let exec = |s: &mut hng_core::hub_ssh::Session, cmd: &str| {
        s.exec(cmd, b"", Duration::from_secs(15))
            .map(|o| o.stdout_text().trim().to_owned())
            .map_err(|e| fail("SSH connection failed", e.to_string()))
    };
    let kernel = exec(&mut session, "uname -r")?;
    let mtd = exec(&mut session, "cat /proc/mtd")?;
    if system::detect_mode(&kernel, &mtd).ok() != Some(system::Mode::Current) {
        return Err(fail(
            "Not on Linux 6.18",
            "The Hub is not running the Linux 6.18 system.".to_owned(),
        ));
    }
    let version = exec(
        &mut session,
        "[ -x /data/harmony/init.sh ] && cat /data/harmony/VERSION 2>/dev/null; true",
    )?;
    if !version.is_empty() {
        return Err(fail(
            "This Hub runs Harmony-NG already",
            "Go back to the start screen and choose Update Hub.".to_owned(),
        ));
    }
    let skin = exec(
        &mut session,
        "cat /data/harmony/skin 2>/dev/null || /usr/lib/kernel6/bin/hub_util mfg skin 2>/dev/null; true",
    )?;
    let skin = skin.lines().last().unwrap_or("").trim().to_owned();
    match lan_root::model_for_skin(&skin) {
        Some(found) if found == selection.model() => {}
        Some(found) => {
            return Err(fail(
                "Hub model mismatch",
                format!(
                    "Expected {} but found {found} (skin {skin}).",
                    selection.model()
                ),
            ));
        }
        None => {
            return Err(fail(
                "Hub model mismatch",
                format!("Unrecognized Hub skin '{skin}'."),
            ));
        }
    }
    let short_kernel = kernel.split('-').next().unwrap_or(&kernel);
    Ok(LanStock {
        ip: selection.ip(),
        unit: selection.unit(),
        skin,
        model: selection.model(),
        firmware: Some(format!("Linux {short_kernel}")),
        switched_618: true,
    })
}

fn lan_ssh_error(err: &hng_core::hub_ssh::SshError) -> LanProbeError {
    use hng_core::hub_ssh::SshError;
    match err {
        SshError::HostKeyChanged { .. } => {
            LanProbeError::new("This Hub's SSH host key changed", err.to_string())
        }
        SshError::NotAuthorized { .. } => {
            LanProbeError::new("Owner key not accepted", err.to_string())
        }
        SshError::KnownHostsFile { .. } => LanProbeError::new(
            "No trusted host record for this address",
            "The Hub's SSH host key did not match any trusted record in your SSH files. Select the right file under Trusted hosts… or verify the Hub's IP address.",
        ),
        SshError::Connect { .. } | SshError::Timeout { .. } | SshError::Broken { .. } => {
            LanProbeError::new("Could not reach SSH on this Hub", err.to_string())
        }
        SshError::Key { .. } | SshError::Local(_) => {
            LanProbeError::new("Could not read owner files", err.to_string())
        }
    }
}

fn trusted_lan_unit(
    host: &hng_core::net::Host,
    owner: Option<(std::path::PathBuf, std::path::PathBuf)>,
) -> Result<hng_core::hub::unit_id::UnitId, LanProbeError> {
    let missing = || {
        LanProbeError::new(
            "Could not read the factory serial",
            "Check your owner files or enter the factory serial from your records.",
        )
    };
    let (key, hosts) = owner.ok_or_else(missing)?;
    #[cfg(desktop_owner)]
    let mut session = crate::install::selected_ssh(key, hosts)
        .map_err(|e| LanProbeError::new("Could not read owner files", e.detail))?
        .connect_existing(host)
        .map_err(|e| lan_ssh_error(&e))?;
    #[cfg(not(desktop_owner))]
    let mut session = {
        #[cfg(factory_install)]
        let res = hng_core::hub_ssh::Session::connect_trusted_or_relocated(host, &key, &hosts);
        #[cfg(not(factory_install))]
        let res = hng_core::hub_ssh::Session::connect_trusted(host, &key, &hosts);
        res.map_err(|e| lan_ssh_error(&e))?
    };
    hng_core::hub::unit_id::UnitId::from_lan_session(&mut session)
        .map_err(|e| lan_ssh_error(&e))?
        .ok_or_else(missing)
}

pub fn verify_lan_probe(
    selection: hng_core::hub::stock_export::lan::Selection,
    probe: hng_core::hub::lan_control::StockProbe,
) -> Result<LanStock, LanProbeError> {
    use hng_core::hub::lan_root;
    lan_root::check_identity(probe.unit, &probe.skin, selection.unit(), selection.model())
        .map_err(|e| match e {
            lan_root::Error::SerialMismatch => {
                LanProbeError::new("The factory serial did not match", e.to_string())
            }
            lan_root::Error::ModelMismatch { .. } | lan_root::Error::UnsupportedModel(_) => {
                LanProbeError::new("Hub model mismatch", e.to_string())
            }
            other => LanProbeError::new("Could not verify this Hub", other.to_string()),
        })?;
    Ok(LanStock {
        ip: selection.ip(),
        unit: probe.unit,
        skin: probe.skin,
        model: selection.model(),
        firmware: probe.firmware,
        switched_618: false,
    })
}

/// What the simulated Hub answers to a network: it joins any but one named "…5G…".
pub fn simulated_change(ssid: &str) -> WifiChange {
    let joins = !ssid.contains("5G");
    WifiChange {
        model: Model::Hub,
        system: simulated_hub(None).system,
        requested: ssid.to_owned(),
        address_unchanged: false,
        outcome: if joins {
            Outcome::Connected
        } else {
            Outcome::Failed
        },
        wifi: simulated_hub(joins.then(|| ssid.to_owned())).wifi,
    }
}

/// The simulated Hub: stock firmware, on `network` or on none (just reset).
pub fn simulated_hub(network: Option<String>) -> HubStatus {
    HubStatus {
        unit: None,
        model: Model::Hub,
        system: System::Stock {
            version: Some("4.15.600".to_owned()),
            skin: Some(106),
        },
        wifi: Some(match network {
            Some(name) => Wifi {
                network: Some(name),
                state: "connected".to_owned(),
                address: Some("192.168.1.50".to_owned()),
                last_error: None,
            },
            None => Wifi {
                network: None,
                state: "inactive".to_owned(),
                address: None,
                last_error: None,
            },
        }),
        ssh_key: None,
    }
}

/// Display hint only. Never turn the shared USB endpoint into an account
/// identity. The owner check and directed LAN probe remain independent.
#[cfg(desktop_owner)]
pub(super) fn usb_unit() -> Option<hng_core::hub::unit_id::UnitId> {
    use hng_core::{
        net,
        remote::usb_net::{hub_adapter, HUB_IP},
    };
    let adapter = hub_adapter()?;
    let host = net::Host::parse(&HUB_IP.to_string()).ok()?;
    let reply = net::get(&host, net::API_PORT, "/api/status", Duration::from_secs(3)).ok()?;
    if reply.status != 200 || hub_adapter() != Some(adapter) {
        return None;
    }
    let status: serde_json::Value = serde_json::from_slice(&reply.body).ok()?;
    if status["ok"] != true {
        return None;
    }
    hng_core::hub::unit_id::UnitId::from_serial(status["hub_id"].as_str()?)
}

/// The HID status can be incomplete while another Setup window is polling.
/// Require a live Hub service on the same verified USB network interface.
#[cfg(desktop_owner)]
fn direct_hub() -> Option<FoundHub> {
    use hng_core::remote::usb_net::{hub_adapter, HUB_IP};
    let adapter = hub_adapter()?;
    let host = hng_core::net::Host::parse(&HUB_IP.to_string()).ok()?;
    let hub = status::over_network(&host).ok()?;
    if hub.system != System::HarmonyNg || hub_adapter() != Some(adapter) {
        return None;
    }
    Some(FoundHub {
        // A USB IP is never a factory ID. Account selection probes it separately.
        id: String::new(),
        name: "USB Hub".into(),
        address: HUB_IP,
        version: hub.version,
        auth: true,
        ram: None,
    })
}

fn look_usb() -> Detection {
    let _usb = crate::stock_fw_ui::usb_turn();
    match status::over_usb() {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        Ok(found) if matches!(found.system, System::Stock { .. }) && !found.standard_stock_hub() => Detection::Problem {
            title: "Couldn’t confirm a standard Logitech Hub",
            detail: "Setup needs a standard Hub with a readable factory ID. Connect one Hub directly, wait for it to start and try again. The Pro 2400 uses Ethernet.".to_owned(),
        },
        #[cfg(desktop_owner)]
        Ok(mut found) if found.system == System::Unknown && direct_hub().is_some() => {
            found.system = System::HarmonyNg;
            Detection::Found(found)
        }
        Ok(found) => Detection::Found(found),
        Err(UsbError::NotFound | UsbError::Gone) => Detection::Looking,
        Err(UsbError::NoAnswer { .. }) => Detection::Problem {
            title: "Hub detected on USB, waiting for a response",
            detail: "Give it a minute to start. If it still does not answer, close other Harmony apps and try a different data cable.".to_owned(),
        },
        Err(UsbError::Busy { .. }) => Detection::Problem {
            title: "The Hub is in use by another program",
            detail: "Close the Logitech Harmony software, or any other Harmony tool, and this \
                     screen carries on by itself."
                .to_owned(),
        },
        Err(UsbError::PermissionDenied { detail }) => Detection::Problem {
            #[cfg(target_os = "android")]
            title: "USB permission needed",
            #[cfg(not(target_os = "android"))]
            title: "This computer does not let the app use the Hub",
            detail,
        },
        #[cfg(target_os="macos")]
        Err(UsbError::Os{..}) => Detection::Problem {
            title:"macOS couldn’t open the Hub’s USB interface",
            detail:"Connect only one Hub. If System Report sees it, quit other Harmony tools, reconnect directly with a data cable and wait for Setup to retry.".into(),
        },
        Err(other) => Detection::Problem {
            title: "The Hub did not answer as expected",
            detail: format!("{other}. Unplug it, wait a few seconds and plug it in again."),
        },
    }
}

/// A Wi-Fi failure, in a sentence for the screen.
pub fn wifi_error_text(error: &WifiError) -> String {
    match error {
        WifiError::NotOffered(_) => "This Hub does not take Wi-Fi settings over USB: an older \
                                     Harmony-NG, or its USB setup is turned off in its settings."
            .to_owned(),
        WifiError::Usb(UsbError::NotFound | UsbError::Gone) => {
            "The Hub was unplugged before it answered. Plug it in and try again.".to_owned()
        }
        WifiError::NotJoined { ssid, .. } => format!(
            "The Hub could not join {ssid}. Check the password (letters are case-sensitive) and \
             that it is a 2.4 GHz network."
        ),
        WifiError::Rejected(_) => "The Hub did not take these settings. Check the network name \
                                   and the password, and try again."
            .to_owned(),
        WifiError::Usb(other) => format!("The Hub did not take the settings: {other}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hng_core::hub::{lan_control::StockProbe, stock_export::lan::Selection, unit_id::UnitId};

    #[test]
    fn simulated_lan_probe_supports_standard_and_pro_2400() {
        let std_hub = Backend::Simulated
            .probe_stock_lan("192.168.1.50", "00000000000000-000001", "standard", None)
            .unwrap();
        assert_eq!(std_hub.model, "Standard Hub");
        assert_eq!(std_hub.skin, "106");

        let pro_hub = Backend::Simulated
            .probe_stock_lan("192.168.1.51", "00000000000000-000002", "pro-2400", None)
            .unwrap();
        assert_eq!(pro_hub.model, "Pro 2400");
        assert_eq!(pro_hub.skin, "115");
        let automatic = Backend::Simulated
            .probe_stock_lan("192.168.1.51", "", "pro-2400", None)
            .unwrap();
        assert_eq!(automatic, pro_hub);
        for address in ["192.168.1.50", "8.8.8.8", "127.0.0.1"] {
            assert!(Backend::Simulated
                .probe_stock_lan(address, "", "pro-2400", None)
                .is_err());
        }
        assert!(Backend::Simulated
            .probe_stock_lan("192.168.1.51", "bad", "pro-2400", None)
            .is_err());
    }

    #[test]
    fn lan_probe_rejects_bad_inputs_and_mismatches() {
        assert!(Backend::Simulated
            .probe_stock_lan("8.8.8.8", "00000000000000-000001", "standard", None)
            .is_err());
        assert!(Backend::Simulated
            .probe_stock_lan("192.168.1.50", "bad", "standard", None)
            .is_err());
        assert!(Backend::Simulated
            .probe_stock_lan("192.168.1.50", "00000000000000-999999", "standard", None)
            .is_err());

        let sel = Selection::new("192.168.1.50", "00000000000000-000001", "standard").unwrap();
        let wrong_unit = StockProbe {
            unit: UnitId::from_serial("00000000000000-000002").unwrap(),
            skin: "106".into(),
            model: "Standard Hub",
            firmware: None,
        };
        assert!(verify_lan_probe(sel, wrong_unit).is_err());

        let wrong_model = StockProbe {
            unit: sel.unit(),
            skin: "115".into(),
            model: "Pro 2400",
            firmware: None,
        };
        assert!(verify_lan_probe(sel, wrong_model).is_err());
    }
}
