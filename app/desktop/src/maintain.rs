//! The update and the recovery of a Hub on the network (`docs/APP_TOOLS_DESIGN.md` 8.2 and
//! 8.3): the Hub is looked at first, then the phases run as the install's do, each with a result
//! in a few words or a reason to stop.
//!
//! - The update: the setup backed up (`hng_core::hub::config_backup`), the Hub's kernel and root
//!   file system compared with this release and written only where they differ, then the restart
//!   (`hng_core::hub::system::install`), Harmony-NG brought to this release
//!   (`hng_core::hub::deploy`, only the files that differ) and the check that it answers.
//! - Put back a setup backup (`hng_core::hub::setup_restore`).
//! - Put back the Bluetooth settings files a factory reset erased, from the Logitech system the
//!   switch saved (`hng_core::hub::bt_firmware`).
//! - Back to the Logitech firmware, from the partitions the switch saved
//!   (`hng_core::hub::rollback`).
//! - The Logitech setup put back on a Hub on the Logitech firmware that still answers SSH (one
//!   that went back with the above, or was opened for the install): `hng_core::hub::restore_stock`.
//!   A Hub reset to its factory state needs the root over USB first: `hng hub restore-stock`.
//!
//! The simulated Hub (`HNG_SIMULATE=1`) runs every phase, for trying the screens.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hng_core::hub::backup;
use hng_core::hub::bt_firmware::{self, Bluetooth};
use hng_core::hub::config_backup;
use hng_core::hub::deploy::{self, StockSetup};
use hng_core::hub::readiness::{self, Snapshot};
use hng_core::hub::reset_auth::{self, ResetAction, ResetAuthError};
use hng_core::hub::restore_stock;
use hng_core::hub::rollback::{self, RollbackError};
use hng_core::hub::setup_restore::{self, RestoreError};
use hng_core::hub::system::{self, Installed, Mode, SystemError};
use hng_core::hub::unit_id::UnitId;
use hng_core::hub_ssh::{self as ssh, Remote};

use crate::detect::Backend;
use crate::install::{self, Phase, Ran, Stop};

/// What to do to the Hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Update,
    /// Put the setup in this backup back; `network`: its network settings too.
    RestoreSetup {
        backup: PathBuf,
        network: bool,
    },
    /// Write back the partitions the switch saved in this folder.
    Rollback {
        backup: PathBuf,
    },
    /// Put a stock backup back on a Hub on the Logitech firmware that answers SSH.
    RestoreStock {
        backup: PathBuf,
    },
    /// Reset or turn off web UI sign-in over SSH (`hub_user.sh`).
    ResetLogin {
        action: ResetAction,
    },
    /// Put the radio's missing settings files back from this backup of the Logitech system:
    /// its folder, or its `root.bin`.
    Bluetooth {
        backup: PathBuf,
    },
}

pub const UPDATE: [Phase; 5] = [
    Phase::Reach,
    Phase::SetupBackup,
    Phase::SystemUpdate,
    Phase::Update,
    Phase::Check,
];
pub const RESTORE: [Phase; 3] = [Phase::Reach, Phase::Restore, Phase::Check];
pub const ROLLBACK: [Phase; 2] = [Phase::Reach, Phase::Rollback];
pub const STOCK: [Phase; 2] = [Phase::Reach, Phase::StockRestore];
pub const RESET_LOGIN: [Phase; 2] = [Phase::Reach, Phase::ResetLogin];
pub const BLUETOOTH: [Phase; 2] = [Phase::Reach, Phase::Bluetooth];

impl Job {
    pub fn phases(&self) -> &'static [Phase] {
        match self {
            Self::Update => &UPDATE,
            Self::RestoreSetup { .. } => &RESTORE,
            Self::Rollback { .. } => &ROLLBACK,
            Self::RestoreStock { .. } => &STOCK,
            Self::ResetLogin { .. } => &RESET_LOGIN,
            Self::Bluetooth { .. } => &BLUETOOTH,
        }
    }
}

/// The Hub and the job.
#[derive(Debug, Clone)]
pub struct Target {
    pub online: Option<Online>,
    #[cfg(desktop_owner)]
    pub(crate) access: Option<install::SshSetup>,
    pub unit: Option<UnitId>,
    pub address: String,
    pub job: Job,
}

/// A Hub on the network, as the app found it before the work.
#[derive(Debug, Clone)]
pub struct HubInfo {
    pub(crate) bridge_ready: bool,
    /// A complete signed release can match the Hub even when there's no upgrade route.
    pub(crate) stable_version: Option<String>,
    pub online: Option<Online>,
    #[cfg(desktop_owner)]
    pub(crate) access: Option<install::SshSetup>,
    pub unit: Option<UnitId>,
    pub address: String,
    /// Its Wi-Fi MAC as 12 hex digits (the setup backups' names), else its address.
    pub tag: String,
    pub mode: Mode,
    pub platform: String,
    /// `uname -r`.
    pub kernel: String,
    /// Harmony-NG's version; `None` when it is not installed.
    pub version: Option<String>,
    /// Its memory, storage, services and radios, when it runs the 6.18 system.
    pub health: Option<Snapshot>,
    /// Why this release does not fit on it now.
    pub no_room: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Online {
    pub release: hng_core::release::stable::Stable,
    pub bridge: bool,
    pc: std::sync::Arc<std::sync::OnceLock<hng_core::release::stable::HubFiles>>,
    backup: std::sync::Arc<std::sync::OnceLock<hng_core::hub::update_plugins::Saved>>,
    from: String,
}

fn upgrade_route(platform: &str, current: &str, latest: &str, bridge_ready: bool) -> Option<bool> {
    use hng_core::hub::plugins::compare_versions;
    let current = harmony_ng_4(current)?;
    let latest = harmony_ng_4(latest)?;
    if !compare_versions(latest, current).is_gt()
        || !compare_versions(latest, install::preview_version()).is_gt()
    {
        return None;
    }
    match platform {
        "v4" if !compare_versions(current, install::preview_version()).is_gt() => {
            Some(current != install::preview_version() || !bridge_ready)
        }
        // Later v4 releases already contain the platform transition verifier.
        "v4" if matches!(current, "4.0.6" | "4.0.7") => Some(false),
        "v4-time64" => Some(false),
        _ => None,
    }
}

impl HubInfo {
    pub fn check_stable(&mut self) -> Result<(), Stop> {
        use hng_core::release::stable::{Failure, Stable};
        self.stable_version = None;
        self.online = None;
        let Some(from) = self.version.as_deref() else {
            return Ok(());
        };
        if self.mode != Mode::Current || self.unit.is_none() {
            return Ok(());
        }
        let release = match Stable::latest() {
            Ok(release) => release,
            Err(Failure::Offline) if usb_address(&self.address) => return Err(Stop::new(
                "Connect this computer to the internet",
                "Setup needs to verify the latest signed release. The Hub can stay offline.")),
            Err(Failure::Offline) => return Ok(()),
            Err(Failure::Invalid) => return Err(Stop::new(
                "Stable firmware could not be verified",
                "Check the release signature and platform before trying again. No changes were made.",
            )),
        };
        if release.hub_ready() {
            self.stable_version = Some(release.version().to_owned());
        }
        if let Some(bridge) =
            upgrade_route(&self.platform, from, release.version(), self.bridge_ready)
        {
            if !release.hub_ready() {
                return Err(Stop::new(
                    "Incomplete Hub release",
                    "The signed manifest is missing required Hub files.",
                ));
            }
            self.online = Some(Online {
                release,
                bridge,
                pc: Default::default(),
                backup: Default::default(),
                from: from.to_owned(),
            });
        }
        Ok(())
    }

    /// Compare the reported version only. A matching number does not attest to installed files.
    pub(crate) fn matches_stable(&self) -> bool {
        let (Some(current), Some(latest)) = (&self.version, &self.stable_version) else {
            return false;
        };
        self.mode == Mode::Current
            && self.unit.is_some()
            && self.platform == "v4-time64"
            && self.online.is_none()
            && current.strip_prefix('v').unwrap_or(current) == latest
    }

    pub fn destination(&self) -> &str {
        self.online
            .as_ref()
            .map_or(install::preview_version(), |o| o.release.version())
    }

    /// Refuse unknown or incompatible installs before a system image can be written.
    /// Equal versions are intentional: upstream and the fork can have the same number.
    pub fn upgrade_issue(&self, backend: Backend, release: Option<&str>) -> Option<&'static str> {
        if self.mode != Mode::Current {
            return Some("Use an existing Harmony-NG Hub with the current partition layout.");
        }
        if backend != Backend::Simulated && self.unit.is_none() {
            return Some(
                "Setup couldn't identify this Hub. Check the owner key and select it again.",
            );
        }
        if release != Some(install::preview_version()) {
            return Some("This download is incomplete or mixed with another release. Extract a fresh copy of Setup.");
        }
        let Some(current) = self.version.as_deref() else {
            return Some(if self.mode == Mode::Current {
                "This Hub is already on Linux 6.18 and waiting to finish installation. Go back, choose Other connections → Pro 2400 over LAN, and enter this address to finish setup."
            } else {
                "Setup couldn't read the installed Harmony-NG version. Check this Hub before upgrading."
            });
        };
        let Some(base) = harmony_ng_4(current) else {
            return Some(
                "This upgrade supports Harmony-NG 4.x on v4 Hubs. Keep your current installation.",
            );
        };
        if let Some(online) = &self.online {
            if online.from != current
                || upgrade_route(
                    &self.platform,
                    current,
                    online.release.version(),
                    self.bridge_ready,
                ) != Some(online.bridge)
            {
                return Some("The Hub changed after review. Check it again before updating.");
            }
            return None;
        }
        // Before the platform: a Hub moved to the Linux 6.18 system ("v4-time64", 4.0.8 and
        // later) is newer than an older Setup's bundle, and that, not the platform, is the news.
        if hng_core::hub::plugins::compare_versions(base, install::preview_version()).is_gt() {
            return Some(NEWER_THAN_BUNDLE);
        }
        if self.platform == "v4-time64" {
            return Some("This Hub runs the Linux 6.18 system, and the release in this Setup is for the older system. Update it from the Hub's web page: Settings, Hub, Software update.");
        }
        if self.platform != "v4" {
            return Some("This package requires the v4 platform. Setup couldn't confirm a match. Keep your current firmware.");
        }
        None
    }

    /// Bluetooth cannot start: the radio's settings files are not all on the Hub.
    pub fn bluetooth_files_missing(&self) -> bool {
        self.mode == Mode::Current
            && self.runs_harmony_ng()
            && self
                .health
                .as_ref()
                .is_some_and(|h| !h.bluetooth_files_missing.is_empty())
    }

    pub fn runs_harmony_ng(&self) -> bool {
        self.version.is_some()
    }

    /// The kernel as shown: "6.18.65".
    pub fn kernel_shown(&self) -> String {
        self.kernel
            .split('-')
            .next()
            .unwrap_or(&self.kernel)
            .to_owned()
    }
}

/// A backup to choose: its file or folder, and its date as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupChoice {
    pub path: PathBuf,
    pub label: String,
}

/// An example Hub exactly one patch ahead of this build, including test bundles.
pub fn newer_preview_version() -> Option<String> {
    let (prefix, patch) = install::preview_version().rsplit_once('.')?;
    let next = patch.parse::<u32>().ok()?.checked_add(1)?;
    Some(format!("{prefix}.{next}"))
}

/// The release this app installs: its Harmony-NG version.
pub fn release_version(backend: Backend) -> Option<String> {
    if backend == Backend::Simulated {
        return Some(install::preview_version().to_owned());
    }
    let folder = backup::harmony_folder()?;
    deploy::Payload::in_folder(&folder).version()
}

fn compatible_markers(markers: &str) -> bool {
    markers.split_whitespace().eq(["v4", "v4"])
}

/// The platform both markers name (the root file system's and the programs'), when they agree
/// on one Setup knows: "v4" or "v4-time64" (the Linux 6.18 system). Else "unknown".
fn platform_of(markers: &str) -> &'static str {
    if compatible_markers(markers) {
        "v4"
    } else if markers.split_whitespace().eq(["v4-time64", "v4-time64"]) {
        "v4-time64"
    } else {
        "unknown"
    }
}

/// Shown when the Hub runs a newer Harmony-NG than the release this Setup carries.
pub const NEWER_THAN_BUNDLE: &str = "Your Hub is newer than the files included with Setup. Setup will keep your installed version. Check your internet connection and try again to check for a newer release.";

/// "4.1.2" from "v4.1.2-rc1+abc", when it is a Harmony-NG 4.x.y version.
fn harmony_ng_4(version: &str) -> Option<&str> {
    let base = version
        .trim_start_matches('v')
        .split(['-', '+'])
        .next()
        .unwrap_or_default();
    let parts: Vec<_> = base.split('.').collect();
    (parts.len() == 3 && parts[0] == "4" && parts.iter().all(|part| part.parse::<u32>().is_ok()))
        .then_some(base)
}

/// Looks at the Hub over SSH: what it runs. Blocking.
///
/// `chosen` (full builds): an owner key picked in Setup, tried first; whichever key the Hub
/// takes is remembered for it.
pub fn look(
    backend: Backend,
    address: &str,
    #[cfg(desktop_owner)] access: Option<install::SshSetup>,
    #[cfg(not(desktop_owner))] chosen: Option<PathBuf>,
) -> Result<HubInfo, Stop> {
    if backend == Backend::Simulated {
        std::thread::sleep(Duration::from_millis(800));
        return Ok(HubInfo {
            bridge_ready: false,
            stable_version: None,
            online: None,
            #[cfg(desktop_owner)]
            access: None,
            unit: None,
            address: address.to_owned(),
            tag: "001122aabbcc".to_owned(),
            mode: Mode::Current,
            platform: "v4".into(),
            kernel: "6.18.65-harmony".to_owned(),
            version: Some("4.0.0".to_owned()),
            health: Some(simulated_health("4.0.0", false)),
            no_room: None,
        });
    }
    #[cfg(desktop_owner)]
    let (mut session, setup) = connect_selected(address, access.as_ref())?;
    #[cfg(not(desktop_owner))]
    let (mut session, setup) = connect_for(address, None, chosen.as_deref())?;
    let run = |session: &mut ssh::Session, command: &str| {
        session
            .exec(command, b"", Duration::from_secs(30))
            .map(|o| o.stdout_text().trim().to_owned())
            .map_err(|e| install::ssh_stop(&e))
    };
    let kernel = run(&mut session, "uname -r")?;
    let mtd = run(&mut session, "cat /proc/mtd")?;
    let mode = system::detect_mode(&kernel, &mtd).map_err(|e| {
        Stop::new(
            "The Hub runs a system this app does not know",
            format!("{e}."),
        )
    })?;
    let version = run(
        &mut session,
        "[ -x /data/harmony/init.sh ] && cat /data/harmony/VERSION 2>/dev/null; true",
    )?;
    let version = (!version.is_empty()).then_some(version);
    let platform = if mode == Mode::Current {
        // init.sh defines *absent* platform markers as legacy v4. Never
        // treat an unreadable or contradictory marker as an absent one.
        let markers=run(&mut session, "for p in /rom/etc/harmony/platform /data/harmony/platform; do if [ -e \"$p\" ]; then cat \"$p\" || exit 1; else echo v4; fi; echo; done")?;
        platform_of(&markers).into()
    } else {
        String::new()
    };
    let tag = config_backup::hub_tag(&mut session)
        .map_err(|e| Stop::new("The Hub did not answer", format!("{e}.")))?;
    // For the screen: the update itself reads them again and stops on an error.
    let health = (mode == Mode::Current)
        .then(|| Snapshot::read(&mut session).ok())
        .flatten();
    let no_room = health
        .as_ref()
        .and_then(|health| no_room(&mut session, health).ok().flatten());
    let unit = UnitId::from_session(&mut session).map_err(|e| install::ssh_stop(&e))?;
    #[cfg(not(desktop_owner))]
    if let Some(unit) = unit {
        install::remember_key(&hng_core::owner_key::Device::hub(unit), &setup.key);
    }
    let bridge_ready = platform == "v4"
        && version.as_deref().map(|v| v.trim_start_matches('v'))
            == Some(install::preview_version())
        && check_bridge(&mut session)?;
    Ok(HubInfo {
        bridge_ready,
        stable_version: None,
        online: None,
        #[cfg(desktop_owner)]
        access: Some(setup),
        unit,
        address: address.to_owned(),
        tag,
        mode,
        platform,
        kernel,
        version,
        health,
        no_room,
    })
}

/// A 32 MB Hub as the simulation shows it.
pub(crate) fn simulated_health(version: &str, bluetooth: bool) -> Snapshot {
    let space = |total_kb, free_kb| readiness::Space { total_kb, free_kb };
    Snapshot {
        version: Some(version.to_owned()),
        mem_total_kb: Some(27_476),
        mem_available_kb: Some(11_316),
        swap_total_kb: Some(6_868),
        swap_free_kb: Some(6_100),
        space: [
            ("/tmp".to_owned(), space(13_736, 13_500)),
            ("/data".to_owned(), space(22_528, 3_276)),
            ("/cache".to_owned(), space(22_528, 3_276)),
        ]
        .into(),
        services: ["hub_daemon", "hub_rf"]
            .into_iter()
            .chain(bluetooth.then_some("hub_btstack"))
            .map(str::to_owned)
            .collect(),
        hci0: bluetooth,
        ..Snapshot::default()
    }
}

/// Whether this release fits on the Hub as it is now. Only reads.
fn no_room(session: &mut dyn Remote, health: &Snapshot) -> Result<Option<String>, Stop> {
    let Some(folder) = backup::harmony_folder() else {
        return Ok(None);
    };
    match readiness::room(session, &deploy::Payload::in_folder(&folder), health) {
        Ok(_) => Ok(None),
        Err(readiness::RoomError::Blocked(why)) => Ok(Some(format!("{why}."))),
        Err(readiness::RoomError::Ssh(e)) => Err(install::ssh_stop(&e)),
        Err(error @ readiness::RoomError::Local { .. }) => {
            Err(install::files_stop(error.to_string()))
        }
    }
}

fn room_stop(why: String) -> Stop {
    Stop::new(
        "The Hub isn’t ready for this update",
        format!("{why} Nothing on the Hub was changed."),
    )
}

fn backup_path(_folder: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        crate::linux::backup_path()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Some(_folder.join(backup::BACKUP_DIR))
    }
}

pub(crate) fn writable_backups(folder: &Path) -> Result<PathBuf, Stop> {
    let dir = backup_path(folder).ok_or_else(|| {
        Stop::new(
            "No private backup folder",
            "Set HOME or XDG_STATE_HOME to an absolute path.",
        )
    })?;
    #[cfg(target_os = "linux")]
    crate::linux::private_directory(&dir).map_err(|error| {
        Stop::new(
            "Cannot save backups",
            format!("{} · {error}", dir.display()),
        )
    })?;
    Ok(dir)
}

/// This Hub's setup backups in the backups folder, newest first.
pub fn setup_backups(backend: Backend, info: &HubInfo) -> Vec<BackupChoice> {
    if backend == Backend::Simulated {
        return ["20261211_085417", "20261210_200831", "20261203_191502"]
            .iter()
            .map(|d| BackupChoice {
                path: PathBuf::from(format!("backups/hub_backup_{}_{d}.tar", info.tag)),
                label: date_label(d),
            })
            .collect();
    }
    let Some(backups) = backup::harmony_folder().and_then(|dir| backup_path(&dir)) else {
        return Vec::new();
    };
    setup_restore::setup_backups(&backups, Some(&info.tag))
        .into_iter()
        .map(|path| {
            let name = file_name(&path);
            let date = name
                .trim_end_matches(".tar")
                .rsplitn(3, '_')
                .take(2)
                .collect::<Vec<_>>();
            let label = match date.as_slice() {
                [time, day] => date_label(&format!("{day}_{time}")),
                _ => name.clone(),
            };
            BackupChoice { path, label }
        })
        .collect()
}

/// The partitions the switch saved for this Hub, newest first: what going back to the
/// Logitech firmware writes.
pub fn switch_backups(backend: Backend, info: &HubInfo) -> Vec<BackupChoice> {
    if backend == Backend::Simulated {
        return vec![BackupChoice {
            path: PathBuf::from(format!("backups/{}-20261210-194844", info.address)),
            label: date_label("20261210_194844"),
        }];
    }
    let Some(backups) = backup::harmony_folder().and_then(|dir| backup_path(&dir)) else {
        return Vec::new();
    };
    let Some(unit) = info.unit else {
        return Vec::new();
    };
    rollback::unit_backups(&backups, unit)
        .into_iter()
        .map(|b| BackupChoice {
            label: date_label(&b.date.replace('-', "_")),
            path: b.dir,
        })
        .collect()
}

/// The saved systems of this Hub that have the Bluetooth settings files, newest first; only
/// looked for when the Hub misses one.
pub fn bluetooth_backups(backend: Backend, info: &HubInfo) -> Vec<BackupChoice> {
    if backend == Backend::Simulated {
        return switch_backups(backend, info);
    }
    let backups = backup::harmony_folder().and_then(|dir| backup_path(&dir));
    let (true, Some(backups), Some(unit)) = (info.bluetooth_files_missing(), backups, info.unit)
    else {
        return Vec::new();
    };
    bt_firmware::backups_with_files(&backups, unit)
        .into_iter()
        .map(|b| BackupChoice {
            label: date_label(&b.date.replace('-', "_")),
            path: b.dir,
        })
        .collect()
}

/// A `root.bin` the owner chose, such as one of the command line install, checked.
#[cfg(not(target_os = "android"))]
pub fn chosen_bluetooth_backup(path: PathBuf) -> Result<BackupChoice, String> {
    bt_firmware::read_backup(&path, &system::STOCK_FIRMWARE).map_err(|e| format!("{e}."))?;
    // Its folder has the Hub's address and the date in its name.
    let label = path.parent().map_or_else(|| file_name(&path), file_name);
    Ok(BackupChoice { path, label })
}

/// The stock backups for this Hub (the newest first, then the first one), on a Hub on the
/// Logitech firmware.
pub fn stock_backups(backend: Backend, info: &HubInfo) -> Vec<BackupChoice> {
    if backend == Backend::Simulated {
        return vec![BackupChoice {
            path: PathBuf::from("backups/stock_hub_backup_latest.tar"),
            label: "The newest stock backup, 10 Dec 2026".to_owned(),
        }];
    }
    let Some(backups) = backup::harmony_folder().and_then(|dir| backup_path(&dir)) else {
        return Vec::new();
    };
    // Global latest/golden archives have no proof of ownership on a multi-Hub PC.
    let Some(unit) = info.unit else {
        return Vec::new();
    };
    let dir = unit.backup_dir(&backups);
    let mut choices: Vec<_> = restore_stock::find_stock_backups(&dir, Some(&info.tag))
        .into_iter()
        .filter(|b| b.kind != restore_stock::BackupKind::Rolling)
        .map(|b| {
            let day = day_label(b.modified);
            let label = match b.kind {
                restore_stock::BackupKind::Latest => format!("The newest stock backup, {day}"),
                restore_stock::BackupKind::Golden => format!("The first backup, {day}"),
                _ => format!("Stock backup, {day}"),
            };
            BackupChoice {
                path: b.path,
                label,
            }
        })
        .collect();
    if let Ok(root) = crate::stock_backup::private_root() {
        let mut exports = verified_exports(&root, unit);
        exports.append(&mut choices);
        return exports;
    }
    choices
}

fn verified_exports(root: &Path, unit: UnitId) -> Vec<BackupChoice> {
    let dir = unit.backup_dir(root);
    if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return vec![];
    }
    restore_stock::find_stock_backups(&dir, None)
        .into_iter()
        .filter(|b| {
            b.kind == restore_stock::BackupKind::Dated
                && hng_core::hub::stock_export::verify_export(&b.path, unit).is_ok()
        })
        .map(|b| BackupChoice {
            label: format!(
                "Verified settings · {} · {} KiB",
                day_label(b.modified),
                b.bytes.div_ceil(1024)
            ),
            path: b.path,
        })
        .collect()
}

/// Seconds since 1970 (UTC) as "10 Dec 2026".
fn day_label(secs: u64) -> String {
    // the civil date of a day count (Howard Hinnant's days_from_civil, reversed)
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let label = date_label(&format!("{year:04}{month:02}{day:02}_000000"));
    label.split(',').next().unwrap_or(&label).to_owned()
}

/// `YYYYmmdd_HHMMSS` (UTC) as "10 Dec 2026, 19:48 UTC".
pub fn date_label(stamp: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let digits: String = stamp.chars().filter(char::is_ascii_digit).collect();
    if digits.len() != 14 {
        return stamp.to_owned();
    }
    let month: usize = digits[4..6].parse().unwrap_or(0);
    let Some(name) = month.checked_sub(1).and_then(|m| MONTHS.get(m)) else {
        return stamp.to_owned();
    };
    let day: u32 = digits[6..8].parse().unwrap_or(0);
    format!(
        "{day} {name} {}, {}:{} UTC",
        &digits[..4],
        &digits[8..10],
        &digits[10..12]
    )
}

/// Runs one phase; blocking, so it runs off the UI thread.
pub fn run(
    backend: Backend,
    phase: Phase,
    target: &Target,
    progress: &mut dyn FnMut(String),
) -> Result<Ran, Stop> {
    if cfg!(feature = "existing-hub") && (target.job != Job::Update || !UPDATE.contains(&phase)) {
        return Err(Stop::new(
            "Updates only",
            "Use Review update to back up and update an existing Harmony-NG Hub.",
        ));
    }
    if backend == Backend::Simulated {
        return simulated(phase, target, progress);
    }
    if target.job == Job::Update
        && matches!(phase, Phase::Reach | Phase::SystemUpdate | Phase::Update)
    {
        install::verify_update_bundle()?;
    }
    match phase {
        Phase::Reach => {
            let reached = reach(target)?;
            if usb_address(&target.address) {
                if let Some(o) = target.online.as_ref().filter(|o| o.pc.get().is_none()) {
                    progress(format!(
                        "downloading and verifying {} on this computer",
                        o.release.version()
                    ));
                    let files=o.release.hub_files(true).map_err(|_| Stop::new(
                        "Could not verify the USB update","Check this computer's internet connection and try again. Nothing was written."))?;
                    let _ = o.pc.set(files);
                }
            }
            Ok(reached)
        }
        Phase::SetupBackup => back_up_setup(target, progress),
        Phase::SystemUpdate if target.online.as_ref().is_some_and(|o| !o.bridge) => {
            Ok(Ran::done("The signed updater will check the system images"))
        }
        Phase::SystemUpdate => update_system(target, progress),
        Phase::Update if target.online.is_some() => update_online(target, progress),
        Phase::Update => update_harmony(target, progress),
        Phase::Check => {
            let mut checked = if let Some(online) = &target.online {
                let version = online.release.version();
                progress(format!("waiting for signed {version} and the Hub services"));
                let checked = wait_verified(target, version)?;
                let (mut session, setup) = target.connect()?;
                if Some(recovery_unit(&mut session)?) != target.unit {
                    return Err(install::identity_stop());
                }
                if usb_address(&target.address) {
                    progress("checking the Hub's icons after restart".into());
                    usb_icons(target, &setup.folder)?.restore(&mut session).map_err(|_| {
                        Stop::new(
                            "Hub updated, icon recovery needs attention",
                            "Keep this Setup folder and reconnect the same Hub. Check again to finish restoring its icons.",
                        )
                    })?;
                }
                progress("checking plugin programs after restart".into());
                online.backup.get().ok_or_else(install::identity_stop)?
                    .finish(&mut session)
                    .map_err(|_|Stop::new("Hub updated, plugin recovery needs attention",
                        "Keep this Setup folder. Check the Hub's plugins and use Check again. Do not uninstall plugins or erase their pairings."))?;
                checked
            } else {
                install::check_at(&target.address, target.job == Job::Update)?
            };
            if target.job == Job::Update {
                if target.online.is_none() {
                    verify_fork(target)?;
                }
                // A radio that does not start is said, and does not undo a verified update.
                if let Ok(health) = target.connect().and_then(|(mut session, _)| {
                    Snapshot::read(&mut session).map_err(|e| install::ssh_stop(&e))
                }) {
                    checked.summary = with_radios(&checked.summary, &health);
                }
            }
            Ok(checked)
        }
        Phase::Restore => restore_setup(target, progress),
        Phase::Rollback => roll_back(target, progress),
        Phase::StockRestore => restore_stock(target, progress),
        Phase::ResetLogin => reset_login(target, progress),
        Phase::Bluetooth => restore_bluetooth(target, progress),
        other => Err(Stop::new(
            "This step is not part of the update or the recovery",
            format!("\"{}\" belongs to the install.", other.title()),
        )),
    }
}

fn with_radios(summary: &str, health: &Snapshot) -> String {
    let remotes = if health.running("hub_rf") {
        "remote radio running"
    } else {
        "remote radio not running yet"
    };
    format!(
        "{summary}, {remotes}, Bluetooth: {}",
        health.bluetooth().to_lowercase()
    )
}

#[cfg(desktop_owner)]
fn connect_selected(
    address: &str,
    selected: Option<&install::SshSetup>,
) -> Result<(ssh::Session, install::SshSetup), Stop> {
    let access = selected.ok_or_else(install::identity_stop)?;
    let host = install::host_at(address)?;
    let session = access
        .connect_existing(&host)
        .map_err(|e| install::ssh_stop(&e))?;
    Ok((session, access.clone()))
}

impl Target {
    fn connect(&self) -> Result<(ssh::Session, install::SshSetup), Stop> {
        #[cfg(desktop_owner)]
        return connect_selected(&self.address, self.access.as_ref());
        #[cfg(not(desktop_owner))]
        connect_for(&self.address, self.unit, None)
    }
}

pub(crate) fn connect(address: &str) -> Result<(ssh::Session, install::SshSetup), Stop> {
    #[cfg(desktop_owner)]
    {
        let host = install::host_at(address)?;
        let setup = install::ssh_setup()?;
        let session = setup
            .connect_existing(&host)
            .map_err(|e| install::ssh_stop(&e))?;
        Ok((session, setup))
    }
    #[cfg(not(desktop_owner))]
    connect_for(address, None, None)
}

/// [`connect`] to the Hub `unit` (when known), with `chosen` tried first. The setup returned
/// names the key the Hub took, so reconnections (after a restart) go straight to it.
#[cfg(not(desktop_owner))]
pub(crate) fn connect_for(
    address: &str,
    unit: Option<UnitId>,
    chosen: Option<&Path>,
) -> Result<(ssh::Session, install::SshSetup), Stop> {
    let host = install::host_at(address)?;
    let mut setup = install::ssh_setup_for(unit, chosen)?;
    let (session, key) = setup
        .connect_any(&host)
        .map_err(|e| install::ssh_stop(&e))?;
    if key != setup.key {
        setup.others.retain(|k| *k != key);
        setup
            .others
            .insert(0, std::mem::replace(&mut setup.key, key));
    }
    Ok((session, setup))
}

// A matching version alone cannot establish the publisher or the updater's trust key.
const BRIDGE_FILES: [&str; 5] = [
    "bin/hub_daemon",
    "bin/hub_rf",
    "bin/hub_util",
    "bin/hub_fetch",
    "scripts/update.sh",
];

fn bridge_matches(report: &str) -> bool {
    let Ok(pins) = serde_json::from_str::<serde_json::Value>(install::bundle_manifest()) else {
        return false;
    };
    let mut rows = report.lines();
    BRIDGE_FILES.iter().all(|&name| {
        let Some(pin) = pins[name].as_str() else {
            return false;
        };
        let path = format!(
            "/data/harmony/{}",
            name.strip_prefix("scripts/").unwrap_or(name)
        );
        rows.next()
            .is_some_and(|line| line.split_whitespace().eq([pin, path.as_str()]))
    }) && rows.next().is_none()
}

fn check_bridge(session: &mut dyn Remote) -> Result<bool, Stop> {
    let report = session
        .exec(
            "sha256sum /data/harmony/bin/hub_daemon /data/harmony/bin/hub_rf \
         /data/harmony/bin/hub_util /data/harmony/bin/hub_fetch /data/harmony/update.sh",
            b"",
            Duration::from_secs(30),
        )
        .map_err(|e| install::ssh_stop(&e))?;
    Ok(report.success() && bridge_matches(&report.stdout_text()))
}

/// A version string alone cannot distinguish a fork from an upstream release.
fn fork_files_match(report: &str, online: Option<&Online>) -> bool {
    let Ok(pins) = serde_json::from_str::<serde_json::Value>(install::bundle_manifest()) else {
        return false;
    };
    let mut rows = report.lines();
    for name in ["hub_daemon", "hub_rf"] {
        let expected = match online {
            Some(o) => o.release.digest(&format!("bin/mips/{name}")),
            None => pins[format!("bin/{name}")].as_str(),
        };
        let Some(pin) = expected else {
            return false;
        };
        let Some(line) = rows.next() else {
            return false;
        };
        let mut fields = line.split_whitespace();
        if fields.next() != Some(pin)
            || fields.next() != Some(format!("/data/harmony/bin/{name}").as_str())
            || fields.next().is_some()
        {
            return false;
        }
    }
    rows.next().is_none()
}

pub(crate) fn verify_fork(target: &Target) -> Result<(), Stop> {
    verified_session(target).map(drop)
}

pub(crate) fn verified_session(target: &Target) -> Result<ssh::Session, Stop> {
    let (mut session, _) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let report = session
        .exec(
            "sha256sum /data/harmony/bin/hub_daemon /data/harmony/bin/hub_rf",
            b"",
            Duration::from_secs(30),
        )
        .map_err(|e| install::ssh_stop(&e))?;
    if !report.success() || !fork_files_match(&report.stdout_text(), target.online.as_ref()) {
        return Err(Stop::new("Couldn’t verify the avias8 release",
            "The Hub answered, but Setup couldn’t confirm both Hub and radio files. Your local backup is preserved."));
    }
    Ok(session)
}

/// The Hub answers SSH and runs what the job needs: the 6.18 system (and Harmony-NG for the
/// setup restore).
fn reach(target: &Target) -> Result<Ran, Stop> {
    let mut info = look(
        Backend::Usb,
        &target.address,
        #[cfg(desktop_owner)]
        target.access.clone(),
        #[cfg(not(desktop_owner))]
        None,
    )?;
    info.online = target.online.clone();
    if info.unit.is_none() || info.unit != target.unit {
        return Err(install::identity_stop());
    }
    if target.job == Job::Update {
        if let Some(reason) =
            info.upgrade_issue(Backend::Usb, release_version(Backend::Usb).as_deref())
        {
            return Err(Stop::new("This Hub cannot use this upgrade", reason));
        }
        if let Some(why) = info.no_room {
            return Err(room_stop(why));
        }
        if info.health.is_none() {
            return Err(Stop::new(
                "The Hub’s memory and storage couldn’t be read",
                "Nothing was changed. Check the Hub’s connection and try again.",
            ));
        }
    }
    if matches!(target.job, Job::RestoreStock { .. }) {
        return match info.mode {
            Mode::Stock => Ok(Ran::done(format!(
                "Logitech firmware at {}",
                target.address
            ))),
            _ => Err(Stop::new(
                "The Hub runs Harmony-NG's system",
                "A Logitech setup goes back on the Logitech firmware: go back to it first.",
            )),
        };
    }
    if info.mode != Mode::Current {
        return Err(Stop::new(
            "The Hub does not run Harmony-NG's system",
            match info.mode {
                Mode::Stock => "It runs the Logitech firmware: install Harmony-NG on it instead.",
                _ => {
                    "It runs the 6.18 system on its old flash layout: update it with \
                     `hng hub system` first."
                }
            },
        ));
    }
    if matches!(
        target.job,
        Job::RestoreSetup { .. } | Job::ResetLogin { .. } | Job::Bluetooth { .. }
    ) && !info.runs_harmony_ng()
    {
        return Err(Stop::new(
            "Harmony-NG is not installed on the Hub",
            "This recovery needs a Hub that runs Harmony-NG.",
        ));
    }
    Ok(Ran::done(match &info.version {
        Some(v) => format!("Harmony-NG {v} at {}", target.address),
        None => format!("Linux {} at {}", info.kernel_shown(), target.address),
    }))
}

fn back_up_setup(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let (mut session, setup) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let dir = writable_backups(&setup.folder)?;
    if target.job == Job::Update {
        progress("saving the Hub's logs on this computer".to_owned());
        // The restart can lose them. A Hub that cannot give them can still be updated.
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let _ = readiness::save_evidence(
            &mut session,
            &dir.join("private-logs"),
            &format!("hub-before-update-{seconds}.txt"),
        );
    }
    progress("copying to this computer".to_owned());
    let done = config_backup::back_up(
        &mut session,
        &config_backup::Request {
            dir,
            busybox: backup::find_stock_busybox(Some(&setup.folder)),
        },
        &mut |bytes| progress(format!("{} KB copied", bytes / 1024)),
    )
    .map_err(|e| {
        Stop::new(
            "The setup could not be backed up",
            format!("{e}. Nothing on the Hub was changed."),
        )
    })?;
    if let Some(online) = &target.online {
        let saved = hng_core::hub::update_plugins::Saved::new(&done.rolling).map_err(|_| {
            Stop::new(
                "Could not verify the backup",
                "Keep this folder and review the Hub again.",
            )
        })?;
        online.backup.set(saved).map_err(|_| {
            Stop::new(
                "Review this Hub again",
                "A backup already exists for this attempt.",
            )
        })?;
    }
    Ok(Ran::done(format!("{} KB saved", done.bytes.div_ceil(1024))))
}

/// The kernel and root file system: written where they differ from this release's, then the
/// restart and the wait for the Hub.
fn update_system(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let (mut session, setup) = target.connect()?;
    if usb_address(&target.address) && Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let images = system::Files::in_folder(&setup.folder)
        .load()
        .map_err(|e| install::system_stop(&e))?;
    let request = system::Request {
        backups: writable_backups(&setup.folder)?,
        ..system::Request::default()
    };
    let mut last = None;
    let mut words = |stage: system::Stage| {
        let words = system_words(stage);
        if last.as_ref() != Some(&words) {
            progress(words.clone());
            last = Some(words);
        }
    };
    let icons = hng_core::hub::update_icons::Reserve::new(
        target.unit.ok_or_else(install::identity_stop)?,
        &request.backups,
    );
    let installed = icons
        .update(&mut session, &images, &request, &mut words)
        .map_err(|e| update_stop(&e))?;
    let updated = match installed {
        Installed::Updated(updated) => updated,
        Installed::Switched(_) | Installed::Declined { .. } => {
            return Err(Stop::new(
                "The Hub is not on Harmony-NG's system",
                "Nothing was changed. Install Harmony-NG on it instead.",
            ));
        }
    };
    if !updated.restarts {
        return Ok(Ran::done("up to date, nothing written"));
    }
    drop(session);
    let host = install::host_at(&target.address)?;
    let (mut back, kernel) = system::wait_back(
        &mut || {
            setup
                .connect_existing(&host)
                .map(|s| Box::new(s) as Box<dyn Remote>)
        },
        &mut std::thread::sleep,
        &mut words,
    )
    .map_err(|e| update_stop(&e))?;
    let what = match (updated.kernel_written, updated.root_staged) {
        (true, true) => "kernel and system",
        (true, false) => "kernel",
        _ => "system",
    };
    if UnitId::from_session(back.as_mut()).map_err(|e| install::ssh_stop(&e))? != target.unit {
        return Err(install::identity_stop());
    }
    system::finish_update(back.as_mut(), &images, updated, &mut words);
    progress("checking and restoring saved icons".to_owned());
    icons.restore(back.as_mut()).map_err(|e| {
        Stop::new(
            "The Hub restarted. Check its icons",
            format!("{e}. Keep the backup folder and retry from this computer."),
        )
    })?;
    Ok(Ran::done(format!(
        "{what} written, Linux {}",
        kernel.split('-').next().unwrap_or(&kernel)
    )))
}

fn system_words(stage: system::Stage) -> String {
    match stage {
        system::Stage::Checking => "comparing with this release".to_owned(),
        system::Stage::BackingUp { part, .. } => format!("backing up its {part} partition"),
        system::Stage::MakingRoom => "stopping Harmony-NG".to_owned(),
        system::Stage::Sending { what, sent, total } => {
            format!("copying {what}, {}%", sent * 100 / total.max(1))
        }
        system::Stage::WritingKernel => "writing the kernel: keep the power on".to_owned(),
        system::Stage::Restarting => "the Hub restarts".to_owned(),
        system::Stage::WaitingForHub => "the Hub starts its new system, a few minutes".to_owned(),
    }
}

fn update_stop(error: &SystemError) -> Stop {
    match error {
        SystemError::Command { what, .. } if what == "preserving Hub icons" => Stop::new(
            "Check the saved icons",
            format!("{error}. Keep this Setup folder and try again."),
        ),
        SystemError::KernelNotWritten { .. } => Stop::new(
            "The new kernel was not written",
            format!("{error}. The Hub keeps its system and Harmony-NG runs again. Try again."),
        ),
        SystemError::NotBack | SystemError::BackWrong { .. } => Stop::new(
            "The Hub did not come back after the update",
            format!(
                "{error}. Give it a few minutes more, then press Try again: what was written \
                 is not written again."
            ),
        ),
        other => install::system_stop(other),
    }
}

fn accepts_check(bytes: &[u8], local: &str, expected: &str) -> bool {
    let Ok(report) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return false;
    };
    report["ok"] == true
        && report["update_available"] == true
        && report["ota_installable"] == true
        && report["channel"] == "stable"
        && report["local_version"]
            .as_str()
            .map(|v| v.trim_start_matches('v'))
            == Some(local.trim_start_matches('v'))
        && report["remote_version"] == expected
}

fn usb_icons(target: &Target, folder: &Path) -> Result<hng_core::hub::update_icons::Reserve, Stop> {
    Ok(hng_core::hub::update_icons::Reserve::new(
        target.unit.ok_or_else(install::identity_stop)?,
        &writable_backups(folder)?,
    ))
}

struct UsbCache {
    dir: String,
    icons: Option<String>,
}

/// Keep the platform crossing inside the Hub's signed updater. Never copy
/// time64 executables directly onto a running 32-bit-time system.
fn update_online(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let online = target.online.as_ref().ok_or_else(install::identity_stop)?;
    let version = online.release.version();
    let source = online.release.source();
    if online.backup.get().is_none() {
        return Err(Stop::new(
            "A verified backup is required",
            "Review this Hub again.",
        ));
    }
    let local = if online.bridge {
        progress(format!(
            "installing the required {} update first",
            install::preview_version()
        ));
        update_harmony(target, progress)?;
        let mut bridge = target.clone();
        bridge.online = None;
        verify_fork(&bridge)?;
        install::preview_version()
    } else {
        &online.from
    };
    let usb = usb_address(&target.address);
    progress(if usb {
        format!("sending signed {version} over USB")
    } else {
        format!("checking signed stable {version} from the Hub")
    });
    let (mut session, setup) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let cache = if usb {
        progress("saving the Hub's icons on this computer".into());
        let icons = usb_icons(target, &setup.folder)?
            .save_for_usb(&mut session)
            .map_err(|e| update_stop(&e))?;
        let dir = send_usb(
            &mut session,
            online.pc.get().ok_or_else(install::identity_stop)?,
            progress,
        )?;
        Some(UsbCache { dir, icons })
    } else {
        None
    };
    let result = apply_reviewed(
        &mut session,
        source,
        local,
        version,
        cache.as_ref(),
        progress,
    );
    if let Some(cache) = cache {
        let _ = session.exec(&format!("rm -rf '{}'", cache.dir), b"", Duration::from_secs(8));
    }
    result
}

pub(crate) fn usb_address(address: &str) -> bool {
    cfg!(desktop_owner) && address == "192.168.7.1"
}

fn cache_path(path: &str) -> bool {
    path.strip_prefix("/tmp/setup-files.")
        .is_some_and(|id| id.len() == 6 && id.bytes().all(|c| c.is_ascii_alphanumeric()))
}

fn send_usb(
    session: &mut dyn Remote,
    files: &hng_core::release::stable::HubFiles,
    progress: &mut dyn FnMut(String),
) -> Result<String, Stop> {
    let need = files
        .values()
        .map(|v| v.len().div_ceil(1024))
        .sum::<usize>()
        + 1024;
    let cmd = format!(
        r#"free=$(df -k /tmp | awk 'END {{print $4}}')
ram=$(awk '/^MemAvailable:/ {{print $2}}' /proc/meminfo)
[ "$free" -ge {need} ] && [ "$ram" -ge {} ] && mktemp -d /tmp/setup-files.XXXXXX"#,
        need + 4096
    );
    let result = session
        .exec(&cmd, b"", Duration::from_secs(15))
        .map_err(|e| install::ssh_stop(&e))?;
    let dir = result.stdout_text().trim().to_owned();
    if !result.success() || !cache_path(&dir) {
        return Err(Stop::new(
            "Not enough temporary memory on the Hub",
            "Restart the Hub and try again. Setup kept your backup.",
        ));
    }
    for (i, (name, data)) in files.iter().enumerate() {
        progress(format!(
            "verifying USB transfer {} of {}",
            i + 1,
            files.len()
        ));
        let hash = hng_core::remote::identity::sha256_hex(data);
        let cmd = format!(
            r#"cd '{dir}' && mkdir -p kernel6/pkg && cat > '{name}' && [ "$(sha256sum '{name}' | cut -d' ' -f1)" = "{hash}" ]"#
        );
        if !session
            .exec(&cmd, data, Duration::from_secs(120))
            .is_ok_and(|o| o.success())
        {
            let _ = session.exec(&format!("rm -rf '{dir}'"), b"", Duration::from_secs(8));
            return Err(Stop::new(
                "USB transfer interrupted",
                "Reconnect the same Hub and try again. Setup kept your backup.",
            ));
        }
    }
    Ok(dir)
}

fn apply_reviewed(
    session: &mut dyn Remote,
    source: &str,
    local: &str,
    version: &str,
    cache: Option<&UsbCache>,
    progress: &mut dyn FnMut(String),
) -> Result<Ran, Stop> {
    let check = run_updater(session, source, false, cache).map_err(|e| install::ssh_stop(&e))?;
    if !check.success() || !accepts_check(&check.stdout, local, version) {
        if cache.is_some() {
            return Err(Stop::new("The USB Hub did not confirm the update", format!("Expected {local} on the Stable channel and signed {version}. Your backup is preserved.")));
        }
        return Err(Stop::new(format!("The Hub could not confirm stable {version}"),
            format!("Check the Hub's internet access and Stable channel. The expected starting version is {local}. Your backup is preserved.")));
    }
    progress(format!(
        "installing signed {version} with temporary space for plugin programs"
    ));
    match run_updater(session, source, true, cache) {
        Ok(out) if out.success() => Ok(Ran::done(format!(
            "signed {version} sent, checking restart"
        ))),
        Ok(out) if out.status.is_some() => Err(apply_failure(&out.stdout_text())),
        // A restart can close the connection before SSH sends an exit status.
        Ok(_) | Err(ssh::SshError::Broken { .. } | ssh::SshError::Timeout { .. }) => {
            Ok(Ran::done("connection closed, checking installed files"))
        }
        Err(e) => Err(install::ssh_stop(&e)),
    }
}

// Older Hubs lack the low-space updater. Run Setup's copy from RAM for this
// operation only. The Hub still checks the signed manifest and every image.
const UPDATER: &[u8] = include_bytes!("../../../payload/scripts/update.sh");

fn run_updater(
    session: &mut dyn Remote,
    source: &str,
    apply: bool,
    cache: Option<&UsbCache>,
) -> Result<ssh::Output, ssh::SshError> {
    let hash = hng_core::remote::identity::sha256_hex(UPDATER);
    let action = if apply { "apply" } else { "check" };
    let transport = cache
        .map(|cache| {
            format!(
                "HNG_SETUP_CACHE='{}' HNG_SETUP_SOURCE='{source}' HNG_SETUP_ICONS='{}' ",
                cache.dir,
                cache.icons.as_deref().unwrap_or_default()
            )
        })
        .unwrap_or_default();
    let cmd = format!(
        r#"f=$(mktemp /tmp/setup-ota.XXXXXX) || exit 1
trap 'rm -f "$f"' EXIT
cat > "$f" && [ "$(sha256sum "$f" | cut -d' ' -f1)" = "{hash}" ] || exit 1
{transport}sh "$f" {action} '{source}' </dev/null"#
    );
    session.exec(
        &cmd,
        UPDATER,
        Duration::from_secs(if apply { 1200 } else { 120 }),
    )
}

fn apply_failure(output: &str) -> Stop {
    // A late generic summary hides the first failed operation. Only show
    // fixed text here since cp diagnostics can contain private paths.
    if output.lines().any(|s| s.starts_with("[-] WebUI bundle could not be copied")) {
        let why = if output.lines().any(|s| s.starts_with("[-] WebUI bundle could not be copied: no space")) {
            "The Hub ran out of space while copying the web interface."
        } else {
            "The Hub could not copy all the web interface files."
        };
        return Stop::new(
            "The Hub update is incomplete",
            format!("{why} Some files changed, but the version stayed the same. Keep the Hub powered and keep this Setup folder with your backup."),
        );
    }
    let reason = output
        .lines()
        .rev()
        .find(|s| s.starts_with("[-] ") && !s.contains("ended with exit code"));
    let detail = reason
        .and_then(|s| s.strip_prefix("[-] "))
        .unwrap_or("The Hub did not complete the update. Check its power and internet access.");
    // Leave private paths, URLs and lists of removable plugins out of the dialog.
    let detail = detail.split(" (largest").next().unwrap_or(detail);
    let detail = if detail.contains("://") {
        "The Hub could not retrieve the update."
    } else {
        detail
    };
    Stop::new(
        "The Hub stopped the update",
        format!(
            "{} Keep the Hub powered. Your backup is preserved.",
            detail.chars().take(280).collect::<String>()
        ),
    )
}

fn wait_verified(target: &Target, version: &str) -> Result<Ran, Stop> {
    let start = Instant::now();
    loop {
        let result = install::check_at(&target.address, false).and_then(|ran| {
            install::verify_version(
                ran.installed.as_ref().and_then(|i| i.version.as_deref()),
                version,
            )?;
            verify_fork(target)?;
            Ok(ran)
        });
        if result.is_ok() || start.elapsed() >= Duration::from_secs(300) {
            return result;
        }
        std::thread::sleep(Duration::from_secs(4));
    }
}

/// Harmony-NG brought to this release: only the files that differ.
fn update_harmony(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let (mut session, setup) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    // Again now: the system update or the Hub itself may have used memory or storage since.
    progress("checking memory and storage".to_owned());
    let health = Snapshot::read(&mut session).map_err(|e| install::ssh_stop(&e))?;
    if let Some(why) = no_room(&mut session, &health)? {
        return Err(room_stop(why));
    }
    let payload = deploy::Payload::in_folder(&setup.folder);
    let request = deploy::Request {
        // backed up by this update's first phase
        backups: None,
        stock_setup: StockSetup::Keep,
        // the Hub's system must be this release's now: the deploy checks it
        kernel_check: true,
        known_hosts: (!cfg!(desktop_owner)).then(|| setup.known_hosts.clone()),
    };
    let mut last = None;
    let mut words = |stage: deploy::Stage| {
        let words = match stage {
            deploy::Stage::Checking => "checking the Hub and the files".to_owned(),
            deploy::Stage::BackingUp { .. } => "backing up its setup".to_owned(),
            deploy::Stage::Stopping => "stopping its services".to_owned(),
            deploy::Stage::Sending { file, .. } => format!("copying {file}"),
            deploy::Stage::Restarting => "starting Harmony-NG".to_owned(),
        };
        if last.as_ref() != Some(&words) {
            progress(words.clone());
            last = Some(words);
        }
    };
    let done = deploy::deploy(
        &mut session,
        &payload,
        &request,
        &mut std::thread::sleep,
        &mut words,
    )
    .map_err(|e| install::deploy_stop(&e))?;
    let version = done
        .version
        .as_ref()
        .map_or_else(|| "Harmony-NG".to_owned(), |v| format!("Harmony-NG {v}"));
    Ok(Ran::done(match done.sent {
        0 => format!("{version}, nothing to copy"),
        1 => format!("{version}, 1 file copied"),
        n => format!("{version}, {n} files copied"),
    }))
}

fn restore_setup(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let Job::RestoreSetup {
        backup: path,
        network,
    } = &target.job
    else {
        return Err(Stop::new("No backup was chosen", "Go back and choose one."));
    };
    let (mut session, setup) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let request = setup_restore::Request {
        backup: path.clone(),
        dir: writable_backups(&setup.folder)?,
        busybox: backup::find_stock_busybox(Some(&setup.folder)),
        network: *network,
        other_hub: false,
    };
    let done = setup_restore::restore(
        &mut session,
        &request,
        &mut std::thread::sleep,
        &mut |stage| {
            progress(
                match stage {
                    setup_restore::Stage::Checking => "checking the backup",
                    setup_restore::Stage::BackingUp => "backing up the setup it has now",
                    setup_restore::Stage::Sending => "copying the setup to the Hub",
                    setup_restore::Stage::Restoring => "putting it back",
                    setup_restore::Stage::Starting => "starting Harmony-NG",
                }
                .to_owned(),
            )
        },
    )
    .map_err(|e| restore_stop(&e))?;
    Ok(Ran::done(format!("{} files put back", done.files.len())))
}

fn restore_stop(error: &RestoreError) -> Stop {
    match error {
        RestoreError::Ssh(ssh) => install::ssh_stop(ssh),
        RestoreError::Extract { .. } | RestoreError::NotBack { .. } => {
            Stop::new("The setup was not all put back", format!("{error}."))
        }
        _ => Stop::new("The setup could not be put back", format!("{error}.")),
    }
}

fn reset_login(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let Job::ResetLogin { action } = &target.job else {
        return Err(Stop::new(
            "No reset option was chosen",
            "Go back and choose how to reset sign-in.",
        ));
    };
    reset_auth::validate(action).map_err(|e| Stop::new("Check the new account", e.to_string()))?;
    progress("updating Hub sign-in over SSH".to_owned());
    let (mut session, _) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let report = reset_auth::reset_auth(&mut session, action).map_err(|e| match e {
        ResetAuthError::Ssh(ssh) => install::ssh_stop(&ssh),
        ResetAuthError::InvalidInput(msg) => Stop::new("Check the new account", msg.to_owned()),
        ResetAuthError::RemoteFailed(msg) => Stop::new("The Hub sign-in could not be reset", msg),
    })?;
    let summary = match report.username {
        Some(user) => format!("admin account '{user}' updated"),
        None => "sign-in turned off".to_owned(),
    };
    Ok(Ran::done(summary))
}

/// The settings files the Hub's Bluetooth radio needs, from a backup of its Logitech system.
fn restore_bluetooth(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let Job::Bluetooth { backup } = &target.job else {
        return Err(Stop::new("No backup was chosen", "Go back and choose one."));
    };
    let (mut session, _) = target.connect()?;
    if Some(recovery_unit(&mut session)?) != target.unit {
        return Err(install::identity_stop());
    }
    let done = bt_firmware::restore(
        &mut session,
        backup,
        &mut std::thread::sleep,
        &mut |stage| {
            progress(match stage {
                bt_firmware::Stage::Checking => "checking the backup and the Hub".to_owned(),
                bt_firmware::Stage::Writing(name) => format!("copying {name}"),
                bt_firmware::Stage::Starting => {
                    "waiting for Bluetooth to start, up to 3 minutes".to_owned()
                }
            })
        },
    )
    .map_err(|e| match e {
        bt_firmware::RestoreError::Ssh(ssh) => install::ssh_stop(&ssh),
        other => Stop::new(
            "The Bluetooth settings files were not put back",
            format!("{other}."),
        ),
    })?;
    let files = match done.files.len() {
        0 => "no file was missing".to_owned(),
        1 => "1 file put back".to_owned(),
        n => format!("{n} files put back"),
    };
    match done.bluetooth {
        Bluetooth::Running => Ok(Ran::done(format!("{files}, Bluetooth: running"))),
        Bluetooth::Off => Ok(Ran::done(format!(
            "{files}, Bluetooth: turned off in the Hub's settings"
        ))),
        Bluetooth::NotStarted(reason) => Err(Stop::new(
            "Bluetooth has not started yet",
            format!(
                "The settings files are on the Hub.{} Unplug the Hub's power for 30 seconds, plug \
                 it in again, wait three minutes, then press Try again.",
                reason.map_or_else(String::new, |r| format!(" Its log says: {r}."))
            ),
        )),
    }
}

/// The rescue tool writes the Hub's flash, so it must be the one this Setup was built with. Only
/// this file is checked: a fault in the others must not block the way back.
fn check_rescue_tool(tool: &Path, manifest: &str) -> Result<(), Stop> {
    let pins: std::collections::BTreeMap<String, String> =
        serde_json::from_str(manifest).map_err(|e| install::files_stop(e.to_string()))?;
    let found = std::fs::read(tool)
        .map(|data| hng_core::remote::identity::sha256_hex(&data))
        .map_err(|e| install::files_stop(format!("Could not read {}: {e}", tool.display())))?;
    if pins.get("kernel6/static/hub_util") == Some(&found) {
        Ok(())
    } else {
        Err(install::files_stop(format!(
            "{} is not the file this Setup came with. Nothing was written to the Hub",
            tool.display()
        )))
    }
}

/// The partitions the switch saved, written back by the Hub's rescue tool; then the wait for
/// the Logitech firmware (about 15 minutes).
fn roll_back(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let Job::Rollback { backup: dir } = &target.job else {
        return Err(Stop::new("No backup was chosen", "Go back and choose one."));
    };
    let (mut session, setup) = target.connect()?;
    let unit = recovery_unit(&mut session)?;
    if Some(unit) != target.unit || UnitId::from_backup(dir) != Some(unit) {
        return Err(install::identity_stop());
    }
    let request = rollback::RollbackRequest::new(dir, &setup.folder, false);
    check_rescue_tool(&request.hub_util, install::bundle_manifest())?;
    let host = install::host_at(&target.address)?;
    let mut last = None;
    let done = rollback::rollback(
        &mut session,
        &mut || {
            setup
                .connect_existing(&host)
                .map(|s| Box::new(s) as Box<dyn Remote>)
        },
        &request,
        &mut std::thread::sleep,
        &Instant::now,
        &mut |stage| {
            let words = match stage {
                rollback::Stage::Checking => "checking the Hub".to_owned(),
                rollback::Stage::Sending { what, sent, total } => {
                    format!("copying {what}, {}%", sent * 100 / total.max(1))
                }
                rollback::Stage::Verifying => "checking the images on the Hub".to_owned(),
                rollback::Stage::Writing => "writing: keep the power on".to_owned(),
                rollback::Stage::WaitingForHub => {
                    "writing, about 15 minutes: keep the power on".to_owned()
                }
                rollback::Stage::StillWriting(_) => "still writing: keep the power on".to_owned(),
                rollback::Stage::Restarting(_) => "written; the Hub restarts".to_owned(),
            };
            if last.as_ref() != Some(&words) {
                progress(words.clone());
                last = Some(words);
            }
        },
    )
    .map_err(|e| rollback_stop(&e))?;
    Ok(rolled_back(done.kernel.as_deref()))
}

/// Without a kernel version the Hub stopped answering: the core cannot tell a finished write
/// from one that still runs, so neither may the screen.
fn rolled_back(kernel: Option<&str>) -> Ran {
    match kernel {
        Some(kernel) => Ran::done(format!("Logitech firmware, kernel {kernel}")),
        None => Ran {
            unconfirmed: true,
            ..Ran::done("not confirmed: keep the power on")
        },
    }
}

fn rollback_stop(error: &RollbackError) -> Stop {
    match error {
        RollbackError::Ssh(ssh) => install::ssh_stop(ssh),
        RollbackError::Stopped { .. } => Stop {
            urgent: true,
            ..Stop::new("Do not unplug the Hub", format!("{error}."))
        },
        e if e.flash_changed() => Stop::new(
            "Going back did not finish as it should",
            format!("{error}."),
        ),
        _ => Stop::new(
            "The Hub could not go back to the Logitech firmware",
            format!("{error}."),
        ),
    }
}

fn recovery_unit(session: &mut ssh::Session) -> Result<UnitId, Stop> {
    UnitId::from_session(session)
        .map_err(|e| install::ssh_stop(&e))?
        .ok_or_else(install::identity_stop)
}

/// A stock backup put back over SSH; the Hub restarts into the Logitech firmware with it.
fn restore_stock(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let Job::RestoreStock { backup: path } = &target.job else {
        return Err(Stop::new("No backup was chosen", "Go back and choose one."));
    };
    let (mut session, setup) = target.connect()?;
    let unit = recovery_unit(&mut session)?;
    if Some(unit) != target.unit {
        return Err(install::identity_stop());
    }
    let backups_dir = unit.backup_dir(&writable_backups(&setup.folder)?);
    let verified = crate::stock_backup::private_root()
        .ok()
        .is_some_and(|root| path.parent() == Some(unit.backup_dir(&root).as_path()));
    if verified {
        hng_core::hub::stock_export::verify_export(path, unit).map_err(|_| {
            Stop::new(
                "Backup verification failed",
                "Check the archive and SHA-256 file. Nothing was restored.",
            )
        })?;
    } else if path.parent() != Some(backups_dir.as_path()) {
        return Err(install::identity_stop());
    }
    let checked = restore_stock::check(restore_stock::Request {
        backup: path.clone(),
        // Dropbear stays: the app can reach the Hub again, to install Harmony-NG later
        pure_stock: false,
        stock_resources: None,
        backups_dir,
        busybox: backup::find_stock_busybox(Some(&setup.folder)),
    })
    .map_err(|e| Stop::new("The backup cannot be put back", format!("{e}.")))?;
    let mut last = None;
    let restore = if verified {
        restore_stock::restore_export
    } else {
        restore_stock::restore_stock
    };
    let done = restore(&mut session, &checked, &mut |stage| {
        let words = match stage {
            restore_stock::Stage::Checking => "checking the Hub".to_owned(),
            restore_stock::Stage::Stopping => "stopping its programs".to_owned(),
            restore_stock::Stage::Busybox => "getting the tool for the copy ready".to_owned(),
            restore_stock::Stage::Extracting { sent, total, .. } => {
                format!("copying the backup, {}%", sent * 100 / total.max(1))
            }
            restore_stock::Stage::Syncing => "writing it to the flash".to_owned(),
            restore_stock::Stage::Restarting => "the Hub restarts".to_owned(),
        };
        if last.as_ref() != Some(&words) {
            progress(words.clone());
            last = Some(words);
        }
    })
    .map_err(|e| Stop::new("The Logitech setup was not put back", format!("{e}.")))?;
    Ok(Ran::done(format!(
        "{:.1} MB put back; the Hub restarts",
        done.bytes as f64 / (1024.0 * 1024.0)
    )))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn simulated(phase: Phase, target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let steps: &[&str] = match phase {
        Phase::SystemUpdate => &[
            "comparing with this release",
            "copying the root file system image, 60%",
            "writing the kernel: keep the power on",
            "the Hub starts its new system, a few minutes",
        ],
        Phase::Update => &[
            "stopping its services",
            "copying hub_daemon",
            "starting Harmony-NG",
        ],
        Phase::Restore => &[
            "backing up the setup it has now",
            "copying the setup to the Hub",
            "putting it back",
            "starting Harmony-NG",
        ],
        Phase::StockRestore => &[
            "stopping its programs",
            "copying the backup, 70%",
            "writing it to the flash",
        ],
        Phase::Rollback => &[
            "copying the kernel, 50%",
            "checking the images on the Hub",
            "writing, about 15 minutes: keep the power on",
            "written; the Hub restarts",
        ],
        Phase::ResetLogin => &["updating Hub sign-in over SSH"],
        Phase::Bluetooth => &[
            "copying csr8811-a08.psr",
            "waiting for Bluetooth to start, up to 3 minutes",
        ],
        _ => &[],
    };
    for words in steps {
        progress((*words).to_owned());
        std::thread::sleep(Duration::from_millis(1200));
    }
    std::thread::sleep(Duration::from_secs(1));
    let summary = match phase {
        Phase::Reach => format!("Harmony-NG 4.0.0 at {}", target.address),
        Phase::SetupBackup => "62 KB saved".to_owned(),
        Phase::SystemUpdate => "kernel and system written, Linux 6.18.65".to_owned(),
        Phase::Update => format!("Harmony-NG {}, 9 files copied", install::preview_version()),
        Phase::Restore => "13 files put back".to_owned(),
        Phase::Rollback => "Logitech firmware, kernel 2.6.31".to_owned(),
        Phase::StockRestore => "2.1 MB put back; the Hub restarts".to_owned(),
        Phase::ResetLogin => match &target.job {
            Job::ResetLogin {
                action: ResetAction::SetAdmin { username, .. },
            } => format!("admin account '{}' updated", username.trim()),
            _ => "sign-in turned off".to_owned(),
        },
        Phase::Bluetooth => "3 files put back, Bluetooth: running".to_owned(),
        _ => "done".to_owned(),
    };
    let mut ran = Ran::done(summary);
    if phase == Phase::Check {
        ran = install::check_simulated(&target.address);
        if target.job == Job::Update {
            let health = simulated_health(install::preview_version(), true);
            ran.summary = with_radios(&ran.summary, &health);
        }
    }
    Ok(ran)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(feature = "existing-hub")]
    fn management_build_rejects_unrelated_jobs_and_phases_before_any_io() {
        let mut target = Target {
            online: None,
            unit: None,
            address: "example.invalid".to_owned(),
            job: Job::Update,
        };
        for phase in [
            Phase::Restore,
            Phase::Rollback,
            Phase::StockRestore,
            Phase::ResetLogin,
        ] {
            assert!(run(Backend::Simulated, phase, &target, &mut |_| panic!(
                "unexpected work"
            ))
            .is_err());
        }
        target.job = Job::RestoreSetup {
            backup: PathBuf::new(),
            network: false,
        };
        assert!(
            run(Backend::Simulated, Phase::Reach, &target, &mut |_| panic!(
                "unexpected work"
            ))
            .is_err()
        );
        assert!(crate::handset::run(Path::new(""), "check", "", None).is_err());
    }

    #[test]
    fn both_platforms_must_match() {
        assert!(compatible_markers("v4\n\nv4\n"));
        for markers in ["", "v4", "v4-time64 v4", "v4 v4-time64", "v4 v4 v4"] {
            assert!(!compatible_markers(markers));
        }
    }

    #[test]
    fn stable_upgrade_respects_platform_and_downgrade_guards() {
        assert_eq!(upgrade_route("v4", "4.0.2", "4.1.2", false), Some(true));
        assert_eq!(upgrade_route("v4", "4.0.5", "4.1.2", false), Some(true));
        assert_eq!(
            upgrade_route("v4-time64", "4.0.9", "4.1.2", false),
            Some(false)
        );
        assert_eq!(upgrade_route("v4", "4.0.5", "4.1.2", true), Some(false));
        assert_eq!(upgrade_route("v4", "4.0.6", "4.1.2", false), Some(false));
        assert!(cache_path("/tmp/setup-files.aB3Def"));
        assert!(!cache_path("/tmp/setup-files.abc/.."));
        assert!(!cache_path("/tmp/setup-files.abc'de"));
        assert_eq!(upgrade_route("v4", "4.0.2", "4.1.2", true), Some(true));
        for (platform, current) in [
            ("v4", "4.0.9"),
            ("unknown", "4.0.5"),
            ("v4", "3.9.9"),
            ("v4-time64", "4.1.2"),
            ("v4-time64", "4.1.3"),
        ] {
            assert_eq!(upgrade_route(platform, current, "4.1.2", false), None);
        }
    }

    #[test]
    fn hub_must_confirm_the_reviewed_stable_release() {
        let mut report = serde_json::json!({
            "channel": "stable", "ok": true, "ota_installable": true,
            "update_available": true, "local_version": "4.0.5", "remote_version": "4.1.2"
        });
        let accepts =
            |r: &serde_json::Value| accepts_check(r.to_string().as_bytes(), "4.0.5", "4.1.2");
        assert!(accepts(&report));
        for (key, value) in [
            ("channel", "beta"),
            ("local_version", "4.0.2"),
            ("remote_version", "4.0.9"),
        ] {
            let mut wrong = report.clone();
            wrong[key] = value.into();
            assert!(!accepts(&wrong));
        }
        report["ota_installable"] = false.into();
        assert!(!accepts(&report));
    }

    #[test]
    fn signed_updates_use_the_low_space_updater_and_report_the_actual_shortfall() {
        let script = std::str::from_utf8(UPDATER).unwrap();
        assert!(script.contains("plugins_to_ram $((_rc_need - _rc_free))"));
        assert!(script.contains("plugins_back"));
        assert!(!script.contains('\r'));
        let stop = apply_failure("[-] The update needs about 1944 KB on flash and 1288 KB are free. Nothing was changed: free at least 656 KB on flash (largest you can remove: private)\n[-] The software update ended with exit code 1.");
        assert!(stop.detail.contains("656 KB"));
        assert!(!stop.detail.contains("private"));
    }

    #[test]
    fn web_copy_error_survives_the_generic_update_summary() {
        for (cause, full) in [(" to /cache/www (flash full?).", false), (": no space left.", true)] {
            let stop = apply_failure(&format!(
                "[-] WebUI bundle could not be copied{cause}\n[-] Software update incomplete: the binaries were installed but not all files.\n[-] The software update ended with exit code 1."
            ));
            assert!(stop.detail.contains("web interface"));
            assert_eq!(stop.detail.contains("ran out of space"), full);
            assert!(!stop.detail.contains("/cache"));
        }
    }

    #[test]
    fn skipping_the_bridge_requires_the_pinned_updater_and_binaries() {
        let pins: serde_json::Value = serde_json::from_str(install::bundle_manifest()).unwrap();
        let report = BRIDGE_FILES
            .map(|name| {
                format!(
                    "{}  /data/harmony/{}",
                    pins[name].as_str().unwrap(),
                    name.trim_start_matches("scripts/")
                )
            })
            .join("\n");
        assert!(bridge_matches(&report));
        for name in BRIDGE_FILES {
            assert!(!bridge_matches(
                &report.replace(pins[name].as_str().unwrap(), "wrong")
            ));
        }
    }

    #[test]
    fn equal_version_is_not_proof_of_fork() {
        let pins: serde_json::Value = serde_json::from_str(install::bundle_manifest()).unwrap();
        let lines = ["hub_daemon", "hub_rf"].map(|n| {
            format!(
                "{}  /data/harmony/bin/{n}",
                pins[format!("bin/{n}")].as_str().unwrap()
            )
        });
        let report = lines.join("\n");
        assert!(fork_files_match(&report, None));
        assert!(!fork_files_match(&lines[0], None));
        assert!(!fork_files_match(
            &report.replace("hub_rf", "hub_daemon"),
            None
        ));
        assert!(!fork_files_match(&format!("x{report}"), None));
    }

    #[cfg(desktop_owner)]
    #[test]
    fn management_never_falls_back_to_default_keys() {
        assert!(connect_selected("192.0.2.1", None).is_err());
    }

    #[test]
    fn upgrade_requires_compatible_platform_identity_and_version() {
        let mut hub = HubInfo {
            bridge_ready: false,
            stable_version: None,
            online: None,
            #[cfg(desktop_owner)]
            access: None,
            unit: None,
            address: String::new(),
            tag: String::new(),
            mode: Mode::Current,
            platform: "v4".into(),
            kernel: String::new(),
            version: Some(install::preview_version().into()),
            health: None,
            no_room: None,
        };
        let release = Some(install::preview_version());
        assert!(hub.upgrade_issue(Backend::Usb, release).is_some());
        assert!(hub.upgrade_issue(Backend::Simulated, None).is_some());
        assert!(hub.upgrade_issue(Backend::Simulated, release).is_none());
        hub.version = Some(newer_preview_version().expect("numeric release"));
        assert!(hub
            .upgrade_issue(Backend::Simulated, release)
            .unwrap()
            .contains("newer"));
        for bad in ["4.99.0", "3.1.0", "unknown", "4.0"] {
            hub.version = Some(bad.into());
            assert!(hub.upgrade_issue(Backend::Simulated, release).is_some());
        }
        hub.version = Some("v4.0.0".into());
        assert!(hub.upgrade_issue(Backend::Simulated, release).is_none());
        for other in ["v4-time64", ""] {
            hub.platform = other.into();
            assert!(hub.upgrade_issue(Backend::Simulated, release).is_some());
        }
        // A Hub already on the 6.18 system with a newer release (Stephen's 4.1.2 against
        // Setup's 4.0.5): told it is newer, not that the platform is unconfirmed.
        hub.platform = "v4-time64".into();
        hub.version = Some(newer_preview_version().expect("numeric release"));
        assert_eq!(
            hub.upgrade_issue(Backend::Simulated, release),
            Some(NEWER_THAN_BUNDLE)
        );
        hub.platform = "unknown".into();
        assert_eq!(
            hub.upgrade_issue(Backend::Simulated, release),
            Some(NEWER_THAN_BUNDLE)
        );
        hub.version = Some(install::preview_version().into());
        hub.platform = "v4-time64".into();
        assert!(hub
            .upgrade_issue(Backend::Simulated, release)
            .unwrap()
            .contains("6.18"));
    }

    #[test]
    fn current_version_requires_a_confirmed_release_and_a_matching_hub() {
        let mut hub = HubInfo {
            bridge_ready: false,
            stable_version: None,
            online: None,
            #[cfg(desktop_owner)]
            access: None,
            unit: UnitId::from_serial("20200101000000-123456"),
            address: "192.168.7.1".into(),
            tag: String::new(),
            mode: Mode::Current,
            platform: "v4-time64".into(),
            kernel: String::new(),
            version: Some("4.1.2".into()),
            health: None,
            no_room: None,
        };
        assert!(!hub.matches_stable());
        hub.stable_version = Some("4.1.2".into());
        assert!(hub.matches_stable());
        // A successful version check never enables writing the older bundle.
        assert!(hub
            .upgrade_issue(Backend::Usb, Some(install::preview_version()))
            .is_some());
        for version in ["4.1.2-rc1", "4.1.2+custom", "4.0.9", "4.1.3"] {
            hub.version = Some(version.into());
            assert!(!hub.matches_stable());
        }
        hub.version = Some("v4.1.2".into());
        assert!(hub.matches_stable());
        hub.platform = "v4".into();
        assert!(!hub.matches_stable());
        hub.platform = "v4-time64".into();
        hub.unit = None;
        assert!(!hub.matches_stable());
    }

    #[test]
    fn platform_markers_name_the_system() {
        assert_eq!(platform_of("v4\n\nv4\n"), "v4");
        assert_eq!(platform_of("v4-time64\n\nv4-time64\n"), "v4-time64");
        for markers in ["", "v4-time64", "v4-time64 v4", "v4 v4-time64"] {
            assert_eq!(platform_of(markers), "unknown");
        }
    }

    #[test]
    fn recovery_lists_only_the_selected_units_intact_export() {
        use hng_core::hub::stock_export::fixture::{self, Case};
        let root = tempfile::tempdir().unwrap();
        let unit = fixture::unit();
        let export =
            fixture::capture(Case::Good, &unit.backup_dir(root.path()), &mut |_| {}).unwrap();
        assert_eq!(verified_exports(root.path(), unit)[0].path, export.path());
        let other = UnitId::from_serial("99999999999999-999999").unwrap();
        let wrong = other.backup_dir(root.path());
        std::fs::create_dir_all(&wrong).unwrap();
        for path in [
            export.path().to_owned(),
            export.path().with_extension("tar.sha256"),
        ] {
            std::fs::copy(&path, wrong.join(path.file_name().unwrap())).unwrap();
        }
        assert!(verified_exports(root.path(), other).is_empty());
        std::fs::write(export.path().with_extension("tar.sha256"), b"bad").unwrap();
        assert!(verified_exports(root.path(), unit).is_empty());
    }

    #[test]
    fn days_from_file_times() {
        assert_eq!(day_label(0), "1 Jan 1970");
        // 2026-12-10 19:48:44 UTC
        assert_eq!(day_label(1_796_932_124), "10 Dec 2026");
        assert_eq!(day_label(951_782_400), "29 Feb 2000");
    }

    #[test]
    fn dates_as_shown() {
        assert_eq!(date_label("20261210_194844"), "10 Dec 2026, 19:48 UTC");
        assert_eq!(date_label("20260105-090000"), "5 Jan 2026, 09:00 UTC");
        assert_eq!(date_label("garbage"), "garbage");
        assert_eq!(date_label("20261310_194844"), "20261310_194844");
    }

    #[test]
    fn a_changed_rescue_tool_stops_a_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let tool = dir.path().join("hub_util");
        let manifest = format!(
            r#"{{"kernel6/static/hub_util":"{}"}}"#,
            hng_core::remote::identity::sha256_hex(b"tool")
        );
        assert!(check_rescue_tool(&tool, &manifest).is_err());
        std::fs::write(&tool, b"tool").unwrap();
        assert!(check_rescue_tool(&tool, &manifest).is_ok());
        assert!(check_rescue_tool(&tool, "{}").is_err());
        std::fs::write(&tool, b"tooL").unwrap();
        assert!(check_rescue_tool(&tool, &manifest).is_err());
        // every Setup must pin it, or no rollback could start
        assert!(install::bundle_manifest().contains("\"kernel6/static/hub_util\""));
    }

    #[test]
    fn a_rollback_without_an_answer_is_not_confirmed() {
        let done = rolled_back(Some("2.6.31"));
        assert!(!done.unconfirmed);
        assert_eq!(done.summary, "Logitech firmware, kernel 2.6.31");
        let silent = rolled_back(None);
        assert!(silent.unconfirmed);
        assert!(silent.summary.contains("keep the power on"));
    }

    #[test]
    fn each_job_has_its_phases() {
        assert_eq!(Job::Update.phases().first(), Some(&Phase::Reach));
        assert_eq!(Job::Update.phases().last(), Some(&Phase::Check));
        let restore = Job::RestoreSetup {
            backup: PathBuf::new(),
            network: false,
        };
        assert!(restore.phases().contains(&Phase::Restore));
        let back = Job::Rollback {
            backup: PathBuf::new(),
        };
        // no check that Harmony-NG answers: the Hub runs the Logitech firmware after it
        assert!(!back.phases().contains(&Phase::Check));
        let reset = Job::ResetLogin {
            action: ResetAction::DisableAuth,
        };
        assert_eq!(reset.phases(), &RESET_LOGIN);
        let bluetooth = Job::Bluetooth {
            backup: PathBuf::new(),
        };
        assert_eq!(bluetooth.phases(), &BLUETOOTH);
    }

    #[test]
    fn a_chosen_backup_must_have_the_bluetooth_files() {
        use hng_core::squashfs::fixture::firmware_image;
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("192.0.2.1-20261210-194844");
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join(bt_firmware::ROOT_IMAGE);
        std::fs::write(&path, b"not an image").unwrap();
        assert!(chosen_bluetooth_backup(path.clone()).is_err());
        let files = system::STOCK_FIRMWARE.map(|name| (name, &b"&01ea = 0001 c200\n"[..]));
        std::fs::write(&path, firmware_image(&files)).unwrap();
        let choice = chosen_bluetooth_backup(path.clone()).unwrap();
        assert_eq!(choice.path, path);
        assert_eq!(choice.label, "192.0.2.1-20261210-194844");
    }

    /// The screen's own calls on a real Hub, from the look to the last phase:
    /// `HNG_TEST_BT_HUB` (address) and `HNG_TEST_BT_BACKUP` (folder or `root.bin`).
    #[cfg(not(desktop_owner))]
    #[test]
    #[ignore = "writes to the real Hub named in the environment"]
    fn live_bluetooth_restore() {
        let address = std::env::var("HNG_TEST_BT_HUB").unwrap();
        let backup = std::env::var_os("HNG_TEST_BT_BACKUP").unwrap().into();
        let info = look(Backend::Usb, &address, None).unwrap_or_else(|e| panic!("{e:?}"));
        println!("before: {}", info.health.as_ref().unwrap().text("test"));
        println!("offered: {}", info.bluetooth_files_missing());
        println!("found: {}", bluetooth_backups(Backend::Usb, &info).len());
        let target = Target {
            online: None,
            unit: info.unit,
            address,
            job: Job::Bluetooth { backup },
        };
        for &phase in target.job.phases() {
            let start = Instant::now();
            let ran = run(Backend::Usb, phase, &target, &mut |w| println!("  {w}"))
                .unwrap_or_else(|e| panic!("{e:?}"));
            println!("{}: {} ({:?})", phase.title(), ran.summary, start.elapsed());
        }
        let after = look(Backend::Usb, &target.address, None).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(!after.bluetooth_files_missing());
        println!("after: {}", after.health.unwrap().text("test"));
    }
}

#[cfg(all(test, not(feature = "upgrade-only")))]
mod walkthroughs {
    use super::*;

    #[test]
    #[ignore = "runs real-time simulated progress delays"]
    fn simulated_fresh_install() {
        let target = install::Target {
            medium: install::Medium::Usb,
            lan_model: None,
            unit: None,
            address: "192.0.2.1".into(),
            old_setup: install::OldSetup::StartFresh,
            resume: false,
            switched_618: false,
            relocated_hosts: None,
        };
        for phase in install::PHASES {
            let result =
                install::run(Backend::Simulated, None, phase, &target, &mut |_| {}).unwrap();
            assert_eq!(result.installed.is_some(), phase == Phase::Check);
            assert!(result.setup.is_none());
        }
    }

    #[test]
    #[ignore = "runs real-time simulated progress delays"]
    fn simulated_fresh_install_imports_after_backup() {
        let target = install::Target {
            medium: install::Medium::Usb,
            lan_model: None,
            unit: None,
            address: "192.0.2.1".into(),
            old_setup: install::OldSetup::Keep,
            resume: false,
            switched_618: false,
            relocated_hosts: None,
        };
        let mut backed_up = false;
        for phase in install::PHASES {
            if matches!(phase, Phase::System | Phase::Deploy) {
                assert!(backed_up);
            }
            let result =
                install::run(Backend::Simulated, None, phase, &target, &mut |_| {}).unwrap();
            backed_up |= phase == Phase::Backup;
            assert_eq!(result.installed.is_some(), phase == Phase::Check);
            assert_eq!(result.setup.is_some(), phase == Phase::Deploy);
        }
    }

    #[test]
    #[ignore = "runs real-time simulated progress delays"]
    fn simulated_existing_hub_upgrade() {
        let target = Target {
            online: None,
            #[cfg(desktop_owner)]
            access: None,
            unit: None,
            address: "192.0.2.2".into(),
            job: Job::Update,
        };
        let mut backed_up = false;
        for &phase in target.job.phases() {
            if matches!(phase, Phase::Update | Phase::SystemUpdate) {
                assert!(backed_up);
            }
            let result = run(Backend::Simulated, phase, &target, &mut |_| {}).unwrap();
            backed_up |= phase == Phase::SetupBackup;
            assert_eq!(result.installed.is_some(), phase == Phase::Check);
        }
    }
}
