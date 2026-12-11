//! The install: the phases of `docs/APP_TOOLS_DESIGN.md` 8.1 after Wi-Fi, run one after the
//! other, each with a one-line result or a reason to stop.
//!
//! In the app today: the network check before anything changes, this computer's key, the root
//! (`hng_core::hub::root`, over USB, then the wait for SSH), the stock backup
//! (`hng_core::hub::backup`, over SSH), the switch to the Linux 6.18 system
//! (`hng_core::hub::system`) and the check at the end that Harmony-NG answers. The deploy is
//! still the command-line tool: on a real Hub the install stops after the switch and gives that
//! command. The simulated Hub (`HNG_SIMULATE=1`) runs every phase, for trying the screens.
//!
//! Try again runs every phase again, so each one knows its work done: a Hub that answers only
//! SSH is one mid-install, a backup taken before stands once the Hub is not stock any more, and
//! a Hub on 6.18 needs no switch.

use std::time::Duration;

use std::path::{Path, PathBuf};

use hng_core::hub::backup::{self, BackupError};
use hng_core::hub::deploy::{self, DeployError, StockOutcome, StockSetup};
use hng_core::hub::root::{self, RootError, SshWait, Stage};
use hng_core::hub::status::{self, System};
use hng_core::hub::system::{self, Mode, SystemError};
use hng_core::net::{self, Host};
use hng_core::owner_key;
use hng_core::ssh::{self, SshError};
use hng_core::usb::UsbError;

use crate::detect::Backend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Network,
    Key,
    Root,
    Backup,
    System,
    Deploy,
    Check,
    // the update and the recovery (`maintain.rs`)
    Reach,
    SetupBackup,
    SystemUpdate,
    Update,
    Restore,
    Rollback,
    StockRestore,
}

pub const PHASES: [Phase; 7] = [
    Phase::Network,
    Phase::Key,
    Phase::Root,
    Phase::Backup,
    Phase::System,
    Phase::Deploy,
    Phase::Check,
];

impl Phase {
    pub fn title(self) -> &'static str {
        match self {
            Self::Network => "Find the Hub on your network",
            Self::Key => "Make this computer's key for the Hub",
            Self::Root => "Open the Hub for the install",
            Self::Backup => "Back up everything on the Hub",
            Self::System => "Switch the Hub to its new system",
            Self::Deploy => "Install Harmony-NG",
            Self::Check => "Check that Harmony-NG answers",
            Self::Reach => "Reach the Hub over your network",
            Self::SetupBackup => "Back up the Hub's setup",
            Self::SystemUpdate => "Update the Hub's system",
            Self::Update => "Update Harmony-NG",
            Self::Restore => "Put the setup back",
            Self::Rollback => "Put back the Logitech firmware",
            Self::StockRestore => "Put back the Logitech setup",
        }
    }

    /// What it is doing, shown while it runs.
    pub fn doing(self) -> &'static str {
        match self {
            Self::Network => "asking the Hub",
            Self::Key => "making the key",
            Self::Root => "the Hub restarts",
            Self::Backup => "copying to this computer",
            Self::System => "writing; the Hub restarts",
            Self::Deploy => "copying files",
            Self::Check => "asking Harmony-NG",
            Self::Reach => "connecting over SSH",
            Self::SetupBackup => "copying to this computer",
            Self::SystemUpdate => "comparing with this release",
            Self::Update => "copying what changed",
            Self::Restore => "copying; Harmony-NG restarts",
            Self::Rollback => "writing: keep the power on",
            Self::StockRestore => "copying; the Hub restarts",
        }
    }
}

/// What the install does with the setup made in Logitech's app (its devices and activities):
/// a Hub bought second-hand carries its last owner's. Asked before the install starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldSetup {
    /// Bring it into Harmony-NG: the Hub's owner made it.
    Keep,
    /// Leave it out (`--start-fresh` of the deploy): it stays on the Hub, unused.
    StartFresh,
}

/// What the install needs to know about the Hub.
#[derive(Debug, Clone)]
pub struct Target {
    /// The Hub's address on the network.
    pub address: String,
    pub old_setup: OldSetup,
    /// Try again after phases went through: a Hub that runs Harmony-NG is this install's.
    pub resume: bool,
}

/// What a finished install found.
#[derive(Debug, Clone)]
pub struct Installed {
    pub address: String,
    pub version: Option<String>,
    pub web_ui: Option<String>,
}

/// A phase that went through: its result in a few words, and at the end what was installed.
#[derive(Debug, Clone)]
pub struct Ran {
    pub summary: String,
    pub installed: Option<Installed>,
    /// What became of the Logitech setup on the Hub, from the deploy.
    pub setup: Option<SetupDone>,
}

impl Ran {
    pub(crate) fn done(summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            installed: None,
            setup: None,
        }
    }
}

/// The Logitech setup on the Hub, after the deploy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupDone {
    /// Brought in; `left_out` buttons and steps could not be, listed in the file `list`.
    BroughtIn {
        devices: usize,
        activities: usize,
        left_out: usize,
        list: Option<PathBuf>,
    },
    /// Its files could not be read.
    NotBroughtIn { reason: String },
}

/// Why the install stopped, and what to do: commands to run, when there are.
#[derive(Debug, Clone)]
pub struct Stop {
    pub title: String,
    pub detail: String,
    pub commands: Vec<String>,
    /// The Hub must stay powered and the install be run again at once: a kernel half written.
    pub urgent: bool,
}

impl Stop {
    pub(crate) fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            commands: Vec::new(),
            urgent: false,
        }
    }
}

/// Runs one phase; blocking, so it runs off the UI thread. `progress` gets a few words on
/// where a long phase is, in place of its `doing` line.
pub fn run(
    backend: Backend,
    phase: Phase,
    target: &Target,
    progress: &mut dyn FnMut(String),
) -> Result<Ran, Stop> {
    match backend {
        Backend::Simulated => simulated(phase, target, progress),
        Backend::Usb => match phase {
            Phase::Network => find_on_network(target),
            Phase::Key => owner_key(),
            Phase::Root => open_hub(target, progress),
            Phase::Backup => back_up(target, progress),
            Phase::System => switch_system(target, progress),
            Phase::Deploy => deploy_harmony(target, progress),
            Phase::Check => check_installed(target),
            other => Err(not_an_install_phase(other)),
        },
    }
}

/// A phase of the update or the recovery given to the install: never, the lists are fixed.
fn not_an_install_phase(phase: Phase) -> Stop {
    Stop::new(
        "This step is not part of the install",
        format!(
            "\"{}\" belongs to the update or the recovery.",
            phase.title()
        ),
    )
}

/// What the SSH phases need: this computer's key, the host key file and the Harmony-NG folder.
pub(crate) struct SshSetup {
    pub key: PathBuf,
    pub known_hosts: PathBuf,
    pub folder: PathBuf,
}

pub(crate) fn ssh_setup() -> Result<SshSetup, Stop> {
    let key = owner_key::ssh_dir()
        .and_then(|dir| owner_key::find(&dir))
        .map_err(|e| Stop::new("This computer's key cannot be read", format!("{e}.")))?
        .ok_or_else(|| {
            Stop::new(
                "This computer's key is gone",
                "The Hub was opened for this computer's harmony_owner key in .ssh of your home \
                 folder, and it is not there any more. Put it back and try again.",
            )
        })?;
    let known_hosts = ssh::known_hosts_file().ok_or_else(|| {
        Stop::new(
            "This computer has no home folder for SSH",
            "The Hub's SSH key is recorded in .ssh of your home folder, and there is none.",
        )
    })?;
    let folder = backup::harmony_folder().ok_or_else(|| {
        Stop::new(
            "The Harmony-NG folder was not found",
            "The backups go into its backups folder, where the restore tools look for them, \
             and the files the install sends are in it. Start this app from the Harmony-NG \
             folder you downloaded and try again. Nothing on the Hub was changed.",
        )
    })?;
    Ok(SshSetup {
        key: key.private_path,
        known_hosts,
        folder,
    })
}

/// This computer's key for its Hubs, the one the Python tools use too; made when there is none.
fn owner_key() -> Result<Ran, Stop> {
    let key = owner_key::ssh_dir()
        .and_then(|dir| owner_key::find_or_create(&dir))
        .map_err(|e| {
            Stop::new(
                "This computer's key for the Hub could not be made",
                format!("{e}."),
            )
        })?;
    let name = key
        .public_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Ran::done(if key.created {
        format!("made {name}")
    } else {
        format!("using {name}")
    }))
}

/// The root: over USB, then the wait for the Hub's SSH on the network.
fn open_hub(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let host = host(target)?;
    // a Hub rooted already (a second try) answers on port 22: nothing to do again
    if net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false) {
        return Ok(Ran::done("SSH open already"));
    }
    // the Hub on USB must be the one at the address: the wait is on the network
    let on_usb = status::over_usb().map_err(|e| usb_stop(&e))?;
    let usb_address = on_usb.wifi.as_ref().and_then(|w| w.address.clone());
    if usb_address.as_deref() != Some(target.address.as_str()) {
        return Err(Stop::new(
            "The Hub on USB is not the one on the network",
            format!(
                "The Hub plugged in reports {}, not {}. Keep only the Hub you are installing \
                 plugged in, then start over from the first step.",
                usb_address.as_deref().unwrap_or("no address"),
                target.address
            ),
        ));
    }
    let key = owner_key::ssh_dir()
        .and_then(|dir| owner_key::find_or_create(&dir))
        .map_err(|e| Stop::new("This computer's key is gone", format!("{e}.")))?;

    let mut last = None;
    root::root_over_usb(&key.public, true, &mut |stage| {
        let words = match stage {
            Stage::Staging { sent, total } => {
                format!("sending the SSH server, {}%", sent * 100 / total.max(1))
            }
            Stage::Arming => "arming it".to_owned(),
            Stage::Restarting => "the Hub restarts".to_owned(),
        };
        if last.as_ref() != Some(&words) {
            progress(words.clone());
            last = Some(words);
        }
    })
    .map_err(|e| match e {
        RootError::HarmonyNg => Stop::new(
            "This Hub runs Harmony-NG already",
            "There is nothing to install. Its web UI updates it.",
        ),
        RootError::Unknown => Stop::new(
            "The Hub's answer is not the stock firmware's",
            "Unplug it, plug it in again and start over.",
        ),
        RootError::Refused { .. } => Stop::new(
            "The Hub did not take the SSH server",
            format!(
                "{e}. Nothing was armed, so the Hub restarts as it was. Unplug it, plug it in \
                 again and try again."
            ),
        ),
        RootError::Usb(usb) => usb_stop(&usb),
    })?;

    progress("waiting for SSH, up to two minutes".to_owned());
    let wait = root::wait_for_ssh(&host).map_err(|e| {
        Stop::new(
            "This computer lost the Hub after its restart",
            format!("{e}. Check that this computer is still on the Hub's network."),
        )
    })?;
    match wait {
        SshWait::Up => Ok(Ran::done(format!("SSH open at {}", target.address))),
        SshWait::NeverWentDown => Err(Stop::new(
            "The Hub did not restart",
            format!(
                "Port 22 at {} stayed open. Unplug the Hub, plug it in again and try again.",
                target.address
            ),
        )),
        SshWait::NotUp => Err(Stop::new(
            "The Hub restarted, but SSH did not open",
            "Give it a minute more and press Try again. If it stays closed, the stock \
             firmware did not run the SSH server: unplug the Hub, plug it in again and try \
             again.",
        )),
    }
}

/// The stock backup over SSH, into `backups` of the Harmony-NG folder, where
/// `tools/restore_stock.py` looks: the step that makes the install undoable.
fn back_up(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let host = host(target)?;
    let setup = ssh_setup()?;
    let folder = setup.folder.clone();
    let request = backup::Request {
        dir: folder.join(backup::BACKUP_DIR),
        busybox: backup::find_stock_busybox(Some(&folder)),
        // a backup taken here follows the root just done: it replaces an older latest
        keep_latest: false,
    };

    progress("connecting over SSH".to_owned());
    let mut session =
        ssh::Session::connect(&host, &setup.key, &setup.known_hosts).map_err(|e| ssh_stop(&e))?;
    let mut last = None;
    let taken = backup::backup_stock(&mut session, &request, &mut |stage| {
        let words = match stage {
            backup::Stage::Checking => "checking the Hub".to_owned(),
            backup::Stage::StagingBusybox { .. } => "sending the backup tool".to_owned(),
            backup::Stage::Copying { bytes } => format!("{} MB copied", bytes / (1024 * 1024)),
            backup::Stage::Verifying => "checking the copy".to_owned(),
        };
        if last.as_ref() != Some(&words) {
            progress(words.clone());
            last = Some(words);
        }
    });
    let taken = match taken {
        // Try again after the switch: the backup taken before it stands
        Err(BackupError::NotStock { .. }) if has_backup(&request.dir, &target.address) => {
            return Ok(Ran::done("taken before the switch"));
        }
        other => other.map_err(|e| backup_stop(&e))?,
    };
    Ok(Ran::done(format!(
        "{:.1} MB saved",
        taken.bytes as f64 / (1024.0 * 1024.0)
    )))
}

/// A backup of this Hub's stock state in `dir`: the stock backup, or the switch's partitions.
fn has_backup(dir: &Path, address: &str) -> bool {
    if dir.join(backup::LATEST).is_file() {
        return true;
    }
    let prefix = format!("{}-", address.to_ascii_lowercase());
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|e| {
            e.file_name().to_string_lossy().starts_with(&prefix)
                && system::complete_backup(&e.path())
        })
    })
}

/// The switch to the Linux 6.18 system, then the wait for its first boot.
fn switch_system(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let host = host(target)?;
    let setup = ssh_setup()?;
    let images = system::Files::in_folder(&setup.folder)
        .load()
        .map_err(|e| system_stop(&e))?;
    let backups = setup.folder.join(backup::BACKUP_DIR);

    progress("connecting over SSH".to_owned());
    let mut session =
        ssh::Session::connect(&host, &setup.key, &setup.known_hosts).map_err(|e| ssh_stop(&e))?;
    let mut last = None;
    let mut words = |stage: system::Stage| {
        let words = match stage {
            system::Stage::Checking => "checking the Hub".to_owned(),
            system::Stage::BackingUp { part, .. } => format!("backing up its {part} partition"),
            system::Stage::MakingRoom => "making room".to_owned(),
            system::Stage::Sending { what, sent, total } => {
                format!("copying {what}, {}%", sent * 100 / total.max(1))
            }
            system::Stage::WritingKernel => "writing the kernel: keep the power on".to_owned(),
            system::Stage::Restarting => "the Hub restarts".to_owned(),
            system::Stage::WaitingForHub => "its first start, a few minutes".to_owned(),
        };
        if last.as_ref() != Some(&words) {
            progress(words.clone());
            last = Some(words);
        }
    };
    let switched = match system::switch_from_stock(&mut session, &images, &backups, &mut words) {
        // Try again after the switch: done already
        Err(SystemError::NotStock {
            mode: Mode::Current,
        }) => return Ok(Ran::done("on Linux 6.18 already")),
        other => other.map_err(|e| system_stop(&e))?,
    };
    drop(session);
    let (mut back, kernel) = system::wait_back(
        &mut || {
            ssh::Session::connect(&host, &setup.key, &setup.known_hosts)
                .map(|s| Box::new(s) as Box<dyn ssh::Remote>)
        },
        &mut std::thread::sleep,
        &mut words,
    )
    .map_err(|e| system_stop(&e))?;
    let done = system::finish(back.as_mut(), &images, switched, kernel, &mut words);
    Ok(Ran::done(format!(
        "Linux {}",
        done.kernel.split('-').next().unwrap_or(&done.kernel)
    )))
}

pub fn system_stop(error: &SystemError) -> Stop {
    match error {
        SystemError::Ssh(ssh) => ssh_stop(ssh),
        SystemError::Files { .. } | SystemError::BadFile { .. } | SystemError::Local { .. } => {
            Stop::new(
                "The new system's files are missing or damaged",
                format!(
                    "{error}. Download the Harmony-NG release again and start this app from its \
                     folder. Nothing on the Hub was changed."
                ),
            )
        }
        SystemError::UnknownKernel(_) | SystemError::NotStock { .. } => Stop::new(
            "The Hub does not run the stock firmware",
            format!("{error}."),
        ),
        SystemError::UpdateRunning => Stop::new("The Hub is busy", format!("{error}.")),
        SystemError::NoPskey => Stop::new(
            "The Hub is missing its Bluetooth files",
            format!("{error}."),
        ),
        SystemError::Room(_) => Stop::new(
            "The Hub has no room for the new system",
            format!("{error}."),
        ),
        SystemError::Command { .. } | SystemError::NoPartition(_) | SystemError::Mismatch(_) => {
            Stop::new(
                "The switch did not finish",
                format!(
                    "{error}. The kernel was not written: the Hub still has its old system. Try \
                     again."
                ),
            )
        }
        SystemError::KernelNotWritten { .. } => {
            Stop::new("The new kernel was not written", format!("{error}."))
        }
        SystemError::KernelIncomplete { .. } => Stop {
            urgent: true,
            ..Stop::new(
                "Do not unplug the Hub",
                format!("{error}. In this app, press Try again now."),
            )
        },
        SystemError::NotBack | SystemError::BackWrong { .. } => Stop::new(
            "The Hub did not come back on its new system",
            format!("{error}."),
        ),
    }
}

/// Harmony-NG itself: the programs, the web UI, the icons, and its services started.
fn deploy_harmony(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let host = host(target)?;
    let setup = ssh_setup()?;
    let payload = deploy::Payload::in_folder(&setup.folder);
    let request = deploy::Request {
        backups: Some(setup.folder.join(backup::BACKUP_DIR)),
        stock_setup: match target.old_setup {
            OldSetup::Keep => StockSetup::Keep,
            OldSetup::StartFresh => StockSetup::StartFresh,
        },
        // the switch wrote these images: nothing to compare
        kernel_check: false,
        known_hosts: Some(setup.known_hosts.clone()),
    };

    progress("connecting over SSH".to_owned());
    let mut session =
        ssh::Session::connect(&host, &setup.key, &setup.known_hosts).map_err(|e| ssh_stop(&e))?;
    let mut last = None;
    let mut words = |stage: deploy::Stage| {
        let words = match stage {
            deploy::Stage::Checking => "checking the Hub and the files".to_owned(),
            deploy::Stage::BackingUp { bytes } => {
                format!("backing up its setup, {:.1} MB", bytes as f64 / 1_000_000.0)
            }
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
    .map_err(|e| deploy_stop(&e))?;
    let version = done
        .version
        .as_ref()
        .map_or_else(|| "Harmony-NG".to_owned(), |v| format!("Harmony-NG {v}"));
    let mut ran = Ran::done(match &done.stock_setup {
        StockOutcome::LeftOut { .. } | StockOutcome::LeftOutBefore => {
            format!("{version}, started fresh")
        }
        StockOutcome::HasSetup => format!("{version}, with the Hub's setup"),
        StockOutcome::BroughtIn { .. } => format!("{version}, your setup brought in"),
        StockOutcome::NotBroughtIn { .. } => format!("{version}, your setup not brought in"),
        StockOutcome::None => version,
    });
    ran.setup = match &done.stock_setup {
        StockOutcome::BroughtIn {
            devices,
            imported_activities,
            warnings,
            ..
        } => Some(SetupDone::BroughtIn {
            devices: *devices,
            activities: *imported_activities,
            left_out: warnings.len(),
            list: left_out_list(&setup.folder, &target.address, warnings),
        }),
        StockOutcome::NotBroughtIn { reason, .. } => Some(SetupDone::NotBroughtIn {
            reason: reason.clone(),
        }),
        _ => None,
    };
    Ok(ran)
}

/// What the setup's import left out, in `backups/setup-import-<address>.txt` of the Harmony-NG
/// folder; `None` when nothing was left out or the file cannot be written.
fn left_out_list(folder: &Path, address: &str, warnings: &[String]) -> Option<PathBuf> {
    if warnings.is_empty() {
        return None;
    }
    let dir = folder.join(backup::BACKUP_DIR);
    let path = dir.join(format!("setup-import-{address}.txt"));
    let text = format!(
        "Not brought in as it was, from the Logitech setup of the Hub at {address}:\n{}\n",
        warnings.join("\n")
    );
    std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&path, text))
        .ok()
        .map(|()| path)
}

pub(crate) fn deploy_stop(error: &DeployError) -> Stop {
    let unchanged = " Nothing on the Hub was changed.";
    match error {
        DeployError::Ssh(ssh) => ssh_stop(ssh),
        DeployError::NotAHub { .. } | DeployError::NotSwitched { .. } => {
            Stop::new("The Hub is not ready for Harmony-NG", format!("{error}."))
        }
        DeployError::Files { .. }
        | DeployError::NotForTheHub { .. }
        | DeployError::NoPlatform { .. }
        | DeployError::Local { .. } => Stop::new(
            "Harmony-NG's files are missing or damaged",
            format!(
                "{error}. Download the Harmony-NG release again and start this app from its \
                 folder.{}",
                if error.hub_changed() { "" } else { unchanged }
            ),
        ),
        DeployError::PlatformUnread => Stop::new("The Hub did not answer", format!("{error}.")),
        DeployError::PlatformDiffers { .. } | DeployError::SystemDiffers { .. } => Stop::new(
            "The Hub's system does not match this release",
            format!("{error}."),
        ),
        DeployError::Backup(_) => Stop::new(
            "The backup before the install failed",
            format!("{error}.{unchanged}"),
        ),
        DeployError::ServicesNotBack { .. } => {
            Stop::new("Harmony-NG did not start", format!("{error}."))
        }
        DeployError::NotAllDeployed { .. } => Stop::new(
            "Some files were not installed",
            format!("{error}. Try again."),
        ),
        DeployError::EndedEarly { .. } => Stop::new(
            "The install stopped part way",
            format!("{error}. Try again."),
        ),
    }
}

fn backup_stop(error: &BackupError) -> Stop {
    match error {
        BackupError::Ssh(ssh) => ssh_stop(ssh),
        BackupError::NotStock { .. } => Stop::new(
            "This Hub is no longer on the stock firmware",
            format!("{error}."),
        ),
        BackupError::NoBusybox
        | BackupError::BusyboxFile { .. }
        | BackupError::BusyboxDoesNotRun { .. } => Stop::new(
            "The tool for the backup is missing",
            format!("{error}. Nothing on the Hub was changed."),
        ),
        BackupError::CheckIncomplete(_) | BackupError::Staging(_) | BackupError::Tar { .. } => {
            Stop::new(
                "The Hub did not finish the backup",
                format!("{error}. Nothing on the Hub was changed. Try again."),
            )
        }
        BackupError::Empty { .. } | BackupError::NoEntries | BackupError::Damaged(_) => Stop::new(
            "The backup did not check out",
            format!("{error}. It was not kept. Nothing on the Hub was changed. Try again."),
        ),
        BackupError::Local { .. } => Stop::new(
            "The backup could not be saved on this computer",
            format!("{error}. Check the free space on this computer and try again."),
        ),
    }
}

pub(crate) fn ssh_stop(error: &SshError) -> Stop {
    match error {
        SshError::Connect { .. } => Stop::new(
            "The Hub does not let this computer in",
            format!(
                "{error}. Check that the Hub is plugged in and on the network, then try again."
            ),
        ),
        SshError::HostKeyChanged { .. } => Stop::new(
            "The Hub is not the one this computer knows",
            format!("{error}."),
        ),
        SshError::NotAuthorized { .. } => Stop::new(
            "The Hub does not know this computer's key",
            format!(
                "{error}. Start over from the first step: opening the Hub again lets this \
                 computer in."
            ),
        ),
        SshError::KnownHostsFile { .. } | SshError::Key { .. } | SshError::Local(_) => Stop::new(
            "This computer's SSH files cannot be used",
            format!("{error}."),
        ),
        SshError::Broken { .. } | SshError::Timeout { .. } => Stop::new(
            "The connection to the Hub broke off",
            format!(
                "{error}. Check that the Hub is plugged in and on the network, then try again."
            ),
        ),
    }
}

fn usb_stop(error: &UsbError) -> Stop {
    match error {
        UsbError::NotFound | UsbError::Gone => Stop::new(
            "The Hub is not plugged in",
            "Plug it into this computer with the USB cable and try again.",
        ),
        UsbError::Busy { .. } => Stop::new(
            "The Hub is in use by another program",
            "Close the Logitech Harmony software, or any other Harmony tool, and try again.",
        ),
        other => Stop::new(
            "The Hub did not answer as expected",
            format!("{other}. Unplug it, wait a few seconds, plug it in again and try again."),
        ),
    }
}

fn host(target: &Target) -> Result<Host, Stop> {
    host_at(&target.address)
}

pub(crate) fn host_at(address: &str) -> Result<Host, Stop> {
    Host::parse(address).map_err(|e| {
        Stop::new(
            "The Hub's address is not usable",
            format!("{e}. Go back to the Wi-Fi step and check that the Hub has an address."),
        )
    })
}

/// The install talks to the Hub over the network from here on: check that this computer
/// reaches it, and that it runs the stock firmware.
fn find_on_network(target: &Target) -> Result<Ran, Stop> {
    let host = host(target)?;
    let found = status::over_network(&host).map_err(|e| {
        // Try again mid-install: on its new system, before Harmony-NG, the Hub answers SSH only
        if net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false) {
            return None;
        }
        Some(e)
    });
    let found = match found {
        Ok(found) => found,
        Err(None) => return Ok(Ran::done(format!("at {}, mid-install", target.address))),
        Err(Some(e)) => return Err(network_stop(target, &e)),
    };
    match found.system {
        System::Stock { .. } => Ok(Ran::done(format!("at {}", target.address))),
        // Try again after the deploy: Harmony-NG runs, and the install goes on to its end
        System::HarmonyNg if target.resume => Ok(Ran::done(format!(
            "at {}, Harmony-NG running",
            target.address
        ))),
        System::HarmonyNg => Err(Stop::new(
            "This Hub runs Harmony-NG already",
            "There is nothing to install. Its web UI updates it.",
        )),
        System::Unknown => Err(Stop::new(
            "The Hub's answer is not the stock firmware's",
            "Unplug it, plug it in again and start over.",
        )),
    }
}

fn network_stop(target: &Target, e: &net::NetError) -> Stop {
    Stop::new(
        format!("This computer cannot reach the Hub at {}", target.address),
        format!(
            "{e}. This computer and the Hub must be on the same network. Some routers keep \
             Wi-Fi devices apart (a guest network, or \"AP isolation\"): join this computer \
             to the Hub's network and try again."
        ),
    )
}

/// The end: Harmony-NG answers at the address, with its version and web UI.
fn check_installed(target: &Target) -> Result<Ran, Stop> {
    check_at(&target.address)
}

/// Harmony-NG answers at `address`: its version and web UI.
pub(crate) fn check_at(address: &str) -> Result<Ran, Stop> {
    let found = status::over_network(&host_at(address)?).map_err(|e| {
        Stop::new(
            "Harmony-NG does not answer yet",
            format!("{e}. Give the Hub a minute after its restart, then try again."),
        )
    })?;
    if found.system != System::HarmonyNg {
        return Err(Stop::new(
            "The Hub still runs the stock firmware",
            "The install did not take. Try again; the backup on this computer is kept.",
        ));
    }
    Ok(Ran {
        summary: found
            .version
            .as_ref()
            .map_or_else(|| "answers".to_owned(), |v| format!("version {v}")),
        installed: Some(Installed {
            address: address.to_owned(),
            version: found.version,
            web_ui: found.web_ui,
        }),
        setup: None,
    })
}

fn simulated(phase: Phase, target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let (seconds, summary) = match phase {
        Phase::Network => (2, format!("at {}", target.address)),
        Phase::Key => (1, "made".to_owned()),
        Phase::Root => (5, "SSH open".to_owned()),
        Phase::Backup => (4, "2.1 MB saved".to_owned()),
        Phase::System => (2, "Linux 6.18.65".to_owned()),
        Phase::Deploy => (
            5,
            match target.old_setup {
                OldSetup::Keep => "Harmony-NG 4.0.0, your setup brought in",
                OldSetup::StartFresh => "Harmony-NG 4.0.0, started fresh",
            }
            .to_owned(),
        ),
        Phase::Check => (2, "version 4.0.0".to_owned()),
        other => return Err(not_an_install_phase(other)),
    };
    if phase == Phase::Root {
        for percent in (0..=100).step_by(25) {
            progress(format!("sending the SSH server, {percent}%"));
            std::thread::sleep(Duration::from_millis(500));
        }
        progress("waiting for SSH, up to two minutes".to_owned());
    }
    if phase == Phase::Deploy {
        for words in [
            "backing up its setup, 0.4 MB",
            "stopping its services",
            "copying hub_daemon",
            "copying index.html.gz",
            "starting Harmony-NG",
        ] {
            progress(words.to_owned());
            std::thread::sleep(Duration::from_millis(1000));
        }
    }
    if phase == Phase::System {
        for words in [
            "backing up its kernel partition",
            "copying the root file system image, 60%",
            "writing the kernel: keep the power on",
            "its first start, a few minutes",
        ] {
            progress(words.to_owned());
            std::thread::sleep(Duration::from_millis(1500));
        }
    }
    std::thread::sleep(Duration::from_secs(seconds));
    let installed = (phase == Phase::Check)
        .then(|| check_simulated(&target.address).installed)
        .flatten();
    let setup = (phase == Phase::Deploy && target.old_setup == OldSetup::Keep).then(|| {
        SetupDone::BroughtIn {
            devices: 4,
            activities: 3,
            left_out: 2,
            list: Some(
                PathBuf::from("backups").join(format!("setup-import-{}.txt", target.address)),
            ),
        }
    });
    Ok(Ran {
        summary,
        installed,
        setup,
    })
}

/// The simulated Hub's answer to the check at the end.
pub(crate) fn check_simulated(address: &str) -> Ran {
    let version = if std::env::var_os("HNG_DEMO")
        .is_some_and(|d| d.to_string_lossy().starts_with("update"))
    {
        "4.0.1"
    } else {
        "4.0.0"
    };
    Ran {
        summary: format!("version {version}"),
        installed: Some(Installed {
            address: address.to_owned(),
            version: Some(version.to_owned()),
            web_ui: Some(format!("http://{address}:8089/")),
        }),
        setup: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_left_out_is_listed_beside_the_backups() {
        let folder = std::env::temp_dir().join(format!("hng-setup-{}", std::process::id()));
        assert_eq!(left_out_list(&folder, "192.168.1.50", &[]), None);
        let list = left_out_list(&folder, "192.168.1.50", &["one".into(), "two".into()]).unwrap();
        let text = std::fs::read_to_string(&list).unwrap();
        let _ = std::fs::remove_dir_all(&folder);
        assert!(list.ends_with("backups/setup-import-192.168.1.50.txt"));
        assert!(text.ends_with("one\ntwo\n"), "{text}");
    }

    #[test]
    fn a_backup_from_before_the_switch_is_found() {
        let dir = std::env::temp_dir().join(format!("hng-has-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!has_backup(&dir, "10.0.0.9"));
        let parts = dir.join("10.0.0.9-20261211-090000");
        std::fs::create_dir_all(&parts).unwrap();
        for p in system::BACKUP_PARTS {
            std::fs::write(parts.join(format!("{p}.bin")), b"x").unwrap();
        }
        assert!(has_backup(&dir, "10.0.0.9"));
        assert!(!has_backup(&dir, "10.0.0.99"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
