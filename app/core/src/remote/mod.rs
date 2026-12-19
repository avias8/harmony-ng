//! Pure-Rust USB touchscreen remote installer and updater (no Python, no PyInstaller helper,
//! and no external `ssh`, `scp`, `ssh-keygen`, or `ip` subprocesses).

pub mod backup;
pub mod deploy;
pub mod diagnose;
pub mod identity;
#[cfg(not(feature = "remote-update-only"))]
pub mod root;
pub mod system;
#[cfg(any(target_os = "linux", not(feature = "remote-update-only")))]
mod usb_info;
#[cfg(target_os = "macos")]
mod usb_macos;
pub mod usb_net;
#[cfg(windows)]
mod usb_windows;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::hub_ssh::{self, Remote, Session, SshError};
use crate::net::Host;
use crate::owner_key;

pub use self::diagnose::Condition;
use self::usb_net::{UsbLinkState, REMOTE_IP};

const CMD_TIMEOUT: Duration = Duration::from_secs(20);
const MFG_TIMEOUT: Duration = Duration::from_secs(60);
const MFG_BYTES: usize = 11 * 4096;
/// Finds the factory record and the device file it is read through, with shell builtins and
/// `cat` alone: a stock Elite (2.6.37) has no `dd` or `basename`, and no `/dev/ubi*` files, but
/// shows each flash volume as an MTD device with one. Sets `d` (the device file, which may not
/// exist) and `v` (its `major:minor`).
const MFG_FIND: &str = r#"d=; v=; for n in /sys/class/ubi/ubi*_*; do
if [ "$(cat "$n/name" 2>/dev/null)" = mfg ]; then v=$(cat "$n/dev" 2>/dev/null); d=/dev/${n##*/}; break; fi
done
if [ ! -e "$d" ]; then while read -r p s e l; do
if [ "$l" = '"mfg"' ]; then p=${p%:}; i=${p#mtd}; v=90:$((i * 2)); d=/dev/$p; [ -e "$d" ] || [ ! -e "/dev/mtdblock$i" ] || d=/dev/mtdblock$i; break; fi
done < /proc/mtd; fi
[ -n "$d" ] || exit 3
"#;
/// Only reads. Exit 3: no factory record; 4: the remote has no device file for it.
const MFG_READ: &str = r#"[ -e "$d" ] || exit 4
if type dd >/dev/null 2>&1; then dd if="$d" bs=4096 count=11 2>/dev/null; else cat "$d" 2>/dev/null; fi"#;
/// The same through our BusyBox (standard input) and a device file of our own, both in the
/// remote's RAM and removed again. Nothing is written to its flash.
const MFG_READ_STAGED: &str = r#"t=/tmp/hng-model-@ID@; mkdir -m 700 $t || exit 5
trap 'rm -f $t/busybox $t/mfg; rmdir $t' EXIT
cat > $t/busybox && chmod 700 $t/busybox || exit 5
$t/busybox mknod $t/mfg c ${v%:*} ${v#*:} || exit 5
$t/busybox dd if=$t/mfg bs=4096 count=11 2>/dev/null"#;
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
    /// The remote runs a kernel this runtime cannot run on (the stock 2.6.37 kernel and a
    /// `v4-time64` runtime): its next step is the move to Linux 6.18 (`kernel6`), not `install`.
    #[serde(default)]
    pub needs_kernel6: bool,
    /// Currently installed Harmony-NG remote_ui version read from the handset (when present).
    #[serde(default)]
    pub current_version: Option<String>,
    /// Running Linux kernel reported by `uname -r` (e.g. `2.6.37-...` or `6.18.65-harmony`).
    #[serde(default)]
    pub kernel: Option<String>,
    /// Private backup folder on this computer for this remote.
    #[serde(default)]
    pub backup_dir: Option<String>,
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
/// accepts only a remote already on record. The keys are tried in turn (see
/// [`owner_keys`]); returns the session and the key it took.
fn connect(existing: bool, keys: &[PathBuf]) -> Result<(Session, PathBuf), &'static str> {
    let known_hosts = hub_ssh::known_hosts_file().ok_or("owner")?;
    let host = Host::parse(&REMOTE_IP.to_string()).map_err(|_| "route")?;
    // A USB route that cannot be opened keeps its own code, as before keys were tried.
    let mut route = None;
    owner_key::try_keys(keys.iter().cloned(), |key| {
        let socket = usb_net::connect_remote(Duration::from_secs(5)).map_err(|code| {
            route = Some(code);
            SshError::Connect {
                host: REMOTE_IP.to_string(),
                reason: code.to_owned(),
            }
        })?;
        Session::connect_bound(&host, socket, key, &known_hosts, existing)
    })
    .map_err(|e| match (route, e) {
        (Some(code), _) => code,
        (None, SshError::HostKeyChanged { .. }) => "host_key",
        (None, SshError::KnownHostsFile { .. }) if existing => "unrecorded",
        (None, SshError::Connect { .. } | SshError::Broken { .. } | SshError::Timeout { .. }) => {
            "unreachable"
        }
        _ => "owner",
    })
}

/// The keys to try with a remote, the likeliest first: `chosen` (picked in Setup for this
/// remote), `SSH_KEY`, the key remembered for the remote `token` (when known) or the default
/// key, then every other owner key on this computer.
fn owner_keys(chosen: Option<&Path>, token: &str) -> Result<Vec<PathBuf>, &'static str> {
    let dir = owner_key::ssh_dir().map_err(|_| "owner")?;
    let mut keys: Vec<PathBuf> = chosen.map(Path::to_owned).into_iter().collect();
    if let Some(env_key) = std::env::var_os("SSH_KEY").filter(|p| !p.is_empty()) {
        keys.push(PathBuf::from(env_key));
    }
    let device = owner_key::Device::remote(token);
    if let Ok(Some(key)) = owner_key::for_device(&dir, device.as_ref()) {
        keys.push(key.private_path);
    }
    keys.extend(owner_key::candidates(&dir));
    keys.dedup();
    if keys.is_empty() {
        return Err("owner");
    }
    Ok(keys)
}

/// Remembers the key a remote took, so it is tried first next time. Best effort: a choice that
/// cannot be written only costs a retry with the other keys.
fn remember_key(token: &str, key: &Path) {
    if let (Ok(dir), Some(device)) = (owner_key::ssh_dir(), owner_key::Device::remote(token)) {
        let _ = owner_key::remember(&dir, &device, key);
    }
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
    if action == "kernel6" {
        return kernel6(folder, version, pins_json, target, &mut |_| {}).map_err(|e| e.code);
    }
    run_with_key(folder, version, pins_json, action, target, None)
}

/// [`run`], with an owner key chosen for this remote tried first. The key the remote takes is
/// remembered for it (by its factory token) on this computer.
pub fn run_with_key(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    action: &str,
    target: &str,
    key: Option<&Path>,
) -> Result<Handset, String> {
    run_with_firmware(folder, version, pins_json, action, target, key, None)
}

/// Keep the packaged support files and backup destination. Only the ARM UI
/// can come from a separately verified stable release.
pub fn run_with_firmware(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    action: &str,
    target: &str,
    key: Option<&Path>,
    image: Option<&crate::release::stable::Touchscreen>,
) -> Result<Handset, String> {
    if action == "kernel6" {
        return kernel6_with_options(folder, version, pins_json, target, key, image, &mut |_| {})
            .map_err(|e| e.code);
    }
    run_inner(folder, version, pins_json, action, target, key, image).map_err(str::to_owned)
}

/// Where [`kernel6`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kernel6Stage {
    Checking,
    /// Saving a verified archive of the original settings files before touching `/data`.
    BackingUpFiles,
    /// The stock-kernel part of the 6.18 runtime (SSH tools, scripts, BusyBox).
    Preparing,
    /// The switch or update itself.
    System(system::Stage),
    /// The 6.18 runtime (`remote_ui`, themes), then its restart.
    Deploying,
    WaitingForUi,
}

/// What stopped [`kernel6`]: a code for the apps' words, and the details.
#[derive(Debug, Clone)]
pub struct Kernel6Error {
    pub code: String,
    pub detail: String,
}

impl Kernel6Error {
    fn code(code: &str) -> Self {
        Self {
            code: code.to_owned(),
            detail: String::new(),
        }
    }
}

impl From<&'static str> for Kernel6Error {
    fn from(code: &'static str) -> Self {
        Self::code(code)
    }
}

impl From<system::SystemError> for Kernel6Error {
    fn from(e: system::SystemError) -> Self {
        Self {
            code: e.code().to_owned(),
            detail: e.to_string(),
        }
    }
}

impl std::fmt::Display for Kernel6Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            f.write_str(&self.code)
        } else {
            write!(f, "{}: {}", self.code, self.detail)
        }
    }
}

/// What the remote on USB runs and whether [`kernel6`] can move it, without changing anything.
#[derive(Debug, Clone, Serialize)]
pub struct Kernel6Check {
    pub model: String,
    pub token: String,
    /// `uname -r`.
    pub release: String,
    pub mode: system::Mode,
}

/// The remote folder holds a `v4-time64` runtime and the 6.18 system's files.
pub fn kernel6_bundle(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
) -> Result<(deploy::Bundle, system::Files), Kernel6Error> {
    let remote_dir = resolve_remote_dir(folder, pins_json.is_some()).ok_or("bundle")?;
    let bundle = deploy::check_bundle(&remote_dir, version, pins_json)?;
    if bundle.platform != "v4-time64" {
        return Err(Kernel6Error::code("kernel6_bundle"));
    }
    let files = system::Files::find(&remote_dir);
    files.check()?;
    Ok((bundle, files))
}

/// Reads the remote on USB (model, unit, kernel) for [`kernel6`]: only reads.
pub fn kernel6_check(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
) -> Result<Kernel6Check, Kernel6Error> {
    let (bundle, files) = kernel6_bundle(folder, version, pins_json)?;
    let (mut session, _) = usb_session("", None)?;
    let (model, token, release) = identify_for(&mut session, &bundle)?;
    let mode = system::plan(&mut session, &files)?;
    Ok(Kernel6Check {
        model,
        token,
        release,
        mode,
    })
}

fn usb_session(
    target: &str,
    chosen_key: Option<&Path>,
) -> Result<(Session, Vec<PathBuf>), Kernel6Error> {
    if !matches!(usb_net::detect_usb_state()?, UsbLinkState::Ethernet { .. }) {
        usb_net::verify_usb_ethernet()?;
    }
    let keys = owner_keys(chosen_key, target)?;
    let trusted_only = cfg!(feature = "remote-update-only");
    let (session, used_key) = connect(trusted_only, &keys).map_err(|code| match code {
        "unrecorded" => "owner",
        other => other,
    })?;
    Ok((session, vec![used_key]))
}

/// The model, unit and kernel, the factory record read with a BusyBox that runs on that kernel.
fn identify_for(
    session: &mut Session,
    bundle: &deploy::Bundle,
) -> Result<(String, String, String), Kernel6Error> {
    let release = session
        .exec("uname -r", b"", CMD_TIMEOUT)
        .map_err(|_| "unreachable")?
        .stdout_text()
        .trim()
        .to_owned();
    let bb = if bundle.kernel_too_old(&release) {
        bundle.for_stock_kernel()?.busybox()
    } else {
        bundle.busybox()
    };
    let bb = fs::read(bb).map_err(|_| "bundle")?;
    let (model, token) = identify_remote(session, &bb)?;
    Ok((model, token, release))
}

/// Moves the Harmony-NG remote on USB (`target`: its unit token from a check) to the Linux 6.18
/// system and installs the `v4-time64` runtime of the remote folder, as
/// `remote/deploy_remote.py` (stock-kernel part), `tools/install_remote_kernel6.py` and
/// `remote/deploy_remote.py` (again) do in turn. A remote on 6.18 already gets the system's
/// update and the runtime. The switch's backup of every UBI volume goes in the remote's backup
/// folder (`remote-<date>/`). The caller has shown [`system::WARNING`].
pub fn kernel6(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    target: &str,
    progress: &mut dyn FnMut(Kernel6Stage),
) -> Result<Handset, Kernel6Error> {
    kernel6_with_options(folder, version, pins_json, target, None, None, progress)
}

/// [`kernel6`] with an optional explicit owner key, optional signed stable UI image, and live
/// stage progress reporting. In non-`remote-update-only` builds, this also completes a
/// `State::FirstInstall` remote (backing up original files before staging support tools and
/// moving to Linux 6.18) and repairs partial/broken installs while still blocking downgrades.
pub fn kernel6_with_options(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    target: &str,
    key: Option<&Path>,
    image: Option<&crate::release::stable::Touchscreen>,
    progress: &mut dyn FnMut(Kernel6Stage),
) -> Result<Handset, Kernel6Error> {
    if !valid_token(target) {
        return Err("request".into());
    }
    progress(Kernel6Stage::Checking);
    let (mut bundle, mut files) = kernel6_bundle(folder, version, pins_json)?;
    files.static_remote_ui = select_ui(&mut bundle, image)?;
    let (mut session, keys) = usb_session(target, key)?;
    let (model, token, release) = identify_for(&mut session, &bundle)?;
    if token != target {
        return Err("changed".into());
    }
    remember_key(&token, &keys[0]);
    let state = classify_runtime(&mut session)?;
    #[cfg(feature = "remote-update-only")]
    if state != State::Update {
        return Err("upgrade_only".into());
    }
    #[cfg(not(feature = "remote-update-only"))]
    if !matches!(state, State::Update | State::FirstInstall) {
        return Err("changed".into());
    }
    let condition =
        diagnose::read_facts(&mut session).map_or(Condition::Unknown, |facts| facts.condition());
    guard_version_for_condition(&mut session, &bundle.version, state, condition)?;
    let backup_dir = backup::backup_folder(&folder.join("Hub files"), &token)?;

    if bundle.kernel_too_old(&release) {
        let prepare = bundle.for_stock_kernel()?;
        if state == State::FirstInstall {
            progress(Kernel6Stage::BackingUpFiles);
            let stock_bb = fs::read(prepare.busybox()).map_err(|_| "bundle")?;
            backup::run_backup(&mut session, &stock_bb, &backup_dir)?;
        }
        // what the switch needs on the stock kernel: /data/busybox with ubiupdatevol, the
        // scripts that know 6.18; the stock-kernel runtime keeps running
        progress(Kernel6Stage::Preparing);
        let hashes = deploy::remote_hashes(&mut session)?;
        deploy::preflight(&mut session, &prepare, &hashes)?;
        deploy::deploy(&mut session, &prepare)?;
    }

    let mut reconnect = || -> Option<Box<dyn Remote>> {
        let (session, _) = connect(true, &keys).ok()?;
        Some(Box::new(session))
    };
    let installed = system::install(
        &mut session,
        &files,
        &backup_dir,
        &mut reconnect,
        system::Wait::default(),
        &mut |stage| progress(Kernel6Stage::System(stage)),
    )?;
    drop(session);

    progress(Kernel6Stage::Deploying);
    let (mut session, _) = connect(true, &keys).map_err(Kernel6Error::code)?;
    let bb = fs::read(bundle.busybox()).map_err(|_| "bundle")?;
    if identify_remote(&mut session, &bb)? != (model.clone(), token.clone()) {
        return Err("changed".into());
    }
    let hashes = deploy::remote_hashes(&mut session)?;
    deploy::preflight(&mut session, &bundle, &hashes)?;
    if let Some(image) = image {
        image.checked_path()?;
    }
    let ui = deploy::md5_hex(&fs::read(files.static_remote_ui).map_err(|_| "bundle")?);
    deploy::deploy(&mut session, &bundle)?;
    drop(session);

    progress(Kernel6Stage::WaitingForUi);
    let sync =
        deploy::md5_hex(&fs::read(bundle.dir.join("bin/remote_sync")).map_err(|_| "bundle")?);
    for _ in 0..30 {
        std::thread::sleep(Duration::from_secs(3));
        let Ok((mut check, _)) = connect(true, &keys) else {
            continue;
        };
        if identify_remote(&mut check, &bb).is_ok_and(|id| id != (model.clone(), token.clone())) {
            return Err("changed".into());
        }
        if verify_installed(&mut check, &ui, &sync) {
            return Ok(Handset {
                state: State::Installed,
                model,
                token,
                condition: Condition::Running,
                needs_kernel6: false,
                current_version: Some(bundle.version.clone()),
                kernel: Some(installed.release.clone()),
                backup_dir: Some(backup_dir.display().to_string()),
                ..Handset::default()
            });
        }
    }
    Err(Kernel6Error {
        code: "unconfirmed".into(),
        detail: format!(
            "the remote runs {} but its remote_ui did not start",
            installed.release
        ),
    })
}

fn select_ui(
    bundle: &mut deploy::Bundle,
    image: Option<&crate::release::stable::Touchscreen>,
) -> Result<PathBuf, &'static str> {
    let Some(image) = image else {
        return Ok(bundle.dir.join("bin/remote_ui"));
    };
    if bundle.platform != "v4-time64"
        || crate::hub::plugins::compare_versions(image.version(), &bundle.version).is_lt()
    {
        return Err("bundle");
    }
    let path = image.checked_path()?;
    let file = bundle
        .files
        .iter_mut()
        .find(|f| f.remote == "/data/remote_ui")
        .ok_or("bundle")?;
    file.local = path.clone();
    bundle.version = image.version().to_owned();
    Ok(path)
}

// As on Android, HARMONY_REMOTE_VERSION is a NUL-terminated string in the ARM image.
pub(crate) fn image_version(bytes: &[u8]) -> Result<&str, &'static str> {
    if bytes.len() < 64 || !bytes.starts_with(b"\x7fELF\x01\x01") || bytes[18..20] != [40, 0] {
        return Err("version");
    }
    let mut found = None;
    for raw in bytes
        .split(|b| *b == 0)
        .filter(|s| (5..=40).contains(&s.len()))
    {
        let Ok(text) = std::str::from_utf8(raw) else {
            continue;
        };
        let base = text.split(['-', '+']).next().unwrap_or("");
        if base.split('.').count() != 3 || !base.split('.').all(|s| s.parse::<u32>().is_ok()) {
            continue;
        }
        if base
            .split('.')
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
            < 4
        {
            continue;
        }
        if base != text || found.is_some_and(|v| v != base) {
            return Err("version");
        }
        found = Some(base);
    }
    found.ok_or("version")
}

fn read_installed_version(session: &mut impl Remote) -> Option<String> {
    let out = session.exec("cat /data/remote_ui", b"", MFG_TIMEOUT).ok()?;
    if !out.success() || out.stdout.len() > 8 * 1024 * 1024 {
        return None;
    }
    image_version(&out.stdout).ok().map(str::to_owned)
}

fn guard_version(session: &mut impl Remote, selected: &str) -> Result<(), &'static str> {
    let out = session
        .exec("cat /data/remote_ui", b"", MFG_TIMEOUT)
        .map_err(|_| "version")?;
    if !out.success() || out.stdout.len() > 8 * 1024 * 1024 {
        return Err("version");
    }
    if crate::hub::plugins::compare_versions(image_version(&out.stdout)?, selected).is_gt() {
        return Err("newer");
    }
    Ok(())
}

/// Refuses downgrades in every state/condition. Skips version checks on `FirstInstall` (no UI
/// installed yet) and permits repairing an unreadable/corrupt binary when `Partial` or
/// `NotRunning`.
fn guard_version_for_condition(
    session: &mut impl Remote,
    selected: &str,
    state: State,
    condition: Condition,
) -> Result<(), &'static str> {
    if state != State::Update {
        return Ok(());
    }
    match guard_version(session, selected) {
        Err("version") if matches!(condition, Condition::Partial | Condition::NotRunning) => Ok(()),
        other => other,
    }
}

fn run_inner(
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
    action: &str,
    target: &str,
    chosen_key: Option<&Path>,
    image: Option<&crate::release::stable::Touchscreen>,
) -> Result<Handset, &'static str> {
    // Enforce the public channel independently of the UI.
    #[cfg(feature = "remote-update-only")]
    if !matches!(action, "check" | "install" | "bundle" | "kernel6") {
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
    let mut bundle = deploy::check_bundle(&remote_dir, version, pins_json)?;
    let ui_path = select_ui(&mut bundle, image)?;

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
            // Allow converting a stock Logitech remote with a v4-time64 bundle when it carries
            // the Linux 6.18 system files (`kernel6/`). Fail closed otherwise.
            if bundle.platform != "v4" && !system::Files::present(&remote_dir) {
                return Err("kernel6_first");
            }
            // Verify backup destination before touching the stock remote.
            let hub_folder = folder.join("Hub files");
            backup::backup_folder(&hub_folder, target)?;
            root::root_stock_over_usb(target, chosen_key)?;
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
    let keys = owner_keys(chosen_key, target)?;
    let (mut session, key) = connect(trusted_only, &keys).map_err(|code| match code {
        "unrecorded" => "owner",
        other => other,
    })?;
    // The key that got in goes first from here on, through the restart after the install.
    let keys = vec![key.clone()];

    // A v4-time64 runtime does not run on the stock kernel: such a remote is only read here, with
    // the runtime's stock-kernel BusyBox, and its next step is the move to 6.18 (`kernel6`).
    let release = session
        .exec("uname -r", b"", CMD_TIMEOUT)
        .map_err(|_| "unreachable")?
        .stdout_text();
    let needs_kernel6 = bundle.kernel_too_old(&release);
    let bundle = if needs_kernel6 {
        match current_action {
            "check" => {}
            // `kernel6` takes a remote that already runs Harmony-NG
            "first-install" => return Err("kernel6_first"),
            _ => return Err("kernel6"),
        }
        bundle.for_stock_kernel()?
    } else {
        bundle
    };
    let busybox_bytes = fs::read(bundle.busybox()).map_err(|_| "bundle")?;
    let (model, token) = identify_remote(&mut session, &busybox_bytes)?;
    if (!target.is_empty() || current_action != "check") && target != token {
        return Err("changed");
    }
    remember_key(&token, &key);

    let state = classify_runtime(&mut session)?;
    let condition =
        diagnose::read_facts(&mut session).map_or(Condition::Unknown, |facts| facts.condition());
    if state == State::Update && current_action == "install" {
        guard_version_for_condition(&mut session, &bundle.version, state, condition)?;
    }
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
        let current_version = (state == State::Update)
            .then(|| read_installed_version(&mut session))
            .flatten();
        return Ok(Handset {
            state,
            model,
            token,
            condition,
            needs_kernel6,
            current_version,
            kernel: Some(release.trim().to_owned()),
            backup_dir: Some(backup_dir.display().to_string()),
            ..Handset::default()
        });
    }

    // Double-check identity before backup.
    if identify_remote(&mut session, &busybox_bytes)? != (model.clone(), token.clone()) {
        return Err("changed");
    }
    backup::run_backup(&mut session, &busybox_bytes, &backup_dir)?;

    // Re-check identity and runtime state before deploying.
    if identify_remote(&mut session, &busybox_bytes)? != (model.clone(), token.clone())
        || classify_runtime(&mut session)? != state
    {
        return Err("changed");
    }

    if let Some(image) = image {
        image.checked_path()?;
    }
    let expected_ui_md5 = deploy::md5_hex(&fs::read(ui_path).map_err(|_| "bundle")?);
    deploy::deploy(&mut session, &bundle)?;
    drop(session);

    // Wait for the remote to come back with the installed binaries running.
    let expected_sync_md5 =
        deploy::md5_hex(&fs::read(bundle.dir.join("bin/remote_sync")).map_err(|_| "bundle")?);

    let mut confirmed = false;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_secs(3));
        // The host key was recorded or matched above, so only that remote can answer now.
        let mut check_sess = match connect(true, &keys) {
            Ok((session, _)) => session,
            Err("host_key") => return Err("host_key"),
            Err(_) => continue,
        };
        match identify_remote(&mut check_sess, &busybox_bytes) {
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
        needs_kernel6: false,
        current_version: Some(bundle.version.clone()),
        kernel: Some(release.trim().to_owned()),
        backup_dir: Some(backup_dir.display().to_string()),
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
        needs_kernel6: false,
        current_version: None,
        kernel: Some("2.6.37 (Logitech)".into()),
        backup_dir: None,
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

/// Checks `uname -m` starts with `arm` and reads the factory `mfg` identity block over SSH.
/// Only reads: `model_device` when the remote has no device file for that block.
pub fn inspect_remote<R: Remote>(ssh: &mut R) -> Result<(String, String), &'static str> {
    let arch = ssh
        .exec("uname -m", b"", CMD_TIMEOUT)
        .map_err(|_| "unreachable")?;
    if !arch.success() {
        return Err("model_read");
    }
    if !arch.stdout_text().trim().starts_with("arm") {
        return Err("identity");
    }
    read_model(ssh, &format!("{MFG_FIND}{MFG_READ}"), b"")
}

/// [`inspect_remote`], for a freshly converted remote too: without a device file for the factory
/// block it reads through `busybox` (the verified bundle's) from the remote's RAM.
fn identify_remote<R: Remote>(
    ssh: &mut R,
    busybox: &[u8],
) -> Result<(String, String), &'static str> {
    match inspect_remote(ssh) {
        Err("model_device" | "model_read") => {
            let mut rnd = [0u8; 8];
            getrandom::fill(&mut rnd).map_err(|_| "model_read")?;
            let id: String = rnd.iter().map(|b| format!("{b:02x}")).collect();
            let staged = MFG_READ_STAGED.replace("@ID@", &id);
            read_model(ssh, &format!("{MFG_FIND}{staged}"), busybox)
        }
        result => result,
    }
}

fn read_model<R: Remote>(
    ssh: &mut R,
    command: &str,
    input: &[u8],
) -> Result<(String, String), &'static str> {
    let mfg = ssh
        .exec(command, input, MFG_TIMEOUT)
        .map_err(|_| "unreachable")?;
    match mfg.status {
        Some(0) => {}
        Some(3) => return Err("model_missing"),
        Some(4) => return Err("model_device"),
        _ => return Err("model_read"),
    }
    if mfg.stdout.is_empty() {
        return Err("model_read");
    }
    identity::parse_mfg_identity(&mfg.stdout[..mfg.stdout.len().min(MFG_BYTES)])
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

    /// Runs the real commands in `/bin/sh` on a made-up remote: `root` stands in for `/`, and
    /// only `tools` are in the PATH, as on a stock remote.
    #[cfg(unix)]
    struct ShellRemote {
        root: TempDir,
        inputs: usize,
    }

    #[cfg(unix)]
    impl ShellRemote {
        fn new(tools: &[&str]) -> Self {
            let root = TempDir::new().unwrap();
            for dir in ["bin", "dev", "proc", "sys/class/ubi", "tmp"] {
                fs::create_dir_all(root.path().join(dir)).unwrap();
            }
            for tool in tools {
                let real = ["/bin", "/usr/bin"]
                    .iter()
                    .map(|d| Path::new(d).join(tool))
                    .find(|p| p.exists())
                    .unwrap();
                std::os::unix::fs::symlink(real, root.path().join("bin").join(tool)).unwrap();
            }
            fs::write(
                root.path().join("proc/mtd"),
                "dev:    size   erasesize  name\n",
            )
            .unwrap();
            Self { root, inputs: 0 }
        }

        fn put(&self, path: &str, data: &[u8]) {
            let path = self.root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }

        fn leftovers(&self) -> usize {
            fs::read_dir(self.root.path().join("tmp")).unwrap().count()
        }
    }

    #[cfg(unix)]
    impl Remote for ShellRemote {
        fn exec(&mut self, command: &str, input: &[u8], _: Duration) -> Result<Output, SshError> {
            if command == "uname -m" {
                return Ok(Output {
                    status: Some(0),
                    stdout: b"armv5tejl\n".to_vec(),
                    stderr: Vec::new(),
                });
            }
            self.inputs += input.len();
            let root = self.root.path().to_str().unwrap();
            let mut command = command.replace("/dev/null", "@NULL@");
            // "/tmp/" first: on Linux `root` is itself in /tmp.
            for dir in ["/tmp/", "/sys/class", "/proc/mtd", "/dev/"] {
                command = command.replace(dir, &format!("{root}{dir}"));
            }
            let command = command.replace("@NULL@", "/dev/null");
            let mut child = std::process::Command::new("/bin/sh")
                .args(["-c", &command])
                .env_clear()
                .env("PATH", self.root.path().join("bin"))
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let _ = child.stdin.take().unwrap().write_all(input);
            let out = child.wait_with_output().unwrap();
            Ok(Output {
                status: out.status.code().map(|c| c as u32),
                stdout: out.stdout,
                stderr: out.stderr,
            })
        }

        fn exec_to(
            &mut self,
            _: &str,
            _: &mut dyn Write,
            _: Duration,
            _: &mut dyn FnMut(u64),
        ) -> Result<(Option<u32>, Vec<u8>), SshError> {
            unreachable!()
        }

        fn host(&self) -> &str {
            "192.168.2.1"
        }
    }

    /// No `dd`, `awk` or `basename`: the stock BusyBox has no `dd` (docs/FIRST_INSTALL_REMOTE.md).
    #[cfg(unix)]
    const STOCK_TOOLS: [&str; 5] = ["cat", "chmod", "mkdir", "rm", "rmdir"];

    /// Stands in for our BusyBox: `mknod` checks the numbers and "opens" the block, `dd` reads it.
    #[cfg(unix)]
    fn busybox(root: &Path, numbers: &str) -> Vec<u8> {
        format!(
            "#!/bin/sh\ncase $1 in mknod) [ \"$3 $4 $5\" = \"c {numbers}\" ] && /bin/cp {}/block \"$2\" ;; dd) /bin/cat \"${{2#if=}}\" ;; esac\n",
            root.display()
        )
        .into_bytes()
    }

    #[test]
    fn arm_image_requires_an_unambiguous_release_version() {
        let mut image = vec![0; 64];
        image[..6].copy_from_slice(b"\x7fELF\x01\x01");
        image[18] = 40;
        assert!(image_version(&image).is_err());
        image.extend_from_slice(b"4.1.3\0");
        assert_eq!(image_version(&image), Ok("4.1.3"));
        image.extend_from_slice(b"4.1.2\0");
        assert!(image_version(&image).is_err());
    }

    struct MockUiBinaryRemote {
        binary: Vec<u8>,
        ok: bool,
    }

    impl Remote for MockUiBinaryRemote {
        fn exec(&mut self, command: &str, _: &[u8], _: Duration) -> Result<Output, SshError> {
            let stdout = if command == "cat /data/remote_ui" && self.ok {
                self.binary.clone()
            } else {
                Vec::new()
            };
            Ok(Output {
                status: Some(if self.ok { 0 } else { 1 }),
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
            unreachable!()
        }

        fn host(&self) -> &str {
            "192.168.2.1"
        }
    }

    fn arm_elf_with_version(version: &str) -> Vec<u8> {
        let mut image = vec![0; 64];
        image[..6].copy_from_slice(b"\x7fELF\x01\x01");
        image[18] = 40;
        image.extend_from_slice(version.as_bytes());
        image.push(0);
        image
    }

    #[test]
    fn guard_version_for_condition_blocks_downgrades_and_allows_partial_repair() {
        let mut newer = MockUiBinaryRemote {
            binary: arm_elf_with_version("4.2.0"),
            ok: true,
        };
        for cond in [
            Condition::Running,
            Condition::Partial,
            Condition::NotRunning,
            Condition::Unknown,
        ] {
            assert_eq!(
                guard_version_for_condition(&mut newer, "4.1.2", State::Update, cond),
                Err("newer")
            );
        }
        assert_eq!(
            guard_version_for_condition(
                &mut newer,
                "4.1.2",
                State::FirstInstall,
                Condition::Converted
            ),
            Ok(())
        );

        let mut corrupt = MockUiBinaryRemote {
            binary: b"truncated".to_vec(),
            ok: true,
        };
        assert_eq!(
            guard_version_for_condition(&mut corrupt, "4.1.2", State::Update, Condition::Running),
            Err("version")
        );
        assert_eq!(
            guard_version_for_condition(&mut corrupt, "4.1.2", State::Update, Condition::Partial),
            Ok(())
        );
        assert_eq!(
            guard_version_for_condition(
                &mut corrupt,
                "4.1.2",
                State::Update,
                Condition::NotRunning
            ),
            Ok(())
        );
    }

    #[test]
    fn read_installed_version_handles_valid_and_corrupt_binaries() {
        let mut valid = MockUiBinaryRemote {
            binary: arm_elf_with_version("4.1.2"),
            ok: true,
        };
        assert_eq!(read_installed_version(&mut valid), Some("4.1.2".into()));

        let mut empty = MockUiBinaryRemote {
            binary: Vec::new(),
            ok: true,
        };
        assert_eq!(read_installed_version(&mut empty), None);

        let mut failed = MockUiBinaryRemote {
            binary: arm_elf_with_version("4.1.2"),
            ok: false,
        };
        assert_eq!(read_installed_version(&mut failed), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_model_is_read_without_dd() {
        for tools in [&STOCK_TOOLS[..], &["cat", "dd"]] {
            let mut ubi = ShellRemote::new(tools);
            ubi.put("sys/class/ubi/ubi0_0/name", b"root\n");
            ubi.put("sys/class/ubi/ubi0_3/name", b"mfg\n");
            ubi.put("dev/ubi0_3", &mfg_block());
            assert_eq!(inspect_remote(&mut ubi).unwrap().0, "Ultimate");

            let table = b"dev:    size   erasesize  name\nmtd0: 00040000 00020000 \"uboot\"\nmtd2: 00040000 00020000 \"mfg\"\n";
            for node in ["dev/mtd2", "dev/mtdblock2"] {
                let mut mtd = ShellRemote::new(tools);
                mtd.put("proc/mtd", table);
                mtd.put(node, &mfg_block());
                assert_eq!(inspect_remote(&mut mtd).unwrap().0, "Ultimate", "{node}");
                assert_eq!(mtd.inputs, 0);
            }
        }
    }

    /// The volumes and device files a converted Elite reported (kernel 2.6.37, 2026-12-15).
    #[cfg(unix)]
    #[test]
    fn a_converted_elite_is_read_without_writing_anything() {
        let mut ssh = ShellRemote::new(&["cat", "awk"]);
        let names = ["kernel", "kernel2", "root", "data", "cache", "mfg", "log"];
        let mut table = String::from(
            "dev:    size   erasesize  name\nmtd0: 00020000 00020000 \"u-boot env\"\nmtd1: 000a0000 00020000 \"ubl\"\nmtd2: 00140000 00020000 \"u-boot\"\nmtd3: 07e00000 00020000 \"ubi\"\n",
        );
        for (i, name) in names.iter().enumerate() {
            ssh.put(
                &format!("sys/class/ubi/ubi0_{i}/name"),
                format!("{name}\n").as_bytes(),
            );
            ssh.put(
                &format!("sys/class/ubi/ubi0_{i}/dev"),
                format!("252:{}\n", i + 1).as_bytes(),
            );
            let n = i + 4;
            table.push_str(&format!("mtd{n}: 0003e000 0001f000 \"{name}\"\n"));
            for node in [format!("dev/mtd{n}"), format!("dev/mtdblock{n}")] {
                ssh.put(&node, b"another volume");
            }
        }
        ssh.put("proc/mtd", table.as_bytes());
        // the whole volume: longer than the record
        let mut volume = mfg_block();
        volume.resize(0x3e000, 0xff);
        ssh.put("dev/mtd9", &volume);
        assert_eq!(inspect_remote(&mut ssh).unwrap().0, "Ultimate");
        assert_eq!((ssh.inputs, ssh.leftovers()), (0, 0));
    }

    #[cfg(unix)]
    #[test]
    fn a_remote_without_device_files_is_read_from_ram_and_left_clean() {
        let table: &[u8] = b"dev:    size   erasesize  name\nmtd2: 00040000 00020000 \"mfg\"\n";
        for (ubi, numbers) in [(true, "252 4"), (false, "90 4")] {
            let mut ssh = ShellRemote::new(&STOCK_TOOLS);
            if ubi {
                ssh.put("sys/class/ubi/ubi0_3/name", b"mfg\n");
                ssh.put("sys/class/ubi/ubi0_3/dev", b"252:4\n");
            } else {
                ssh.put("proc/mtd", table);
            }
            ssh.put("block", &mfg_block());
            assert_eq!(inspect_remote(&mut ssh), Err("model_device"));
            let good = busybox(ssh.root.path(), numbers);
            assert_eq!(identify_remote(&mut ssh, &good).unwrap().0, "Ultimate");
            assert_eq!(ssh.leftovers(), 0);
            let bad = busybox(ssh.root.path(), "1 1");
            assert_eq!(identify_remote(&mut ssh, &bad), Err("model_read"));
            assert_eq!(ssh.leftovers(), 0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_model_is_not_blamed_on_the_owner_key() {
        let mut ssh = ShellRemote::new(&STOCK_TOOLS);
        assert_eq!(identify_remote(&mut ssh, b"unused"), Err("model_missing"));
        assert_eq!(ssh.inputs, 0);
        ssh.put("sys/class/ubi/ubi0_3/name", b"mfg\n");
        ssh.put("dev/ubi0_3", b"not a factory block");
        assert_eq!(identify_remote(&mut ssh, b"unused"), Err("identity"));
    }
}
