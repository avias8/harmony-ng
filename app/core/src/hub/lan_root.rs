//! Orchestration for rooting a stock Hub over its LAN control service.
//!
//! This ports the sequence of `tools/root_hub_lan.py` on top of the transports in
//! [`crate::hub::lan_control`] and the payload builders in [`crate::hub::lan_payload`].
//!
//! The pure decision logic in this module — model/skin resolution, the identity
//! cross-check that binds a root to a known physical unit, the transport-selection
//! plan, and the staging path helpers — is unit-tested here. The full device I/O
//! sequence (arming the TDE gate, staging chunks, triggering the installer, waiting
//! for SSH) *drives* these decisions against a real Hub; it can only be validated on
//! hardware and is built in later slices on top of these primitives. Nothing in this
//! module contacts a Hub.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{json, Value};

use crate::hub::{
    lan_control::{self, Transport, WritePath},
    root::lan_payload,
    ssh_key::PublicKey,
    unit_id::UnitId,
};
use crate::net::{self, Host};
use crate::output::Output;

/// Default control-service ports, matching `tools/root_hub_lan.py`.
pub const XMPP_PORT: u16 = 5222;
pub const HBUS_PORT: u16 = 8088;
pub const SSH_PORT: u16 = 22;
/// Service domain used for the WebSocket HBus endpoint.
pub const DEFAULT_DOMAIN: &str = "svcs.myharmony.com";
/// Lua source is pushed in pieces this size to avoid control-service truncation.
pub const LUA_CHUNK_SIZE: usize = 512;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("Neither the stock control service nor SSH answered on this address")]
    Unreachable,
    #[error("The Hub at this address is already rooted (SSH is open)")]
    AlreadyRooted,
    #[error("The factory serial over the network does not match the one you entered")]
    SerialMismatch,
    #[error("This looks like a {found}, not the {expected} you selected")]
    ModelMismatch {
        expected: &'static str,
        found: &'static str,
    },
    #[error("Unrecognized Hub model (skin {0})")]
    UnsupportedModel(String),
    #[error("{0}")]
    Control(String),
    #[error("Could not arm the Hub's SSH boot trigger (code {code}: {error})")]
    TdeGateFailed { code: String, error: String },
    #[error(
        "Insufficient free space on /data ({available_kb} KB available, need at least 2560 KB)"
    )]
    InsufficientSpace { available_kb: u64 },
    #[error("The Hub-side installer failed: {0}")]
    InstallerFailed(String),
    #[error("Dropbear SSH did not open on port 22 in time")]
    SshTimeout,
}

impl From<lan_control::Error> for Error {
    fn from(err: lan_control::Error) -> Self {
        Self::Control(err.to_string())
    }
}

/// Progress stages for `root_over_lan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Connecting,
    Probing,
    Arming,
    Staging { sent: usize, total: usize },
    Triggering,
    WaitingForSsh,
}

/// Result of rooting a stock Hub over LAN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LanRooted {
    pub model: String,
    pub skin: String,
    pub firmware: Option<String>,
    pub address: String,
    pub payload_bytes: usize,
    pub session_only: bool,
    pub restarted: bool,
    pub ssh_open: bool,
}

impl Output for LanRooted {
    fn render_text(&self) -> String {
        let fw = self.firmware.as_deref().unwrap_or("version unknown");
        let mut text = format!(
            "Rooted the {} over LAN (stock {fw}, skin {}): Dropbear staged ({} bytes).",
            self.model, self.skin, self.payload_bytes
        );
        if self.session_only {
            text.push_str(
                " SSH is session-only until Harmony-NG is deployed; do not reboot the Hub.",
            );
        } else {
            text.push_str(" SSH is listening on port 22.");
        }
        text
    }
}

/// The descriptive model a stock `skin` identifies, or `None` for an unknown skin.
///
/// Skins 97 and 106 are the standard Hub; 115 (`0x73`) is the Pro 2400. This mirrors
/// the skin table in `probe_identity` and `root_hub_lan.py`, and the models accepted by
/// [`crate::hub::stock_export::lan::Selection::new`].
pub fn model_for_skin(skin: &str) -> Option<&'static str> {
    match skin {
        "97" | "106" => Some("Standard Hub"),
        "115" | "0x73" => Some("Pro 2400"),
        _ => None,
    }
}

/// Cross-check the identity probed over the control service against the operator's
/// selection (the IP, factory serial and model they entered). This binds the root to a
/// known physical unit *before* anything is written, and rejects a confused or swapped
/// target. The serial must match exactly and the probed skin must resolve to the
/// selected model.
pub fn check_identity(
    probed_unit: UnitId,
    probed_skin: &str,
    selected_unit: UnitId,
    selected_model: &str,
) -> Result<(), Error> {
    if probed_unit != selected_unit {
        return Err(Error::SerialMismatch);
    }
    match model_for_skin(probed_skin) {
        Some(model) if model == selected_model => Ok(()),
        Some(found) => Err(Error::ModelMismatch {
            expected: model_for_static(selected_model),
            found,
        }),
        None => Err(Error::UnsupportedModel(probed_skin.to_owned())),
    }
}

/// Normalize a selected model string to one of the two static labels, for error text.
fn model_for_static(model: &str) -> &'static str {
    match model {
        "Pro 2400" => "Pro 2400",
        _ => "Standard Hub",
    }
}

/// Which transport to drive, decided from which control-service ports answer.
///
/// Mirrors the port ladder in `root_hub_lan.py`'s `main`: SSH already open means the
/// Hub is rooted; an open XMPP port is used directly; otherwise the HBus HTTP port is
/// used, first attempting to enable XMPP over a WebSocket and falling back to HTTP POST.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// SSH (22) already answers — nothing to do.
    AlreadyRooted,
    /// Use the XMPP transport on [`XMPP_PORT`].
    Xmpp,
    /// Only the HBus port answers; try to enable XMPP, else use HTTP POST.
    Hbus,
}

/// Decide the transport plan from the observed port states.
pub fn choose_transport(ssh_open: bool, xmpp_open: bool, hbus_open: bool) -> Result<Plan, Error> {
    if ssh_open {
        return Err(Error::AlreadyRooted);
    }
    if xmpp_open {
        return Ok(Plan::Xmpp);
    }
    if hbus_open {
        return Ok(Plan::Hbus);
    }
    Err(Error::Unreachable)
}

/// A `/cache`-relative traversal path, as the `harmony.log?put` write primitive expects.
pub fn cache_traversal_path(abs_path: &str) -> String {
    format!("..{abs_path}")
}

/// A `/data`-relative traversal path, as the `connect.jsonfiletransfer?put` primitive expects.
pub fn data_traversal_path(abs_path: &str) -> String {
    format!("../..{abs_path}")
}

/// Split ASCII Lua source into pieces of at most `chunk` bytes, preserving order.
/// Matches `root_hub_lan.py`'s `split_text`: empty input yields no pieces.
pub fn split_text(text: &str, chunk: usize) -> Vec<String> {
    debug_assert!(chunk > 0);
    text.as_bytes()
        .chunks(chunk)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect()
}

/// Optional WebSocket fallback for commands that may not route over XMPP.
pub trait WebSocketFallback {
    fn call(&mut self, cmd: &str, params: Value, timeout: Duration) -> Result<String, Error>;
}

struct LiveWebSocketFallback<'a> {
    host: &'a Host,
    hbus_port: u16,
    domain: &'a str,
}

impl WebSocketFallback for LiveWebSocketFallback<'_> {
    fn call(&mut self, cmd: &str, params: Value, timeout: Duration) -> Result<String, Error> {
        if !net::port_open(self.host, self.hbus_port, Duration::from_millis(1500)).unwrap_or(false)
        {
            return Err(Error::Control("HBus port is closed".into()));
        }
        for hub_id in lan_control::discover_hub_ids_http(self.host, self.hbus_port) {
            let mut ws = lan_control::WebSocket::new(
                self.host.clone(),
                hub_id,
                self.hbus_port,
                self.domain.to_owned(),
            );
            if let Ok(resp) = ws.call(cmd, params.clone(), timeout) {
                if resp.code == "200" {
                    return Ok(resp.code);
                }
            }
        }
        Err(Error::Control("WebSocket fallback did not succeed".into()))
    }
}

fn inject_shell_cmd(
    transport: &mut dyn Transport,
    ws: &mut Option<&mut dyn WebSocketFallback>,
    cmd: &str,
) -> bool {
    let pkg_cmd = format!("__nonexistent__; {cmd}");
    if let Ok(resp) = transport.call(
        "setup.firmware?packageremove",
        json!({ "name": pkg_cmd }),
        Duration::from_secs(20),
    ) {
        if resp.code == "200" {
            return true;
        }
    }
    if let Some(ws) = ws.as_mut() {
        if ws
            .call(
                "setup.firmware?packageremove",
                json!({ "name": pkg_cmd }),
                Duration::from_secs(20),
            )
            .is_ok_and(|c| c == "200")
        {
            return true;
        }
    }
    false
}

fn inject_write_text(
    transport: &mut dyn Transport,
    ws: &mut Option<&mut dyn WebSocketFallback>,
    remote_path: &str,
    text: &str,
) -> Result<(), Error> {
    let parent = remote_path.rsplit_once('/').map(|(p, _)| p).unwrap_or("/");
    if !inject_shell_cmd(transport, ws, &format!("/bin/busybox mkdir -p '{parent}'")) {
        return Err(Error::Control(format!(
            "Failed to create staging directory {parent}"
        )));
    }
    let piece_size = 900;
    let bytes = text.as_bytes();
    let mut offset = 0;
    loop {
        let end = (offset + piece_size).min(bytes.len());
        let piece =
            std::str::from_utf8(&bytes[offset..end]).map_err(|e| Error::Control(e.to_string()))?;
        let escaped = piece.replace('\'', "'\\''");
        let op = if offset == 0 { ">" } else { ">>" };
        let cmd = format!("printf '%s' '{escaped}' {op} '{remote_path}'");
        if !inject_shell_cmd(transport, ws, &cmd) {
            return Err(Error::Control(format!(
                "Failed writing staged file {remote_path}"
            )));
        }
        offset = end;
        if offset >= bytes.len() {
            break;
        }
    }
    Ok(())
}

fn log_put(transport: &mut dyn Transport, abs_path: &str, data: &str) -> Result<(), Error> {
    let resp = transport.call(
        "harmony.log?put",
        json!({ "resource": [{ "fileName": cache_traversal_path(abs_path), "data": data }] }),
        Duration::from_secs(30),
    )?;
    if resp.code != "200" {
        return Err(Error::Control(format!(
            "harmony.log?put failed for {abs_path}: code={} {}",
            resp.code, resp.error
        )));
    }
    Ok(())
}

fn parse_df_available_kb(payload: &str) -> Option<u64> {
    let lines: Vec<&str> = payload.trim().lines().collect();
    if lines.len() < 2 {
        return None;
    }
    let parts: Vec<&str> = lines.last()?.split_whitespace().collect();
    parts.get(3)?.parse::<u64>().ok()
}

/// Root a stock Hub over an already-connected control-service transport.
/// Never falls back to USB and never writes anything before verifying serial and model.
#[allow(clippy::too_many_arguments)]
pub fn root_with_transport(
    transport: &mut dyn Transport,
    mut ws: Option<&mut dyn WebSocketFallback>,
    address: &str,
    selected_unit: UnitId,
    selected_model: &str,
    key: &PublicKey,
    ssh_check: &mut dyn FnMut() -> bool,
    progress: &mut dyn FnMut(Stage),
) -> Result<LanRooted, Error> {
    progress(Stage::Probing);
    let probe = lan_control::probe_stock_info(transport)?;
    check_identity(probe.unit, &probe.skin, selected_unit, selected_model)?;

    let write_path =
        lan_control::provisioning_write_path(transport).unwrap_or(WritePath::PackageCommand);
    let use_log_put = write_path == WritePath::Log;

    // Self-test shell injection via setup.firmware?packageremove + manifest readback.
    let probe_cmd = "__nonexistent__; /bin/busybox mkdir -p /pkg/_roottest; /bin/busybox echo '{\"probe\":true}' > /pkg/_roottest/manifest.json";
    let _ = transport.call(
        "setup.firmware?packageremove",
        json!({ "name": probe_cmd }),
        Duration::from_secs(20),
    );
    let probe_check = transport.call(
        "setup.firmware?packagemanifest",
        json!({ "name": "_roottest" }),
        Duration::from_secs(15),
    );
    let injection_confirmed = probe_check
        .ok()
        .filter(|r| r.code == "200")
        .and_then(|r| serde_json::from_str::<Value>(&r.payload).ok())
        .and_then(|v| v.get("manifest").cloned())
        .is_some_and(|m| !m.is_null());

    progress(Stage::Arming);
    let _ = transport.call(
        "harmony.log?put",
        json!({ "resource": [{ "fileName": "../etc/tdeenable", "data": "1\n" }] }),
        Duration::from_secs(30),
    );
    let mut check_resp = transport.call(
        "connect.jsonfiletransfer?get",
        Value::String("path=../../etc&file=tdeenable".into()),
        Duration::from_secs(20),
    )?;
    if check_resp.code == "594" {
        let pkg_cmd = "__nonexistent__; /bin/busybox echo 1 > /etc/tdeenable";
        let pkg_resp = transport.call(
            "setup.firmware?packageremove",
            json!({ "name": pkg_cmd }),
            Duration::from_secs(20),
        )?;
        if pkg_resp.code != "200" {
            if let Some(ws) = ws.as_mut() {
                let _ = ws.call(
                    "setup.firmware?packageremove",
                    json!({ "name": pkg_cmd }),
                    Duration::from_secs(20),
                );
            }
        }
        check_resp = transport.call(
            "connect.jsonfiletransfer?get",
            Value::String("path=../../etc&file=tdeenable".into()),
            Duration::from_secs(20),
        )?;
    }

    if injection_confirmed {
        inject_shell_cmd(
            transport,
            &mut ws,
            "/bin/busybox rm -rf /pkg/_roottest /pkg/hngssh_* /data/hngssh_*_stage /cache/hngssh_*_stage",
        );
    }

    let tde_active = check_resp.code == "200";
    let session_only = !tde_active && injection_confirmed;
    if !tde_active && !injection_confirmed {
        return Err(Error::TdeGateFailed {
            code: check_resp.code,
            error: check_resp.error,
        });
    }

    if injection_confirmed {
        inject_shell_cmd(
            transport,
            &mut ws,
            "(df -k /data || /bin/busybox df -k /data) > /data/.hngssh_df 2>/dev/null || true",
        );
        let df_resp = transport.call(
            "connect.jsonfiletransfer?get",
            Value::String("path=../../data&file=.hngssh_df".into()),
            Duration::from_secs(10),
        );
        inject_shell_cmd(transport, &mut ws, "/bin/busybox rm -f /data/.hngssh_df");
        if let Ok(df) = df_resp {
            if df.code == "200" {
                if let Some(available_kb) = parse_df_available_kb(&df.payload) {
                    if available_kb < 2560 {
                        return Err(Error::InsufficientSpace { available_kb });
                    }
                }
            }
        }
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut rand_bytes = [0u8; 2];
    let _ = getrandom::fill(&mut rand_bytes);
    let package_name = format!("hngssh_{ts}_{:02x}{:02x}", rand_bytes[0], rand_bytes[1]);
    let stage_path = format!("/data/{package_name}_stage");
    let pkg_abs = format!("/pkg/{package_name}");
    let stage_chunks_abs = format!("{stage_path}/chunks");

    let payload = lan_payload::build(key);
    let payload_bytes: usize = payload.files.iter().map(|f| f.bytes).sum();
    let loader_lua = lan_payload::loader(&stage_path);
    let stager_parts = split_text(&lan_payload::stager(&stage_path), LUA_CHUNK_SIZE);
    let manifest_lua = lan_payload::manifest(&payload);

    let stage_result: Result<(), Error> = (|| {
        let pkg_manifest = json!({ "plugin": package_name }).to_string();
        if injection_confirmed {
            inject_write_text(
                transport,
                &mut ws,
                &format!("{pkg_abs}/manifest.json"),
                &pkg_manifest,
            )?;
            if !inject_shell_cmd(
                transport,
                &mut ws,
                &format!("/bin/busybox mkdir -p '{stage_chunks_abs}'"),
            ) {
                return Err(Error::Control(
                    "Failed to create staging chunks directory".into(),
                ));
            }
        } else {
            let _ = transport.call(
                "connect.jsonfiletransfer?put",
                Value::String(format!(
                    "path={}&file=manifest.json&content={pkg_manifest}",
                    data_traversal_path(&pkg_abs)
                )),
                Duration::from_secs(30),
            )?;
            let _ = transport.call(
                "connect.jsonfiletransfer?put",
                Value::String(format!(
                    "path={}&file=.mkdir.json&content={{\"ok\":true}}",
                    data_traversal_path(&stage_chunks_abs)
                )),
                Duration::from_secs(30),
            )?;
        }

        if use_log_put {
            log_put(
                transport,
                &format!("{pkg_abs}/{package_name}.lua"),
                &loader_lua,
            )?;
            log_put(
                transport,
                &format!("{stage_path}/loader.count"),
                &format!("{}\n", stager_parts.len()),
            )?;
            for (idx, part) in stager_parts.iter().enumerate() {
                log_put(transport, &format!("{stage_path}/loader.{}", idx + 1), part)?;
            }
            log_put(
                transport,
                &format!("{stage_path}/manifest.lua"),
                &manifest_lua,
            )?;
        } else {
            inject_write_text(
                transport,
                &mut ws,
                &format!("{pkg_abs}/{package_name}.lua"),
                &loader_lua,
            )?;
            inject_write_text(
                transport,
                &mut ws,
                &format!("{stage_path}/loader.count"),
                &format!("{}\n", stager_parts.len()),
            )?;
            for (idx, part) in stager_parts.iter().enumerate() {
                inject_write_text(
                    transport,
                    &mut ws,
                    &format!("{stage_path}/loader.{}", idx + 1),
                    part,
                )?;
            }
            inject_write_text(
                transport,
                &mut ws,
                &format!("{stage_path}/manifest.lua"),
                &manifest_lua,
            )?;
        }

        let total = payload.chunks.len();
        for (idx, (chunk_id, data)) in payload.chunks.iter().enumerate() {
            progress(Stage::Staging {
                sent: idx + 1,
                total,
            });
            if use_log_put {
                log_put(transport, &format!("{stage_chunks_abs}/{chunk_id}"), data)?;
            } else {
                inject_write_text(
                    transport,
                    &mut ws,
                    &format!("{stage_chunks_abs}/{chunk_id}"),
                    data,
                )?;
            }
        }

        progress(Stage::Triggering);
        let disc = transport.call(
            "harmony.automation?discover",
            Value::String(format!("gatewayType={package_name}")),
            Duration::from_secs(60),
        )?;
        if disc.code != "200" {
            if let Some(ws) = ws.as_mut() {
                let _ = ws.call(
                    "harmony.automation?discover",
                    json!({ "gatewayType": package_name }),
                    Duration::from_secs(60),
                );
            }
        }

        if injection_confirmed && !ssh_check() {
            let lua_cmd = format!(
                "cd /opt/luaworks && /usr/bin/lua -e 'local fn=assert(loadfile(\"{pkg_abs}/{package_name}.lua\")); fn(\"{package_name}\"); package.loaded[\"{package_name}\"].discover()'"
            );
            inject_shell_cmd(transport, &mut ws, &lua_cmd);
        }

        if tde_active {
            if let Ok(res_check) = transport.call(
                "connect.jsonfiletransfer?get",
                Value::String(format!(
                    "path={}&file=result.json",
                    data_traversal_path(&stage_path)
                )),
                Duration::from_secs(20),
            ) {
                if res_check.code == "200" && !res_check.payload.is_empty() {
                    if let Ok(parsed) = serde_json::from_str::<Value>(&res_check.payload) {
                        if parsed.get("ok").and_then(Value::as_bool) == Some(false) {
                            let err = parsed
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown")
                                .to_owned();
                            return Err(Error::InstallerFailed(err));
                        }
                    }
                }
            }
        }
        Ok(())
    })();

    if stage_result.is_err() && injection_confirmed {
        inject_shell_cmd(
            transport,
            &mut ws,
            "/bin/busybox rm -rf /pkg/_roottest /pkg/hngssh_* /data/hngssh_*_stage /cache/hngssh_*_stage /data/.hngssh_df /etc/tdeenable",
        );
    }
    stage_result?;

    Ok(LanRooted {
        model: probe.model.to_owned(),
        skin: probe.skin,
        firmware: probe.firmware,
        address: address.to_owned(),
        payload_bytes,
        session_only,
        restarted: false,
        ssh_open: ssh_check(),
    })
}

/// Root a stock Hub over its LAN control service, verify serial/model before any write,
/// stage Dropbear, and wait for SSH on port 22 (no reboot).
pub fn root_over_lan(
    host: &Host,
    selected_unit: UnitId,
    selected_model: &str,
    key: &PublicKey,
    progress: &mut dyn FnMut(Stage),
) -> Result<LanRooted, Error> {
    progress(Stage::Connecting);
    let ssh_open = net::port_open(host, SSH_PORT, Duration::from_millis(1500)).unwrap_or(false);
    let xmpp_open = net::port_open(host, XMPP_PORT, Duration::from_secs(2)).unwrap_or(false);
    let hbus_open = net::port_open(host, HBUS_PORT, Duration::from_secs(2)).unwrap_or(false);

    let use_http_post = match choose_transport(ssh_open, xmpp_open, hbus_open)? {
        Plan::Xmpp => false,
        Plan::Hbus => !lan_control::enable_xmpp_via_websocket(
            host,
            HBUS_PORT,
            DEFAULT_DOMAIN,
            XMPP_PORT,
            Duration::from_secs(60),
        ),
        Plan::AlreadyRooted => return Err(Error::AlreadyRooted),
    };

    let mut xmpp;
    let mut http;
    let transport: &mut dyn Transport = if use_http_post {
        http = lan_control::HttpPost::new(host.clone(), HBUS_PORT);
        &mut http
    } else {
        xmpp = lan_control::Xmpp::connect(host, XMPP_PORT)?;
        &mut xmpp
    };
    let mut ws = LiveWebSocketFallback {
        host,
        hbus_port: HBUS_PORT,
        domain: DEFAULT_DOMAIN,
    };

    let mut rooted = root_with_transport(
        transport,
        Some(&mut ws),
        host.as_str(),
        selected_unit,
        selected_model,
        key,
        &mut || net::port_open(host, SSH_PORT, Duration::from_secs(1)).unwrap_or(false),
        progress,
    )?;

    if !rooted.ssh_open {
        progress(Stage::WaitingForSsh);
        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline {
            if net::port_open(host, SSH_PORT, Duration::from_secs(1)).unwrap_or(false) {
                rooted.ssh_open = true;
                return Ok(rooted);
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
        return Err(Error::SshTimeout);
    }

    Ok(rooted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERIAL_A: &str = "12345678901234-123456";
    const SERIAL_B: &str = "12345678901234-654321";

    fn unit(serial: &str) -> UnitId {
        UnitId::from_serial(serial).expect("valid serial")
    }

    #[test]
    fn skin_resolves_to_model() {
        assert_eq!(model_for_skin("97"), Some("Standard Hub"));
        assert_eq!(model_for_skin("106"), Some("Standard Hub"));
        assert_eq!(model_for_skin("115"), Some("Pro 2400"));
        assert_eq!(model_for_skin("0x73"), Some("Pro 2400"));
        assert_eq!(model_for_skin("999"), None);
        assert_eq!(model_for_skin(""), None);
    }

    #[test]
    fn identity_matches_when_serial_and_model_agree() {
        check_identity(unit(SERIAL_A), "106", unit(SERIAL_A), "Standard Hub").unwrap();
        check_identity(unit(SERIAL_A), "115", unit(SERIAL_A), "Pro 2400").unwrap();
    }

    #[test]
    fn identity_rejects_a_different_serial() {
        assert_eq!(
            check_identity(unit(SERIAL_B), "106", unit(SERIAL_A), "Standard Hub"),
            Err(Error::SerialMismatch)
        );
    }

    #[test]
    fn identity_rejects_a_model_the_skin_contradicts() {
        // Right unit, but a Pro skin while the operator selected a standard Hub.
        assert_eq!(
            check_identity(unit(SERIAL_A), "115", unit(SERIAL_A), "Standard Hub"),
            Err(Error::ModelMismatch {
                expected: "Standard Hub",
                found: "Pro 2400"
            })
        );
    }

    #[test]
    fn identity_rejects_an_unknown_skin() {
        assert_eq!(
            check_identity(unit(SERIAL_A), "999", unit(SERIAL_A), "Standard Hub"),
            Err(Error::UnsupportedModel("999".into()))
        );
    }

    #[test]
    fn transport_plan_follows_the_port_ladder() {
        // SSH open -> already rooted, whatever else is open.
        assert_eq!(
            choose_transport(true, true, true),
            Err(Error::AlreadyRooted)
        );
        assert_eq!(
            choose_transport(true, false, false),
            Err(Error::AlreadyRooted)
        );
        // XMPP open (and not SSH) -> XMPP.
        assert_eq!(choose_transport(false, true, false), Ok(Plan::Xmpp));
        assert_eq!(choose_transport(false, true, true), Ok(Plan::Xmpp));
        // Only HBus -> HBus ladder.
        assert_eq!(choose_transport(false, false, true), Ok(Plan::Hbus));
        // Nothing answers -> unreachable.
        assert_eq!(
            choose_transport(false, false, false),
            Err(Error::Unreachable)
        );
    }

    #[test]
    fn traversal_paths_match_the_python_tool() {
        assert_eq!(cache_traversal_path("/pkg/x/y.lua"), "../pkg/x/y.lua");
        assert_eq!(data_traversal_path("/pkg/x"), "../../pkg/x");
    }

    #[test]
    fn split_text_chunks_in_order_and_empties_to_nothing() {
        assert_eq!(split_text("abcdef", 2), vec!["ab", "cd", "ef"]);
        assert_eq!(split_text("abcde", 2), vec!["ab", "cd", "e"]);
        assert!(split_text("", 4).is_empty());
        let joined: String = split_text("hello world", LUA_CHUNK_SIZE).concat();
        assert_eq!(joined, "hello world");
    }

    struct MockHub {
        sysinfo: lan_control::Response,
        account_mode: Option<i64>,
        injection_works: bool,
        tde_code: String,
        df_payload: Option<String>,
        calls: Vec<String>,
    }

    impl MockHub {
        fn pro_session_only() -> Self {
            Self {
                sysinfo: lan_control::Response {
                    code: "200".into(),
                    payload: json!({
                        "serial_number": SERIAL_A,
                        "skin": 115,
                        "fw_ver": "4.15.600"
                    })
                    .to_string(),
                    ..Default::default()
                },
                account_mode: None,
                injection_works: true,
                tde_code: "594".into(),
                df_payload: Some("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/mtd 10000 2000 8000 20% /data\n".into()),
                calls: Vec::new(),
            }
        }
    }

    impl lan_control::Transport for MockHub {
        fn call(
            &mut self,
            cmd: &str,
            body: Value,
            _timeout: Duration,
        ) -> Result<lan_control::Response, lan_control::Error> {
            self.calls.push(cmd.to_owned());
            match cmd {
                "connect.sysinfo?get" => Ok(self.sysinfo.clone()),
                "setup.account" => Ok(match self.account_mode {
                    Some(m) => lan_control::Response {
                        code: "200".into(),
                        payload: json!({ "mode": m }).to_string(),
                        ..Default::default()
                    },
                    None => lan_control::Response {
                        code: "200".into(),
                        payload: "{}".into(),
                        ..Default::default()
                    },
                }),
                "setup.firmware?packageremove" => {
                    let name = body.get("name").and_then(Value::as_str).unwrap_or("");
                    if name.contains("/etc/tdeenable") && self.injection_works {
                        // In session-only Pro 2400 mode, /etc is read-only so tde_code stays 594.
                    }
                    Ok(lan_control::Response {
                        code: "200".into(),
                        ..Default::default()
                    })
                }
                "setup.firmware?packagemanifest" => Ok(lan_control::Response {
                    code: "200".into(),
                    payload: if self.injection_works {
                        r#"{"manifest":{"probe":true}}"#.into()
                    } else {
                        "{}".into()
                    },
                    ..Default::default()
                }),
                "connect.jsonfiletransfer?get" => {
                    let arg = body.as_str().unwrap_or("");
                    if arg.contains("file=tdeenable") {
                        Ok(lan_control::Response {
                            code: self.tde_code.clone(),
                            ..Default::default()
                        })
                    } else if arg.contains("file=.hngssh_df") {
                        Ok(lan_control::Response {
                            code: "200".into(),
                            payload: self.df_payload.clone().unwrap_or_default(),
                            ..Default::default()
                        })
                    } else if arg.contains("file=result.json") {
                        Ok(lan_control::Response {
                            code: "200".into(),
                            payload: r#"{"ok":true}"#.into(),
                            ..Default::default()
                        })
                    } else {
                        Ok(lan_control::Response {
                            code: "594".into(),
                            ..Default::default()
                        })
                    }
                }
                _ => Ok(lan_control::Response {
                    code: "200".into(),
                    ..Default::default()
                }),
            }
        }
    }

    fn test_key() -> PublicKey {
        PublicKey::parse("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJr3EJv7cOgxZ+2D/HY7dUPctdxEq8MHt8E9mWNCqJ6K harmony-hub-owner").unwrap()
    }

    #[test]
    fn root_with_transport_refuses_identity_mismatch_before_writes() {
        let mut hub = MockHub::pro_session_only();
        let err = root_with_transport(
            &mut hub,
            None,
            "192.168.1.50",
            unit(SERIAL_B),
            "Pro 2400",
            &test_key(),
            &mut || true,
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(err, Error::SerialMismatch);
        assert_eq!(hub.calls, vec!["connect.sysinfo?get"]);
    }

    #[test]
    fn root_with_transport_supports_pro_session_only_without_reboot() {
        let mut hub = MockHub::pro_session_only();
        let rooted = root_with_transport(
            &mut hub,
            None,
            "192.168.1.50",
            unit(SERIAL_A),
            "Pro 2400",
            &test_key(),
            &mut || true,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(rooted.model, "Pro 2400");
        assert_eq!(rooted.skin, "115");
        assert_eq!(rooted.firmware.as_deref(), Some("4.15.600"));
        assert!(rooted.session_only);
        assert!(!rooted.restarted);
        assert!(hub.calls.iter().any(|c| c == "harmony.automation?discover"));
    }

    #[test]
    fn root_with_transport_supports_standard_mode3_with_tde_gate() {
        let mut hub = MockHub {
            sysinfo: lan_control::Response {
                code: "200".into(),
                payload: json!({
                    "serial_number": SERIAL_A,
                    "skin": 106,
                    "fw_ver": "4.15.600"
                })
                .to_string(),
                ..Default::default()
            },
            account_mode: Some(3),
            injection_works: false,
            tde_code: "200".into(),
            df_payload: None,
            calls: Vec::new(),
        };
        let rooted = root_with_transport(
            &mut hub,
            None,
            "192.168.1.50",
            unit(SERIAL_A),
            "Standard Hub",
            &test_key(),
            &mut || true,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(rooted.model, "Standard Hub");
        assert!(!rooted.session_only);
        assert!(!rooted.restarted);
        assert!(hub.calls.iter().any(|c| c == "harmony.log?put"));
    }

    #[test]
    fn root_with_transport_fails_if_tde_and_injection_both_fail() {
        let mut hub = MockHub {
            injection_works: false,
            ..MockHub::pro_session_only()
        };
        let err = root_with_transport(
            &mut hub,
            None,
            "192.168.1.50",
            unit(SERIAL_A),
            "Pro 2400",
            &test_key(),
            &mut || false,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, Error::TdeGateFailed { .. }));
    }

    #[test]
    fn root_with_transport_rejects_low_data_space() {
        let mut hub = MockHub {
            df_payload: Some("Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/mtd 10000 9000 1000 90% /data\n".into()),
            ..MockHub::pro_session_only()
        };
        let err = root_with_transport(
            &mut hub,
            None,
            "192.168.1.50",
            unit(SERIAL_A),
            "Pro 2400",
            &test_key(),
            &mut || true,
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(err, Error::InsufficientSpace { available_kb: 1000 });
    }
}
