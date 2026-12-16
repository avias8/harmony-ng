//! Pure-Rust USB touchscreen remote installer and updater (no Python, no PyInstaller helper,
//! and no external `ssh`, `scp`, `ssh-keygen`, or `ip` subprocesses).

pub mod backup;
pub mod deploy;
pub mod diagnose;
pub mod identity;
#[cfg(not(feature = "remote-update-only"))]
pub mod root;
#[cfg(any(target_os = "linux", not(feature = "remote-update-only")))]
mod usb_info;
#[cfg(target_os = "macos")]
mod usb_macos;
pub mod usb_net;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::hub_ssh::{self, Remote, Session, SshError};
use crate::net::Host;
use crate::owner_key;

pub use self::diagnose::Condition;
use self::usb_net::{UsbLinkState, REMOTE_IP};

const CMD_TIMEOUT: Duration = Duration::from_secs(20);
const MFG_READ_CMD: &str = concat!(
    r#"for n in /sys/class/ubi/ubi*_*; do "#,
    r#"if [ "$(cat "$n/name" 2>/dev/null)" = mfg ]; then dd if="/dev/$(basename "$n")" bs=4096 count=11 2>/dev/null; exit; fi; "#,
    r#"done; "#,
    r#"d=$(awk '/"mfg"/ {sub(":","",$1); print $1; exit}' /proc/mtd); "#,
    r#"[ -n "$d" ] && dd if="/dev/$d" bs=4096 count=11 2>/dev/null"#,
);
const RUNTIME_STATE_CMD: &str = concat!(
    "if [ -e /data/remote_ui ] || [ -e /data/elite_ui ] || [ -e /data/codex_elite ]; then ",
    "echo update; ",
    "elif [ -d /opt/luadraws ] && [ -d /data ] && [ -d /etc ]; then ",
    "echo first_install; fi",
);

#[derive(Debug, Deserialize, Default, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Bundle,
    Stock,
    FirstInstall,
    Update,
    Installed,
}

#[derive(Debug, Deserialize, Default, Clone, PartialEq, Eq)]
pub struct Handset {
    pub state: State,
    pub stock_version: Option<String>,
    pub model: String,
    pub token: String,
    /// What a check found beyond `state`: an installation that stopped part way is an `Update`
    /// or a `FirstInstall` too, and needs other words.
    #[serde(default)]
    pub condition: Condition,
    /// Before a conversion: whether the network range the remote will need is free.
    #[serde(default)]
    pub address: AddressCheck,
}

/// The remote always uses 192.168.2.1 on its own USB network.
#[derive(Debug, Deserialize, Default, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AddressCheck {
    #[default]
    Free,
    /// This computer is on that range through another connection: converting has to wait.
    InUse,
    /// Something further away answers at the address. Converting is safe, since the USB network
    /// takes precedence while the remote is connected.
    AnsweredElsewhere,
}

/// A session with the remote over its USB interface, never over another route. `existing`
/// accepts only a remote already on record.
fn connect(existing: bool) -> Result<Session, &'static str> {
    let key = find_owner_private_key()?;
    let known_hosts = hub_ssh::known_hosts_file().ok_or("owner")?;
    let host = Host::parse(&REMOTE_IP.to_string()).map_err(|_| "route")?;
    let socket = usb_net::connect_remote(Duration::from_secs(5))?;
    Session::connect_bound(&host, socket, &key, &known_hosts, existing).map_err(|e| match e {
        SshError::HostKeyChanged { .. } => "host_key",
        SshError::KnownHostsFile { .. } if existing => "unrecorded",
        SshError::Connect { .. } | SshError::Broken { .. } | SshError::Timeout { .. } => {
            "unreachable"
        }
        _ => "owner",
    })
}

/// Runs a touchscreen remote action (`bundle`, `bundle-full`, `usb-check`, `check`, `root`,
/// `first-install`, `install`) in-process using pure Rust.
///
/// `folder` is the parent directory containing `Hub files/` and `Remote files/` (or a checkout
/// containing `remote/` when `pins_json` is `None`).
pub fn run(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    action: &str,
    target: &str,
) -> Result<Handset, String> {
    run_inner(folder, version, pins_json, action, target).map_err(str::to_owned)
}

fn run_inner(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    action: &str,
    target: &str,
) -> Result<Handset, &'static str> {
    // Enforce the public channel independently of the UI.
    #[cfg(feature = "remote-update-only")]
    if !matches!(action, "check" | "install" | "bundle") {
        return Err("upgrade_only");
    }

    if !matches!(
        action,
        "check" | "usb-check" | "install" | "first-install" | "root" | "bundle" | "bundle-full"
    ) || (matches!(action, "install" | "first-install" | "root") && !valid_token(target))
    {
        return Err("request");
    }

    let remote_dir = resolve_remote_dir(folder, pins_json.is_some()).ok_or("bundle")?;
    let bundle = deploy::check_bundle(&remote_dir, version, pins_json)?;

    if action == "bundle-full" {
        #[cfg(feature = "remote-update-only")]
        return Err("upgrade_only");
        #[cfg(not(feature = "remote-update-only"))]
        return Ok(Handset::default());
    }
    if action == "bundle" {
        return Ok(Handset::default());
    }

    #[allow(unused_mut)]
    let mut link = usb_net::detect_usb_state()?;

    if action == "usb-check" {
        #[cfg(feature = "remote-update-only")]
        return Err("upgrade_only");
        #[cfg(not(feature = "remote-update-only"))]
        {
            return describe_usb(link, target);
        }
    }

    #[allow(unused_mut)]
    let mut current_action = action;

    if matches!(link, UsbLinkState::Hid) {
        #[cfg(feature = "remote-update-only")]
        {
            return Err("upgrade_only");
        }
        #[cfg(not(feature = "remote-update-only"))]
        {
            let info = check_stock_hid(target)?;
            if current_action == "check" {
                return Ok(info);
            }
            if current_action != "root" {
                // A stock remote is read-only here; converting it is a separate confirmed action.
                return Err("changed");
            }
            // Verify backup destination before touching the stock remote.
            let hub_folder = folder.join("Hub files");
            backup::backup_folder(&hub_folder, target)?;
            root::root_stock_over_usb(target)?;
            link = usb_net::detect_usb_state()?;
            if matches!(link, UsbLinkState::Hid) {
                return Err("interrupted");
            }
            current_action = "check";
        }
    } else if current_action == "root" && matches!(link, UsbLinkState::Ethernet { .. }) {
        // Only a factory-stock HID remote is converted; a networked remote is past this step.
        return Err("changed");
    }

    // Must be on verified USB Ethernet from here onward.
    if !matches!(link, UsbLinkState::Ethernet { .. }) {
        usb_net::verify_usb_ethernet()?;
    }

    let trusted_only = cfg!(feature = "remote-update-only");
    let mut session = connect(trusted_only).map_err(|code| match code {
        "unrecorded" => "owner",
        other => other,
    })?;

    let (model, token) = inspect_remote(&mut session)?;
    if (!target.is_empty() || current_action != "check") && target != token {
        return Err("changed");
    }

    let state = classify_runtime(&mut session)?;
    #[cfg(feature = "remote-update-only")]
    if state != State::Update {
        return Err("upgrade_only");
    }

    if current_action != "check" {
        let expected_action = match state {
            State::FirstInstall => "first-install",
            State::Update => "install",
            _ => return Err("changed"),
        };
        if current_action != expected_action {
            return Err("changed");
        }
    }

    let hub_folder = folder.join("Hub files");
    let backup_dir = backup::backup_folder(&hub_folder, &token)?;
    let hashes = deploy::remote_hashes(&mut session)?;
    deploy::preflight(&mut session, &bundle, &hashes)?;

    if current_action == "check" {
        // If we got here from `root`, return FirstInstall (matching original contract).
        if action == "root" && state != State::FirstInstall {
            return Err("unconfirmed");
        }
        let condition = diagnose::read_facts(&mut session)
            .map_or(Condition::Unknown, |facts| facts.condition());
        return Ok(Handset {
            state,
            model,
            token,
            condition,
            ..Handset::default()
        });
    }

    // Double-check identity before backup.
    if inspect_remote(&mut session)? != (model.clone(), token.clone()) {
        return Err("changed");
    }
    let busybox_bytes = fs::read(bundle.busybox()).map_err(|_| "bundle")?;
    backup::run_backup(&mut session, &busybox_bytes, &backup_dir)?;

    // Re-check identity and runtime state before deploying.
    if inspect_remote(&mut session)? != (model.clone(), token.clone())
        || classify_runtime(&mut session)? != state
    {
        return Err("changed");
    }

    deploy::deploy(&mut session, &bundle)?;
    drop(session);

    // Wait for the remote to come back with the installed binaries running.
    let expected_ui_md5 =
        deploy::md5_hex(&fs::read(bundle.dir.join("bin/remote_ui")).map_err(|_| "bundle")?);
    let expected_sync_md5 =
        deploy::md5_hex(&fs::read(bundle.dir.join("bin/remote_sync")).map_err(|_| "bundle")?);

    let mut confirmed = false;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_secs(3));
        // The host key was recorded or matched above, so only that remote can answer now.
        let mut check_sess = match connect(true) {
            Ok(session) => session,
            Err("host_key") => return Err("host_key"),
            Err(_) => continue,
        };
        match inspect_remote(&mut check_sess) {
            Ok(id) if id != (model.clone(), token.clone()) => return Err("changed"),
            Ok(_) => {}
            Err(_) => continue,
        }
        if verify_installed(&mut check_sess, &expected_ui_md5, &expected_sync_md5) {
            confirmed = true;
            break;
        }
    }
    if !confirmed {
        return Err("unconfirmed");
    }

    Ok(Handset {
        state: State::Installed,
        model,
        token,
        condition: Condition::Running,
        ..Handset::default()
    })
}

/// Linux diagnostics only. Never initiate an SSH connection, switch USB
/// modes or return a token that can be used for installation.
#[cfg(target_os = "linux")]
pub fn inspect_touchscreen_usb() -> Result<Handset, &'static str> {
    let info = describe_usb(usb_net::detect_usb_state()?, "")?;
    Ok(Handset {
        state: State::Stock,
        model: info.model,
        ..Handset::default()
    })
}

#[cfg(any(target_os = "linux", not(feature = "remote-update-only")))]
fn describe_usb(link: UsbLinkState, target: &str) -> Result<Handset, &'static str> {
    match link {
        UsbLinkState::Hid => check_stock_hid(target),
        UsbLinkState::Ethernet { .. } => Err("network"),
        UsbLinkState::Disconnected => Err("usb"),
    }
}

#[cfg(any(target_os = "linux", not(feature = "remote-update-only")))]
fn check_stock_hid(target: &str) -> Result<Handset, &'static str> {
    let info = usb_info::stock_info()?;
    if !target.is_empty() && info.token != target {
        return Err("changed");
    }
    Ok(Handset {
        state: State::Stock,
        stock_version: Some(info.version),
        model: info.model,
        token: info.token,
        condition: Condition::Stock,
        address: if usb_net::check_range_is_free().is_err() {
            AddressCheck::InUse
        } else if usb_net::address_used_elsewhere() {
            AddressCheck::AnsweredElsewhere
        } else {
            AddressCheck::Free
        },
    })
}

fn resolve_remote_dir(folder: &Path, require_packaged: bool) -> Option<PathBuf> {
    let packaged = folder.join("Remote files");
    if packaged.is_dir() {
        return Some(packaged);
    }
    if !require_packaged {
        let checkout = folder.join("remote");
        if checkout.is_dir() {
            return Some(checkout);
        }
    }
    None
}

fn find_owner_private_key() -> Result<PathBuf, &'static str> {
    if let Some(env_key) = std::env::var_os("SSH_KEY").filter(|p| !p.is_empty()) {
        let path = PathBuf::from(env_key);
        if path.is_file() {
            return Ok(path);
        }
    }
    let dir = owner_key::ssh_dir().map_err(|_| "owner")?;
    if let Ok(Some(owner)) = owner_key::find(&dir) {
        return Ok(owner.private_path);
    }
    // Also accept any newest harmony_owner_* private key file (matching deploy_remote.py).
    let mut keys: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("harmony_owner_") || name.ends_with(".pub") {
                return None;
            }
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            Some((meta.modified().ok()?, e.path()))
        })
        .collect();
    keys.sort_by_key(|k| std::cmp::Reverse(k.0));
    keys.into_iter().next().map(|(_, p)| p).ok_or("owner")
}

/// Checks `uname -m` starts with `arm` and reads the factory `mfg` identity block over SSH.
pub fn inspect_remote<R: Remote>(ssh: &mut R) -> Result<(String, String), &'static str> {
    let arch = ssh
        .exec("uname -m", b"", CMD_TIMEOUT)
        .map_err(|_| "owner")?;
    if !arch.success() {
        return Err("owner");
    }
    if !arch.stdout_text().trim().starts_with("arm") {
        return Err("identity");
    }
    let mfg = ssh
        .exec(MFG_READ_CMD, b"", CMD_TIMEOUT)
        .map_err(|_| "owner")?;
    if !mfg.success() {
        return Err("owner");
    }
    identity::parse_mfg_identity(&mfg.stdout)
}

/// Classifies the remote as `Update` (existing/legacy Harmony-NG) or `FirstInstall` (stock rooted).
pub fn classify_runtime<R: Remote>(ssh: &mut R) -> Result<State, &'static str> {
    let out = ssh
        .exec(RUNTIME_STATE_CMD, b"", CMD_TIMEOUT)
        .map_err(|_| "owner")?;
    if !out.success() {
        return Err("owner");
    }
    match out.stdout_text().trim() {
        "update" => Ok(State::Update),
        "first_install" => Ok(State::FirstInstall),
        _ => Err("preflight"),
    }
}

/// Verifies `remote_ui` is running (`pidof remote_ui`) and both installed binaries match MD5.
pub fn verify_installed<R: Remote>(ssh: &mut R, ui_md5: &str, sync_md5: &str) -> bool {
    let Ok(out) = ssh.exec(
        "pidof remote_ui >/dev/null && md5sum /data/remote_ui /data/remote_sync",
        b"",
        CMD_TIMEOUT,
    ) else {
        return false;
    };
    if !out.success() {
        return false;
    }
    let mut by_path = HashMap::new();
    for line in out.stdout_text().lines() {
        let mut parts = line.split_whitespace();
        if let (Some(hash), Some(path)) = (parts.next(), parts.next()) {
            by_path.insert(path.to_owned(), hash.to_ascii_lowercase());
        }
    }
    by_path.get("/data/remote_ui").map(String::as_str) == Some(ui_md5)
        && by_path.get("/data/remote_sync").map(String::as_str) == Some(sync_md5)
}

fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::hub_ssh::{Output, SshError};
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn bundle_action_validates_pinned_remote_files() {
        let tmp = TempDir::new().unwrap();
        let remote_dir = tmp.path().join("Remote files");
        deploy::tests::make_bundle(&remote_dir);
        let pins = deploy::tests::pins_for(&remote_dir);

        assert_eq!(
            run(tmp.path(), "4.0.2", Some(&pins), "bundle", ""),
            Ok(Handset::default())
        );
        assert_eq!(
            run(tmp.path(), "4.0.1", Some(&pins), "bundle", ""),
            Err("bundle".into())
        );
        #[cfg(feature = "remote-update-only")]
        assert_eq!(
            run(tmp.path(), "4.0.2", Some(&pins), "bundle-full", ""),
            Err("upgrade_only".into())
        );
        #[cfg(not(feature = "remote-update-only"))]
        assert_eq!(
            run(tmp.path(), "4.0.2", Some(&pins), "bundle-full", ""),
            Ok(Handset::default())
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn diagnostic_does_not_connect_or_provision() {
        assert_eq!(describe_usb(UsbLinkState::Disconnected, ""), Err("usb"));
        let network = UsbLinkState::Ethernet {
            adapter: "fixture".into(),
            index: 1,
            local_ip: std::net::Ipv4Addr::LOCALHOST,
        };
        assert_eq!(describe_usb(network, ""), Err("network"));
    }

    #[cfg(feature = "remote-update-only")]
    #[test]
    fn restricted_build_blocks_stock_and_root_actions() {
        let token = "a".repeat(64);
        for action in ["root", "first-install", "usb-check", "bundle-full", "other"] {
            assert_eq!(
                run(Path::new(""), "4.0.2", None, action, &token),
                Err("upgrade_only".into())
            );
        }
        for action in ["bundle", "check", "install"] {
            assert_eq!(
                run(Path::new(""), "4.0.2", None, action, &token),
                Err("bundle".into())
            );
        }
        assert_eq!(
            run(Path::new(""), "4.0.2", None, "install", ""),
            Err("request".into())
        );
    }

    #[test]
    fn request_validation_requires_target_token_for_mutating_actions() {
        #[cfg(not(feature = "remote-update-only"))]
        for action in ["install", "first-install", "root"] {
            assert_eq!(
                run(Path::new("/none"), "4.0.2", None, action, ""),
                Err("request".into())
            );
            assert_eq!(
                run(Path::new("/none"), "4.0.2", None, action, "short"),
                Err("request".into())
            );
        }
        #[cfg(not(feature = "remote-update-only"))]
        assert_eq!(
            run(Path::new("/none"), "4.0.2", None, "unknown", ""),
            Err("request".into())
        );
    }

    struct MockInspectRemote {
        arch: String,
        mfg: Vec<u8>,
        state_out: String,
        verify_out: String,
    }

    impl Remote for MockInspectRemote {
        fn exec(&mut self, command: &str, _: &[u8], _: Duration) -> Result<Output, SshError> {
            let stdout = if command == "uname -m" {
                self.arch.as_bytes().to_vec()
            } else if command.contains("/proc/mtd") {
                self.mfg.clone()
            } else if command.contains("first_install") {
                self.state_out.as_bytes().to_vec()
            } else if command.contains("pidof remote_ui") {
                self.verify_out.as_bytes().to_vec()
            } else {
                Vec::new()
            };
            Ok(Output {
                status: Some(0),
                stdout,
                stderr: Vec::new(),
            })
        }

        fn exec_to(
            &mut self,
            _: &str,
            _: &mut dyn Write,
            _: Duration,
            _: &mut dyn FnMut(u64),
        ) -> Result<(Option<u32>, Vec<u8>), SshError> {
            Ok((Some(0), Vec::new()))
        }

        fn host(&self) -> &str {
            "192.168.2.1"
        }
    }

    /// A synthetic factory record of an Ultimate.
    pub(super) fn mfg_block() -> Vec<u8> {
        let mut blob = vec![0u8; 0x9000];
        blob.extend_from_slice(b"harmony!");
        for item in [
            b"unitid".as_slice(),
            b"12345678901234-000000".as_slice(),
            b"skin".as_slice(),
            b"0x64".as_slice(),
        ] {
            blob.extend_from_slice(&(item.len() as u32).to_be_bytes());
            blob.extend_from_slice(item);
        }
        blob
    }

    #[test]
    fn inspect_classify_and_verify_installed_work_over_ssh_trait() {
        let mut ssh = MockInspectRemote {
            arch: "armv5tejl\n".into(),
            mfg: mfg_block(),
            state_out: "update\n".into(),
            verify_out: "aaaa  /data/remote_ui\nbbbb  /data/remote_sync\n".into(),
        };
        let (model, token) = inspect_remote(&mut ssh).unwrap();
        assert_eq!(model, "Ultimate");
        assert_eq!(token, identity::sha256_hex(b"12345678901234-000000"));
        assert_eq!(classify_runtime(&mut ssh), Ok(State::Update));
        assert!(verify_installed(&mut ssh, "aaaa", "bbbb"));
        assert!(!verify_installed(&mut ssh, "aaaa", "cccc"));

        ssh.state_out = "first_install\n".into();
        assert_eq!(classify_runtime(&mut ssh), Ok(State::FirstInstall));

        ssh.state_out = String::new();
        assert_eq!(classify_runtime(&mut ssh), Err("preflight"));

        ssh.arch = "mips\n".into();
        assert_eq!(inspect_remote(&mut ssh), Err("identity"));
    }
}
