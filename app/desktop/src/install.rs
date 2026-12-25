//! Install in seven phases. Before opening the Hub, validate the local release, the
//! backup destination, and the identity captured when the user chose the USB Hub.
//! Every subsequent connection must match that unit, including on retries.

use std::time::Duration;

use std::path::{Path, PathBuf};

use hng_core::hub::backup;
use hng_core::hub::deploy::{self, DeployError, StockOutcome, StockSetup};
use hng_core::hub::root;
#[cfg(not(feature = "owner-setup"))]
use hng_core::hub::root::{RootError, SshWait, Stage};
use hng_core::hub::status::{self, System};
use hng_core::hub::system::{self, Mode, SystemError};
use hng_core::hub::unit_id::UnitId;
use hng_core::hub_ssh::{self as ssh, SshError};
use hng_core::net::{self, Host};
use hng_core::owner_key;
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
    ResetLogin,
    Bluetooth,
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
            Self::Network => "Check the installation files and Hub",
            Self::Key if cfg!(feature = "owner-setup") => "Check your owner key",
            Self::Root if cfg!(feature = "owner-setup") => "Verify access to the selected Hub",
            Self::Key => "Make this computer's key for the Hub",
            Self::Root => "Open the Hub for the install",
            Self::Backup => "Confirm the saved Logitech settings",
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
            Self::ResetLogin => "Reset Hub web UI sign-in",
            Self::Bluetooth => "Put back the Bluetooth settings files",
        }
    }

    /// What it is doing, shown while it runs.
    pub fn doing(self) -> &'static str {
        match self {
            Self::Network => "asking the Hub",
            Self::Key if cfg!(feature = "owner-setup") => "checking the existing key",
            Self::Root if cfg!(feature = "owner-setup") => "checking the Hub’s identity",
            Self::Key => "making the key",
            Self::Root => "the Hub restarts",
            Self::Backup => "checking the saved file",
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
            Self::ResetLogin => "updating sign-in over SSH",
            Self::Bluetooth => "copying; Bluetooth starts",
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Medium {
    Usb,
    Lan,
}

/// What the install needs to know about the Hub.
#[derive(Debug, Clone)]
pub struct Target {
    pub medium: Medium,
    pub lan_model: Option<&'static str>,
    pub unit: Option<UnitId>,
    /// The Hub's address on the network.
    pub address: String,
    pub old_setup: OldSetup,
    /// Try again after phases went through: a Hub that runs Harmony-NG is this install's.
    pub resume: bool,
    /// True when a LAN Hub is already running Linux 6.18 and only needs Harmony-NG deployed.
    pub switched_618: bool,
    /// Temporary known_hosts pin when the Hub changed DHCP IP across the Linux 6.18 reboot.
    pub relocated_hosts: Option<std::sync::Arc<tempfile::NamedTempFile>>,
}

impl Target {
    pub fn is_lan(&self) -> bool {
        self.medium == Medium::Lan
    }
}

/// What a finished install found.
#[derive(Debug, Clone)]
pub struct Installed {
    pub address: String,
    pub version: Option<String>,
    pub web_ui: Option<String>,
    pub remote_notice: Option<crate::remotes::FirmwareNotice>,
}

/// A phase that went through: its result in a few words, and at the end what was installed.
#[derive(Debug, Clone)]
pub struct Ran {
    pub summary: String,
    pub installed: Option<Installed>,
    /// What became of the Logitech setup on the Hub, from the deploy.
    pub setup: Option<SetupDone>,
    /// Set when `switch_system` rediscovered the Hub at a new LAN IP using its pinned host key.
    pub relocated: Option<(String, std::sync::Arc<tempfile::NamedTempFile>)>,
    /// The Hub stopped answering before the result could be read: it may still be writing.
    pub unconfirmed: bool,
}

impl Ran {
    pub(crate) fn done(summary: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            installed: None,
            setup: None,
            relocated: None,
            unconfirmed: false,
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
    pub(crate) diagnostic: crate::stock_backup::Diagnostic,
}

impl Stop {
    pub(crate) fn with_diagnostic(mut self, diagnostic: crate::stock_backup::Diagnostic) -> Self {
        self.diagnostic = diagnostic;
        self
    }

    pub(crate) fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            commands: Vec::new(),
            urgent: false,
            diagnostic: Default::default(),
        }
    }
}

/// Runs one phase; blocking, so it runs off the UI thread. `progress` gets a few words on
/// where a long phase is, in place of its `doing` line.
pub fn run(
    backend: Backend,
    approval: Option<&crate::stock_backup::Approval>,
    phase: Phase,
    target: &Target,
    progress: &mut dyn FnMut(String),
) -> Result<Ran, Stop> {
    if cfg!(feature = "upgrade-only") {
        return Err(Stop::new(
            "Existing Hubs only",
            "Choose Upgrade Harmony-NG.",
        ));
    }
    if backend == Backend::Usb && !approval.is_some_and(|a| a.matches(target, backend)) {
        return Err(identity_stop());
    }
    match backend {
        Backend::Simulated => simulated(phase, target, progress),
        Backend::Usb => match phase {
            Phase::Network => {
                progress("checking files and backup location".to_owned());
                preflight(target)?;
                progress("checking the Hub".to_owned());
                find_on_network(target)
            }
            #[cfg(all(desktop_owner, not(factory_install)))]
            Phase::Key => {
                approval.ok_or_else(identity_stop)?.owner_paths()?;
                Ok(Ran::done("existing owner files checked"))
            }
            #[cfg(any(not(desktop_owner), factory_install))]
            Phase::Key => owner_key(target),
            #[cfg(feature = "owner-setup")]
            Phase::Root => verify_owner_access(target, approval.ok_or_else(identity_stop)?),
            #[cfg(not(feature = "owner-setup"))]
            Phase::Root => open_hub(target, progress),
            Phase::Backup => verify_copy(target, approval.ok_or_else(identity_stop)?),
            Phase::System => switch_system(target, approval.ok_or_else(identity_stop)?, progress),
            Phase::Deploy => deploy_harmony(target, approval.ok_or_else(identity_stop)?, progress),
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
#[derive(Clone)]
pub(crate) struct SshSetup {
    #[cfg(desktop_owner)]
    revision: crate::owner_files::Files,
    #[cfg(desktop_owner)]
    pub usb_pin: Option<std::sync::Arc<tempfile::NamedTempFile>>,
    pub key: PathBuf,
    pub known_hosts: PathBuf,
    pub folder: PathBuf,
    /// The other owner keys on this computer, tried in turn when the Hub refuses `key`.
    #[cfg(any(not(desktop_owner), factory_install))]
    pub others: Vec<PathBuf>,
    /// The Hub, when known: the key it takes is remembered for it.
    #[cfg(any(not(desktop_owner), factory_install))]
    pub device: Option<owner_key::Device>,
}

#[cfg(desktop_owner)]
impl std::fmt::Debug for SshSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("verified owner files")
    }
}

#[cfg(any(desktop_owner, test))]
pub(crate) fn ssh_setup() -> Result<SshSetup, Stop> {
    ssh_setup_for(None, None)
}

/// [`ssh_setup`] for one Hub: `chosen` (a key picked in Setup) first, else the key remembered
/// for the Hub `unit`, else the newest `harmony_owner` key; the other owner keys on this
/// computer are tried after it.
pub(crate) fn ssh_setup_for(unit: Option<UnitId>, chosen: Option<&Path>) -> Result<SshSetup, Stop> {
    let device = unit.map(owner_key::Device::hub);
    let dir = owner_key::ssh_dir()
        .map_err(|e| Stop::new("This computer's key cannot be read", format!("{e}.")))?;
    let first = match chosen {
        Some(path) => owner_key::open(path).map(Some),
        None => owner_key::for_device(&dir, device.as_ref()),
    }
    .map_err(|e| {
        Stop::new(
            "The owner key for this Hub cannot be read",
            format!("{e}. Choose the key this Hub was opened with, or put the file back."),
        )
    })?
    .map(|key| key.private_path);
    #[cfg(desktop_owner)]
    let first = first.or_else(|| crate::owner_files::usb::standard_key(&dir));
    // Automatic Setup access is restricted to Harmony owner files unless factory_install is enabled.
    #[cfg(all(desktop_owner, not(factory_install)))]
    let mut others: Vec<PathBuf> = Vec::new();
    #[cfg(any(not(desktop_owner), factory_install))]
    let mut others = owner_key::candidates(&dir);
    let key = first.or_else(|| (!others.is_empty()).then(|| others.remove(0))).ok_or_else(|| {
        Stop::new(
            "This computer's key is gone",
            "The Hub was opened for this computer's harmony_owner key in .ssh of your home \
             folder, and it is not there any more. Put it back, or choose the key this Hub \
             was opened with, and try again.",
        )
    })?;
    others.retain(|k| *k != key);
    #[cfg(all(desktop_owner, not(factory_install)))]
    let _ = (others, device);
    let known_hosts = ssh::known_hosts_file().ok_or_else(|| {
        Stop::new(
            "This computer has no home folder for SSH",
            "The Hub's SSH key is recorded in .ssh of your home folder, and there is none.",
        )
    })?;
    let folder = backup::harmony_folder().ok_or_else(|| {
        Stop::new(
            "The Harmony-NG folder was not found",
            "Setup needs the bundled Hub files. Reinstall the package or extract the entire archive and try again.",
        )
    })?;
    Ok(SshSetup {
        #[cfg(desktop_owner)]
        usb_pin: None,
        #[cfg(desktop_owner)]
        revision: crate::owner_files::files(Some(&key), Some(&known_hosts))?,
        key,
        known_hosts,
        folder,
        #[cfg(any(not(desktop_owner), factory_install))]
        others,
        #[cfg(any(not(desktop_owner), factory_install))]
        device,
    })
}

/// First installation is tied to the files used to authenticate the backup.
/// Upgrade and recovery continue to use their existing access settings.
#[cfg(all(desktop_owner, not(factory_install)))]
fn install_ssh(receipt: &crate::stock_backup::Approval) -> Result<SshSetup, Stop> {
    let (key, known_hosts) = receipt.owner_paths()?;
    selected_ssh(key, known_hosts)
}

#[cfg(all(desktop_owner, factory_install))]
fn install_ssh(receipt: &crate::stock_backup::Approval) -> Result<SshSetup, Stop> {
    if receipt.has_owner_files() {
        let (key, known_hosts) = receipt.owner_paths()?;
        return selected_ssh(key, known_hosts);
    }
    ssh_setup_for(receipt.unit(), None)
}

/// Capture file identities on the worker that opens the SSH connection.
#[cfg(desktop_owner)]
pub(crate) fn selected_ssh(key: PathBuf, known_hosts: PathBuf) -> Result<SshSetup, Stop> {
    let revision = crate::owner_files::files(Some(&key), Some(&known_hosts))?;
    let folder = backup::harmony_folder().ok_or_else(|| files_stop("Release folder not found"))?;
    Ok(SshSetup {
        revision,
        usb_pin: None,
        key,
        known_hosts,
        folder,
        #[cfg(factory_install)]
        others: Vec::new(),
        #[cfg(factory_install)]
        device: None,
    })
}

/// Only after the user confirmed the displayed USB identity. The pin is
/// scoped to this operation and never replaces any permanent trust record.
#[cfg(desktop_owner)]
pub(crate) fn confirmed_usb(
    identity: &ssh::UsbIdentity,
    key: PathBuf,
    hosts: Option<&Path>,
) -> Result<SshSetup, Stop> {
    let pin = identity
        .confirmed_pin(hosts)
        .map_err(|e| Stop::new("Check the USB Hub identity", e))?;
    let mut selected = selected_ssh(key, pin.path().into())?;
    selected.usb_pin = Some(std::sync::Arc::new(pin));
    Ok(selected)
}

#[cfg(not(desktop_owner))]
fn install_ssh(receipt: &crate::stock_backup::Approval) -> Result<SshSetup, Stop> {
    ssh_setup_for(receipt.unit(), None)
}

#[cfg(all(test, desktop_owner))]
#[test]
fn reconnect_rejects_changed_owner_files() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("private");
    let known_hosts = dir.path().join("known_hosts");
    for path in [&key, &known_hosts] {
        std::fs::write(path, "fixture").unwrap();
    }
    let setup = SshSetup {
        usb_pin: None,
        revision: crate::owner_files::files(Some(&key), Some(&known_hosts)).unwrap(),
        key,
        known_hosts,
        folder: dir.path().to_owned(),
        #[cfg(factory_install)]
        others: Vec::new(),
        #[cfg(factory_install)]
        device: None,
    };
    setup.confirm_files().unwrap();
    assert_eq!(format!("{setup:?}"), "verified owner files");
    std::fs::write(&setup.known_hosts, "changed trust").unwrap();
    assert!(setup.confirm_files().is_err());
}

impl SshSetup {
    #[cfg(desktop_owner)]
    pub(super) fn owner_revision(&self) -> crate::owner_files::Files {
        self.revision
    }

    #[cfg(desktop_owner)]
    fn confirm_files(&self) -> Result<(), SshError> {
        let files = crate::owner_files::files(Some(&self.key), Some(&self.known_hosts));
        if files.ok() == Some(self.revision) {
            return Ok(());
        }
        Err(SshError::Local(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "The owner files changed. Select this Hub and verify the files again.",
        )))
    }

    /// Upgrade, recovery and ancillary checks must never learn a new host
    /// key in the public owner builds, including after a reboot.
    pub(crate) fn connect_existing(&self, host: &Host) -> Result<ssh::Session, SshError> {
        #[cfg(desktop_owner)]
        {
            self.confirm_files()?;
            let session = if host.as_str() == "192.168.7.1" {
                ssh::Session::connect_usb_hub(&self.key, &self.known_hosts)?
            } else {
                #[cfg(factory_install)]
                {
                    ssh::Session::connect_trusted_or_relocated(
                        host,
                        &self.key,
                        &self.known_hosts,
                    )?
                }
                #[cfg(not(factory_install))]
                {
                    ssh::Session::connect_trusted(host, &self.key, &self.known_hosts)?
                }
            };
            self.confirm_files()?;
            Ok(session)
        }
        #[cfg(not(desktop_owner))]
        self.connect_any(host).map(|(session, _)| session)
    }

    /// Logs in with `key`, else with the first of the other owner keys the Hub takes; the key
    /// that got in is remembered for the Hub when it is known. Returns the session and that key.
    #[cfg(any(not(desktop_owner), factory_install))]
    pub(crate) fn connect_any(&self, host: &Host) -> Result<(ssh::Session, PathBuf), SshError> {
        let keys = std::iter::once(self.key.clone()).chain(self.others.iter().cloned());
        let (session, key) = owner_key::try_keys(keys, |key| {
            ssh::Session::connect(host, key, &self.known_hosts)
        })?;
        if let Some(device) = &self.device {
            remember_key(device, &key);
        }
        Ok((session, key))
    }

    fn connect_install(
        &self,
        host: &Host,
        _receipt: &crate::stock_backup::Approval,
    ) -> Result<ssh::Session, SshError> {
        self.connect_install_at(host, _receipt, None)
    }

    fn connect_install_at(
        &self,
        host: &Host,
        _receipt: &crate::stock_backup::Approval,
        relocated: Option<&Path>,
    ) -> Result<ssh::Session, SshError> {
        #[cfg(all(desktop_owner, not(factory_install)))]
        {
            // Especially important for wait_back, which can span a reboot.
            let unchanged = || {
                _receipt.owner_paths().map_err(|stop| {
                    SshError::Local(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        stop.title,
                    ))
                })
            };
            unchanged()?;
            let hosts = relocated.unwrap_or(self.known_hosts.as_path());
            let session = ssh::Session::connect_trusted(host, &self.key, hosts)?;
            unchanged()?;
            Ok(session)
        }
        #[cfg(factory_install)]
        {
            if _receipt.has_owner_files() {
                let unchanged = || {
                    _receipt.owner_paths().map_err(|stop| {
                        SshError::Local(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            stop.title,
                        ))
                    })
                };
                unchanged()?;
                let session = if let Some(pin) = relocated {
                    ssh::Session::connect_trusted(host, &self.key, pin)?
                } else {
                    ssh::Session::connect_trusted_or_relocated(
                        host,
                        &self.key,
                        &self.known_hosts,
                    )?
                };
                unchanged()?;
                Ok(session)
            } else if let Some(pin) = relocated {
                ssh::Session::connect_trusted(host, &self.key, pin)
            } else {
                self.connect_any(host).map(|(session, _)| session)
            }
        }
        #[cfg(not(desktop_owner))]
        if let Some(pin) = relocated {
            ssh::Session::connect_trusted(host, &self.key, pin)
        } else {
            self.connect_any(host).map(|(session, _)| session)
        }
    }
}

/// Remembers the key a Hub took. Best effort: a choice that cannot be written only means the
/// other keys are tried again next time.
#[cfg(any(not(desktop_owner), factory_install))]
pub(crate) fn remember_key(device: &owner_key::Device, key: &Path) {
    if let Ok(dir) = owner_key::ssh_dir() {
        let _ = owner_key::remember(&dir, device, key);
    }
}

#[cfg(not(desktop_owner))]
/// Local availability only. Access and session identity still need to be verified on the Hub.
pub(crate) fn has_owner_key() -> bool {
    owner_key::ssh_dir()
        .and_then(|dir| owner_key::find(&dir))
        .is_ok_and(|key| key.is_some())
}

/// Owner Setup only reads an existing key. Never create or install a key here.
#[cfg(all(feature = "owner-setup", not(desktop_owner)))]
fn owner_key(_: &Target) -> Result<Ran, Stop> {
    let dir = owner_key::ssh_dir().map_err(|_| missing_key())?;
    require_owner_key(&dir)
}

#[cfg(all(feature = "owner-setup", any(test, not(desktop_owner))))]
fn missing_key() -> Stop {
    Stop::new(
        "Choose your Hub’s owner key",
        "This Hub must already accept your Harmony owner key. Setup cannot unlock a factory Hub or create access. Your firmware is unchanged.",
    )
}

#[cfg(all(feature = "owner-setup", any(test, not(desktop_owner))))]
fn require_owner_key(dir: &Path) -> Result<Ran, Stop> {
    owner_key::find(dir)
        .ok()
        .flatten()
        .ok_or_else(missing_key)?;
    Ok(Ran::done("existing key found"))
}

/// Authenticate before taking a backup. Recheck the same identity at every later connection.
#[cfg(feature = "owner-setup")]
fn verify_owner_access(
    target: &Target,
    receipt: &crate::stock_backup::Approval,
) -> Result<Ran, Stop> {
    target.unit()?;
    let host = host(target)?;
    let setup = install_ssh(receipt)?;
    let mut session = setup.connect_install(&host, receipt).map_err(|error| {
        let mut stop = ssh_stop(&error);
        stop.detail.push_str(
            " This preview requires existing owner access. It cannot enable SSH on a factory Hub.",
        );
        stop
    })?;
    target.verify_session(&mut session)?;
    Ok(Ran::done("owner access and Hub identity verified"))
}

/// This computer's key for its Hubs, the one the Python tools use too; made when there is none.
#[cfg(not(feature = "owner-setup"))]
fn owner_key(target: &Target) -> Result<Ran, Stop> {
    let device = target.unit.map(owner_key::Device::hub);
    let key = owner_key::ssh_dir()
        .and_then(|dir| owner_key::find_or_create_for(&dir, device.as_ref()))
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

pub(crate) fn identity_stop() -> Stop {
    Stop::new(
        "Could not verify this Hub",
        "The factory ID or address is missing or does not match the selected Hub. Check the USB cable and Wi-Fi, then select the Hub again. Keep it powered during a retry.",
    ).with_diagnostic(crate::stock_backup::Diagnostic::Export(hng_core::hub::stock_export::Error::Identity))
}

impl Target {
    fn unit(&self) -> Result<UnitId, Stop> {
        self.unit.ok_or_else(identity_stop)
    }

    pub(crate) fn verify_usb(&self, current: &status::HubStatus) -> Result<(), Stop> {
        #[cfg(desktop_owner)]
        if !crate::owner_files::supported(current) {
            return Err(identity_stop());
        }
        let wifi = current.wifi.as_ref().filter(|w| w.is_connected());
        if current.unit != Some(self.unit()?)
            || !matches!(current.system, System::Stock { .. })
            || (cfg!(any(target_os = "linux", target_os = "android"))
                && !current.standard_stock_hub())
            || wifi.and_then(|w| w.address.as_ref()) != Some(&self.address)
        {
            return Err(identity_stop());
        }
        Ok(())
    }

    fn backups(&self, folder: &Path) -> Result<PathBuf, Stop> {
        let dir = self
            .unit()?
            .backup_dir(&crate::maintain::writable_backups(folder)?);
        #[cfg(target_os = "linux")]
        crate::linux::private_directory(&dir).map_err(|error| {
            Stop::new(
                "Cannot save backups",
                format!("{} · {error}", dir.display()),
            )
        })?;
        Ok(dir)
    }

    fn verify_session(&self, remote: &mut dyn ssh::Remote) -> Result<(), Stop> {
        let expected = self.unit()?;
        let found = if self.is_lan() && self.lan_model == Some("Pro 2400") {
            UnitId::from_lan_session(remote)
        } else {
            UnitId::from_session(remote)
        };
        if found.map_err(|e| ssh_stop(&e))? != Some(expected) {
            return Err(identity_stop());
        }
        Ok(())
    }
}

pub(crate) fn files_stop(reason: impl Into<String>) -> Stop {
    Stop::new(
        "Check the Harmony-NG release",
        format!(
            "{}. Start Setup from the complete, unpacked Hub release.",
            reason.into()
        ),
    )
}

fn validate_files(folder: &Path) -> Result<(), Stop> {
    hng_core::hub::preflight::validate_files(folder).map_err(files_stop)
}

fn check_backup_dir(dir: &Path) -> std::io::Result<()> {
    use std::fs;
    fs::create_dir_all(dir)?;
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    let file = fs::File::create_new(&probe)?;
    drop(file);
    fs::remove_file(probe)
}

pub(crate) fn bundle_manifest() -> &'static str {
    #[cfg(target_os = "android")]
    return hng_android_platform::handset::HUB_FILES;
    #[cfg(not(target_os = "android"))]
    include_str!("../assets/hub-files.json")
}

pub(crate) fn verify_bundle(folder: &Path) -> Result<(), String> {
    let manifest = bundle_manifest();
    let mut pins: std::collections::BTreeMap<String, String> =
        serde_json::from_str(manifest).map_err(|e| e.to_string())?;
    // Desktop Setup runs in pure Rust and omits host Python tools. All deployed files stay pinned.
    pins.retain(|path, _| !path.ends_with(".py"));
    #[cfg(target_os = "linux")]
    crate::linux::check_inventory(folder, &pins)?;
    let filtered = serde_json::to_string(&pins).map_err(|e| e.to_string())?;
    hng_core::hub::preflight::verify_pins(folder, &filtered)
}

pub(crate) fn verify_update_bundle() -> Result<(), Stop> {
    let folder = backup::harmony_folder().ok_or_else(|| files_stop("Release folder not found"))?;
    validate_files(&folder)?;
    verify_bundle(&folder).map_err(files_stop)
}

fn pro_payload(target: &Target, base: &Path) -> Result<Option<tempfile::TempDir>, Stop> {
    #[cfg(desktop_owner)]
    if target.is_lan() && target.lan_model == Some("Pro 2400") {
        verify_bundle(base).map_err(files_stop)?;
        return hng_core::release::stable::pro_install(base).map(Some).map_err(|e|
            Stop::new("Could not verify the Pro 2400 firmware", format!("{e}. Check this computer's internet connection and the extracted Setup folder, then retry.")));
    }
    let _ = (target, base);
    Ok(None)
}

fn preflight(target: &Target) -> Result<(), Stop> {
    let folder = backup::harmony_folder().ok_or_else(|| files_stop("Release folder not found"))?;
    validate_files(&folder)?;
    verify_bundle(&folder).map_err(files_stop)?;
    pro_payload(target, &folder)?;
    let dir = target.backups(&folder)?;
    check_backup_dir(&dir).map_err(|e| {
        Stop::new(
            "Cannot save the Hub backup",
            format!(
                "Check permissions and available space in {}. {e}",
                dir.display()
            ),
        )
    })?;
    if !target.resume && !target.is_lan() {
        target.verify_usb(&status::over_usb().map_err(|e| usb_stop(&e))?)?;
    }
    Ok(())
}

/// Check the device again on the same USB handle used for the operation, or root
/// over LAN when installing over Ethernet / Wi-Fi without USB. After a system switch
/// USB may be unavailable, so a retry needs a verified SSH session.
#[cfg(not(feature = "owner-setup"))]
fn open_hub(target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let host = host(target)?;
    if net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false) {
        let setup = ssh_setup_for(target.unit, None)?;
        let (mut session, _) = setup.connect_any(&host).map_err(|e| ssh_stop(&e))?;
        target.verify_session(&mut session)?;
        return Ok(Ran::done("verified this Hub over SSH"));
    }
    if target.is_lan() {
        use hng_core::hub::lan_root::{self, Error as LanErr, Stage as LanStage};
        let unit = target.unit()?;
        let expected_model = target.lan_model.unwrap_or("Standard Hub");
        let key = owner_key::ssh_dir()
            .and_then(|dir| owner_key::find_or_create(&dir))
            .map_err(|e| Stop::new("This computer's key is gone", format!("{e}.")))?;
        let mut last = None;
        let rooted =
            lan_root::root_over_lan(&host, unit, expected_model, &key.public, &mut |stage| {
                let words = match stage {
                    LanStage::Connecting => "connecting over LAN".to_owned(),
                    LanStage::Probing => "verifying Hub identity".to_owned(),
                    LanStage::Arming => "arming SSH access".to_owned(),
                    LanStage::Staging { sent, total } => {
                        format!("sending the SSH server, {}%", sent * 100 / total.max(1))
                    }
                    LanStage::Triggering => "starting SSH on the Hub".to_owned(),
                    LanStage::WaitingForSsh => "waiting for SSH on port 22".to_owned(),
                };
                if last.as_ref() != Some(&words) {
                    progress(words.clone());
                    last = Some(words);
                }
            })
            .map_err(|e| match e {
                LanErr::SerialMismatch
                | LanErr::ModelMismatch { .. }
                | LanErr::UnsupportedModel(_) => {
                    Stop::new("Could not verify this Hub", e.to_string())
                }
                LanErr::AlreadyRooted => Stop::new(
                    "Port 22 is already open",
                    "Reconnect and verify the Hub's factory identity over SSH.",
                ),
                other => Stop::new("Could not open the Hub over LAN", other.to_string()),
            })?;
        let setup = ssh_setup_for(target.unit, None)?;
        let mut session = ssh::Session::connect(&host, &setup.key, &setup.known_hosts)
            .map_err(|e| ssh_stop(&e))?;
        target.verify_session(&mut session)?;
        let note = if rooted.session_only {
            format!("SSH open at {} (session-only until deploy)", target.address)
        } else {
            format!("SSH open at {}", target.address)
        };
        return Ok(Ran::done(note));
    }
    let opened = hng_core::usb::device::open_hub().map_err(|e| usb_stop(&e))?;
    let mut client = hng_core::usb::client::Client::new(opened.transport);
    target.verify_usb(&status::read(opened.model, &mut client).map_err(|e| usb_stop(&e))?)?;
    let device = target.unit.map(owner_key::Device::hub);
    let key = owner_key::ssh_dir()
        .and_then(|dir| owner_key::find_or_create_for(&dir, device.as_ref()))
        .map_err(|e| Stop::new("This computer's key is gone", format!("{e}.")))?;

    let mut last = None;
    root::root(opened.model, &mut client, &key.public, true, &mut |stage| {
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
    // The Hub now lets in this key: the later phases log in with it.
    if let Some(device) = &device {
        remember_key(device, &key.private_path);
    }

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

/// Read-only stock checkpoint. The caller supplies an in-memory receipt, never
/// an arbitrary file chosen from disk. The original resumed-recovery guard is
/// retained for Hubs which already switched systems.
fn verify_copy(target: &Target, receipt: &crate::stock_backup::Approval) -> Result<Ran, Stop> {
    receipt.verify_file(target)?;
    if receipt.is_resumed_618() {
        return Ok(Ran::done("Already switched to Linux 6.18"));
    }
    if target.resume && !target.is_lan() {
        let setup = install_ssh(receipt)?;
        let dir = target.backups(&setup.folder)?;
        if !has_backup(&dir, target.unit()?) {
            target.verify_usb(&status::over_usb().map_err(|e| usb_stop(&e))?)?;
        }
    }
    Ok(Ran::done("Settings archive and checksum verified"))
}

fn has_backup(dir: &Path, unit: UnitId) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|e| {
            system::complete_backup(&e.path()) && UnitId::from_backup(&e.path()) == Some(unit)
        })
    })
}

/// Private `/24` sibling IPv4 addresses ordered by proximity to `ip`'s last octet.
pub(crate) fn nearby_lan_ips(ip: std::net::Ipv4Addr) -> Vec<std::net::Ipv4Addr> {
    if !ip.is_private() {
        return Vec::new();
    }
    let [a, b, c, d] = ip.octets();
    let mut out = Vec::with_capacity(253);
    for delta in 1u16..=254 {
        if let Some(low) = d.checked_sub(delta as u8) {
            if delta <= d as u16 && low >= 1 {
                out.push(std::net::Ipv4Addr::new(a, b, c, low));
            }
        }
        if let Some(high) = (d as u16).checked_add(delta) {
            if high <= 254 {
                out.push(std::net::Ipv4Addr::new(a, b, c, high as u8));
            }
        }
    }
    out
}

/// Probe `nearby_lan_ips(orig_ip)` for port 22 and return the first host matching both the
/// pinned SSH host key and the Hub's factory `UnitId`. Never modifies the user's `known_hosts`.
fn find_relocated_hub(
    orig_ip: std::net::Ipv4Addr,
    target: &Target,
    setup: &SshSetup,
    pinned_keys: &[String],
) -> Option<(String, std::sync::Arc<tempfile::NamedTempFile>, ssh::Session)> {
    let candidates = nearby_lan_ips(orig_ip);
    for chunk in candidates.chunks(16) {
        let open_ips: Vec<std::net::Ipv4Addr> = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .copied()
                .map(|ip| {
                    s.spawn(move || {
                        let addr = std::net::SocketAddr::from((ip, root::SSH_PORT));
                        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(250))
                            .is_ok()
                            .then_some(ip)
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|h| h.join().ok().flatten())
                .collect()
        });
        for ip in open_ips {
            let cand_ip = ip.to_string();
            let Ok(cand_host) = Host::parse(&cand_ip) else {
                continue;
            };
            let Ok(pin) = ssh::temp_known_hosts_for_ip(&cand_ip, pinned_keys) else {
                continue;
            };
            let Ok(mut session) = ssh::Session::connect_trusted(&cand_host, &setup.key, pin.path())
            else {
                continue;
            };
            if target.verify_session(&mut session).is_ok() {
                return Some((cand_ip, std::sync::Arc::new(pin), session));
            }
        }
    }
    None
}

/// The switch to the Linux 6.18 system, then the wait for its first boot.
fn switch_system(
    target: &Target,
    receipt: &crate::stock_backup::Approval,
    progress: &mut dyn FnMut(String),
) -> Result<Ran, Stop> {
    receipt.verify_file(target)?;
    let host = host(target)?;
    let setup = install_ssh(receipt)?;
    let compact = pro_payload(target, &setup.folder)?;
    let images = system::Files::in_folder(
        compact
            .as_ref()
            .map_or(&setup.folder as &Path, |d| d.path()),
    )
    .load()
    .map_err(|e| system_stop(&e))?;
    let backups = target.backups(&setup.folder)?;

    progress("connecting over SSH".to_owned());
    let mut session = setup
        .connect_install_at(
            &host,
            receipt,
            target.relocated_hosts.as_deref().map(|f| f.path()),
        )
        .map_err(|e| ssh_stop(&e))?;
    target.verify_session(&mut session)?;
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
    let result = if target.is_lan() && target.lan_model == Some("Pro 2400") {
        let root = backups.parent().ok_or_else(identity_stop)?;
        system::switch_from_stock_lan(&mut session, &images, root, target.unit()?, &mut words)
    } else {
        system::switch_from_stock(&mut session, &images, &backups, &mut words)
    };
    let switched = match result {
        // Try again after the switch: done already
        Err(SystemError::NotStock {
            mode: Mode::Current,
        }) => return Ok(Ran::done("on Linux 6.18 already")),
        other => other.map_err(|e| system_stop(&e))?,
    };
    drop(session);
    let mut pinned_keys = ssh::pinned_keys_for_host(&setup.known_hosts, &target.address);
    if let Some(sibling) = ssh::sibling_known_hosts(&setup.known_hosts) {
        for key in ssh::pinned_keys_for_host(&sibling, &target.address) {
            if !pinned_keys.contains(&key) {
                pinned_keys.push(key);
            }
        }
    }
    let orig_ip = target.address.parse::<std::net::Ipv4Addr>().ok();
    let mut attempts = 0u32;
    let mut found_relocated: Option<(String, std::sync::Arc<tempfile::NamedTempFile>)> = None;
    let (mut back, kernel) = system::wait_back(
        &mut || {
            match setup.connect_install(&host, receipt) {
                Ok(s) => Ok(Box::new(s) as Box<dyn ssh::Remote>),
                Err(
                    err @ (SshError::Connect { .. }
                    | SshError::Broken { .. }
                    | SshError::Timeout { .. }),
                ) => {
                    attempts += 1;
                    if attempts >= 3 && attempts % 2 == 1 {
                        if let (Some(ip), true, true) =
                            (orig_ip, !pinned_keys.is_empty(), target.unit.is_some())
                        {
                            if let Some((new_ip, pin, s)) =
                                find_relocated_hub(ip, target, &setup, &pinned_keys)
                            {
                                found_relocated = Some((new_ip, pin));
                                return Ok(Box::new(s) as Box<dyn ssh::Remote>);
                            }
                        }
                    }
                    Err(err)
                }
                Err(other) => Err(other),
            }
        },
        &mut std::thread::sleep,
        &mut words,
    )
    .map_err(|e| system_stop(&e))?;
    target.verify_session(back.as_mut())?;
    let done = system::finish(back.as_mut(), &images, switched, kernel, &mut words);
    let short = done.kernel.split('-').next().unwrap_or(&done.kernel);
    let mut ran = Ran::done(match &found_relocated {
        Some((new_ip, _)) => format!("Linux {short} (moved to {new_ip})"),
        None => format!("Linux {short}"),
    });
    ran.relocated = found_relocated;
    Ok(ran)
}

pub fn system_stop(error: &SystemError) -> Stop {
    match error {
        SystemError::Ssh(ssh) => ssh_stop(ssh),
        SystemError::Files { .. } | SystemError::BadFile { .. } | SystemError::Local { .. } => {
            Stop::new(
                "The new system's files are missing or damaged",
                format!(
                    "{error}. Download the Harmony-NG release again and start this app from its \
                     folder."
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
fn deploy_harmony(
    target: &Target,
    receipt: &crate::stock_backup::Approval,
    progress: &mut dyn FnMut(String),
) -> Result<Ran, Stop> {
    receipt.verify_file(target)?;
    let host = host(target)?;
    let setup = install_ssh(receipt)?;
    let compact = pro_payload(target, &setup.folder)?;
    let payload = deploy::Payload::in_folder(
        compact
            .as_ref()
            .map_or(&setup.folder as &Path, |d| d.path()),
    );
    let request = deploy::Request {
        backups: Some(crate::maintain::writable_backups(&setup.folder)?),
        stock_setup: match target.old_setup {
            OldSetup::Keep => StockSetup::Keep,
            OldSetup::StartFresh => StockSetup::StartFresh,
        },
        // the switch wrote these images: nothing to compare
        kernel_check: false,
        // A user-selected trust file is read-only.
        #[cfg(all(desktop_owner, not(factory_install)))]
        known_hosts: None,
        #[cfg(factory_install)]
        known_hosts: (!receipt.has_owner_files()).then(|| setup.known_hosts.clone()),
        #[cfg(not(desktop_owner))]
        known_hosts: Some(setup.known_hosts.clone()),
    };

    progress("connecting over SSH".to_owned());
    let mut session = setup
        .connect_install_at(
            &host,
            receipt,
            target.relocated_hosts.as_deref().map(|f| f.path()),
        )
        .map_err(|e| ssh_stop(&e))?;
    target.verify_session(&mut session)?;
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
            list: request
                .backups
                .as_deref()
                .and_then(|dir| left_out_list(dir, &target.address, warnings)),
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
fn left_out_list(dir: &Path, address: &str, warnings: &[String]) -> Option<PathBuf> {
    if warnings.is_empty() {
        return None;
    }
    let path = dir.join(format!("setup-import-{address}.txt"));
    let text = format!(
        "Not brought in as it was, from the Logitech setup of the Hub at {address}:\n{}\n",
        warnings.join("\n")
    );
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&path, text))
        .ok()
        .map(|()| path)
}

pub(crate) fn deploy_stop(error: &DeployError) -> Stop {
    let unchanged = " This deployment step made no changes.";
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

pub(crate) fn ssh_stop(error: &SshError) -> Stop {
    match error {
        SshError::Connect { .. } => Stop::new(
            "The Hub does not let this computer in",
            format!(
                "{error}. If the Hub just started, give it a minute. Check its network connection and existing owner access, then try again."
            ),
        ),
        SshError::HostKeyChanged { .. } => Stop::new(
            "The Hub is not the one this computer knows",
            format!("{error}."),
        ).with_diagnostic(crate::stock_backup::Diagnostic::TrustChanged),
        SshError::NotAuthorized { .. } => Stop::new(
            "The Hub does not know this computer's key",
            format!(
                "{error}. Use the computer and owner key already authorized for this Hub."
            ),
        ),
        #[cfg(desktop_owner)]
        SshError::KnownHostsFile { .. } => Stop::new(
            "No trusted Hub record",
            "Choose the known_hosts file that already identifies this Hub at its current address. Setup cannot add a new record.",
        ).with_diagnostic(crate::stock_backup::Diagnostic::TrustMissing),
        #[cfg(not(desktop_owner))]
        SshError::KnownHostsFile { .. } => Stop::new("Check the trusted hosts file", format!("{error}.")),
        SshError::Key { .. } | SshError::Local(_) => Stop::new(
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

pub(crate) fn usb_stop(error: &UsbError) -> Stop {
    match error {
        UsbError::NotFound | UsbError::Gone => Stop::new(
            "No Hub detected over USB",
            "Check the USB data cable and port, then try again.",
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
    if target.is_lan() {
        if let Ok(found) = status::over_network(&host) {
            return match found.system {
                System::HarmonyNg if target.resume => Ok(Ran::done(format!(
                    "at {}, Harmony-NG running",
                    target.address
                ))),
                System::HarmonyNg => Err(Stop::new(
                    "This Hub runs Harmony-NG already",
                    "There is nothing to install. Its web UI updates it.",
                )),
                System::Stock { .. } => Ok(Ran::done(format!("at {}", target.address))),
                System::Unknown => Err(Stop::new(
                    "The Hub's answer is not the stock firmware's",
                    "Start over and confirm the Hub's address and serial.",
                )),
            };
        }
        if net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false) {
            return Ok(Ran::done(format!(
                "at {}, {}",
                target.address,
                if target.resume {
                    "mid-install"
                } else {
                    "SSH open"
                }
            )));
        }
        let probe = hng_core::hub::lan_control::probe_stock_over_lan(&host).map_err(|e| {
            Stop::new(
                format!("This computer cannot verify the Hub at {}", target.address),
                e.to_string(),
            )
        })?;
        hng_core::hub::lan_root::check_identity(
            probe.unit,
            &probe.skin,
            target.unit()?,
            target.lan_model.unwrap_or("Standard Hub"),
        )
        .map_err(|e| Stop::new("Could not verify this Hub", e.to_string()))?;
        return Ok(Ran::done(format!("at {}", target.address)));
    }
    let found = status::over_network(&host).map_err(|e| {
        // Try again mid-install: on its new system, before Harmony-NG, the Hub answers SSH only
        if target.resume
            && net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false)
        {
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
    let pro = cfg!(desktop_owner)
        && target.is_lan()
        && target.lan_model == Some("Pro 2400");
    let mut ran = check_at(&target.address, !pro)?;
    if pro {
        verify_version(
            ran.installed.as_ref().and_then(|v| v.version.as_deref()),
            hng_core::release::stable::PRO_VERSION,
        )?;
    }
    // A protected or still-starting RF service must never fail a completed Hub install.
    if let Some(hub) = &mut ran.installed {
        hub.remote_notice = check_touchscreens(&target.address);
    }
    Ok(ran)
}

fn check_touchscreens(address: &str) -> Option<crate::remotes::FirmwareNotice> {
    let response = net::get(
        &Host::parse(address).ok()?,
        net::API_PORT,
        hng_core::hub::remotes::api::rf_status().path,
        Duration::from_secs(2),
    )
    .ok()?;
    touchscreen_notice(response.status, &response.body)
}

fn touchscreen_notice(status: u16, body: &[u8]) -> Option<crate::remotes::FirmwareNotice> {
    use hng_core::hub::remotes::{api, Remotes};
    let status = api::read(status, body).ok()?;
    let mut list = Remotes::default();
    list.apply_rf_status(&status);
    crate::remotes::firmware_notice(&list)
}

/// Harmony-NG answers at `address`: its version and web UI.
pub(crate) fn check_at(address: &str, deployed: bool) -> Result<Ran, Stop> {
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
    if deployed {
        let folder =
            backup::harmony_folder().ok_or_else(|| files_stop("Release folder not found"))?;
        let expected = deploy::Payload::in_folder(&folder)
            .version()
            .ok_or_else(|| files_stop("The release has no version"))?;
        verify_version(found.version.as_deref(), &expected)?;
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
            remote_notice: None,
        }),
        setup: None,
        relocated: None,
        unconfirmed: false,
    })
}

pub(crate) fn verify_version(actual: Option<&str>, expected: &str) -> Result<(), Stop> {
    if actual.map(|v| v.strip_prefix('v').unwrap_or(v)) != Some(expected) {
        return Err(Stop::new(
            "The new Hub version could not be confirmed",
            format!(
                "Setup expected {expected}. The Hub reported {}. Wait a minute and check again.",
                actual.unwrap_or("no version")
            ),
        ));
    }
    Ok(())
}

/// The touchscreen software in this package. It is released on its own: a newer Hub version says
/// nothing about it.
pub(crate) fn remote_version() -> &'static str {
    #[cfg(target_os = "android")]
    return hng_android_platform::handset::RELEASE;
    #[cfg(not(target_os = "android"))]
    include_str!("../assets/remote-version.txt").trim()
}

/// The Hub release in this package.
pub(crate) fn preview_version() -> &'static str {
    #[cfg(target_os = "android")]
    return hng_android_platform::handset::RELEASE;
    #[cfg(not(target_os = "android"))]
    include_str!("../assets/hub-version.txt").trim()
}

fn simulated(phase: Phase, target: &Target, progress: &mut dyn FnMut(String)) -> Result<Ran, Stop> {
    let (seconds, summary) = match phase {
        Phase::Network => (2, format!("at {}", target.address)),
        Phase::Key if cfg!(feature = "owner-setup") => (1, "existing key found".to_owned()),
        Phase::Root if cfg!(feature = "owner-setup") => (1, "owner access verified".to_owned()),
        Phase::Key => (1, "made".to_owned()),
        Phase::Root => (5, "SSH open".to_owned()),
        Phase::Backup => (4, "2.1 MB saved".to_owned()),
        Phase::System => (2, "Linux 6.18.65".to_owned()),
        Phase::Deploy => (
            5,
            match target.old_setup {
                OldSetup::Keep => {
                    format!("Harmony-NG {}, your setup brought in", preview_version())
                }
                OldSetup::StartFresh => format!("Harmony-NG {}, started fresh", preview_version()),
            },
        ),
        Phase::Check => (2, format!("version {}", preview_version())),
        other => return Err(not_an_install_phase(other)),
    };
    if phase == Phase::Root && !cfg!(feature = "owner-setup") {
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
        relocated: None,
        unconfirmed: false,
    })
}

/// The simulated Hub's answer to the check at the end.
pub(crate) fn check_simulated(address: &str) -> Ran {
    let version = preview_version();
    Ran {
        summary: format!("version {version}"),
        installed: Some(Installed {
            address: address.to_owned(),
            version: Some(version.to_owned()),
            web_ui: Some(format!("http://{address}:8089/")),
            remote_notice: None,
        }),
        setup: None,
        relocated: None,
        unconfirmed: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_check_accepts_only_a_readable_active_rf_slot() {
        let body = br#"{"slots":[{"slot":1,"active":true,"model":"ultimate_home"}]}"#;
        assert!(touchscreen_notice(200, body)
            .unwrap()
            .title
            .contains("Ultimate Home"));
        assert!(touchscreen_notice(401, body).is_none());
        assert!(touchscreen_notice(503, b"").is_none());
        assert!(touchscreen_notice(200, b"invalid").is_none());
        assert!(touchscreen_notice(200, br#"{"slots":[]}"#).is_none());
    }

    #[cfg(feature = "owner-setup")]
    #[test]
    fn missing_owner_key_stops_without_creating_files() {
        let dir = std::env::temp_dir().join(format!("hng-owner-empty-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let result = require_owner_key(&dir);
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        std::fs::remove_dir(&dir).unwrap();
        assert!(matches!(result, Err(stop) if stop.detail.contains("already accept")));
        assert_eq!(Phase::Key.title(), "Check your owner key");
        assert_eq!(Phase::Root.title(), "Verify access to the selected Hub");
    }

    #[test]
    fn check_requires_the_deployed_fork_version() {
        let version = preview_version();
        assert!(verify_version(Some(version), version).is_ok());
        assert!(verify_version(Some(&format!("v{version}")), version).is_ok());
        assert!(verify_version(Some("4.0.0"), version).is_err());
        assert!(verify_version(Some("4.0.1"), version).is_err());
        assert!(verify_version(None, version).is_err());
    }

    #[test]
    fn what_was_left_out_is_listed_beside_the_backups() {
        let folder = std::env::temp_dir().join(format!("hng-setup-{}", std::process::id()));
        assert_eq!(
            left_out_list(&folder.join(backup::BACKUP_DIR), "192.168.1.50", &[]),
            None
        );
        let list = left_out_list(
            &folder.join(backup::BACKUP_DIR),
            "192.168.1.50",
            &["one".into(), "two".into()],
        )
        .unwrap();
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
        let unit = UnitId::from_serial("12345678901234-123456").unwrap();
        std::fs::write(dir.join(backup::LATEST), b"unrelated").unwrap();
        assert!(!has_backup(&dir, unit));
        let parts = dir.join("10.0.0.9-20261211-090000");
        std::fs::create_dir_all(&parts).unwrap();
        for p in system::BACKUP_PARTS {
            std::fs::write(parts.join(format!("{p}.bin")), b"x").unwrap();
        }
        assert!(!has_backup(&dir, unit));
        let mut record = vec![0; 0x9000];
        record.extend_from_slice(b"harmony!\0\0\0\x06unitid\0\0\0\x1512345678901234-123456");
        std::fs::write(parts.join("mfg.bin"), record).unwrap();
        assert!(has_backup(&dir, unit));
        let matches = hng_core::hub::rollback::unit_backups(&dir, unit);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].dir, parts);
        assert!(!has_backup(
            &dir,
            UnitId::from_serial("12345678901234-123457").unwrap()
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reused_address_or_changed_address_is_not_the_selected_usb_hub() {
        let mut hub = crate::detect::simulated_hub(Some("Home".into()));
        let target = Target {
            medium: Medium::Usb,
            lan_model: None,
            unit: UnitId::from_serial("12345678901234-123456"),
            address: "192.168.1.50".into(),
            old_setup: OldSetup::Keep,
            resume: false,
            switched_618: false,
            relocated_hosts: None,
        };
        assert!(target.verify_usb(&hub).is_err());
        hub.unit = UnitId::from_serial("12345678901234-123457");
        assert!(target.verify_usb(&hub).is_err());
        hub.unit = target.unit;
        target.verify_usb(&hub).unwrap();
        hub.wifi.as_mut().unwrap().address = Some("192.168.1.51".into());
        assert!(target.verify_usb(&hub).is_err());
    }

    #[test]
    fn ssh_alone_cannot_identify_a_hub_even_on_retry() {
        struct Answer(Vec<u8>);
        impl ssh::Remote for Answer {
            fn exec(
                &mut self,
                _: &str,
                input: &[u8],
                _: Duration,
            ) -> Result<ssh::Output, SshError> {
                assert!(input.is_empty());
                Ok(ssh::Output {
                    status: Some(0),
                    stdout: self.0.clone(),
                    ..Default::default()
                })
            }
            fn exec_to(
                &mut self,
                _: &str,
                _: &mut dyn std::io::Write,
                _: Duration,
                _: &mut dyn FnMut(u64),
            ) -> Result<(Option<u32>, Vec<u8>), SshError> {
                unreachable!()
            }
            fn host(&self) -> &str {
                "192.168.1.50"
            }
        }
        let mut session = Answer(Vec::new());
        let target = Target {
            medium: Medium::Usb,
            lan_model: None,
            unit: UnitId::from_serial("12345678901234-123456"),
            address: "192.168.1.50".into(),
            old_setup: OldSetup::Keep,
            resume: true,
            switched_618: false,
            relocated_hosts: None,
        };
        assert!(target.verify_session(&mut session).is_err());
        session.0 = b"harmony!\0\0\0\x06unitid\0\0\0\x1512345678901234-123457".to_vec();
        assert!(target.verify_session(&mut session).is_err());
        *session.0.last_mut().unwrap() = b'6';
        target.verify_session(&mut session).unwrap();
    }

    #[test]
    fn lan_target_requires_matching_approval_and_verifies_ssh_identity() {
        let target = Target {
            medium: Medium::Lan,
            lan_model: Some("Pro 2400"),
            unit: UnitId::from_serial("12345678901234-123456"),
            address: "192.168.1.51".into(),
            old_setup: OldSetup::Keep,
            resume: true,
            switched_618: false,
            relocated_hosts: None,
        };
        assert!(target.is_lan());
        assert!(run(Backend::Usb, None, Phase::Backup, &target, &mut |_| {}).is_err());
    }

    #[test]
    fn nearby_lan_ips_orders_closest_private_siblings_first() {
        let ips = nearby_lan_ips(std::net::Ipv4Addr::new(192, 168, 1, 128));
        assert_eq!(ips.len(), 253);
        assert_eq!(
            &ips[..4],
            &[
                std::net::Ipv4Addr::new(192, 168, 1, 127),
                std::net::Ipv4Addr::new(192, 168, 1, 129),
                std::net::Ipv4Addr::new(192, 168, 1, 126),
                std::net::Ipv4Addr::new(192, 168, 1, 130),
            ]
        );
        assert!(!ips.contains(&std::net::Ipv4Addr::new(192, 168, 1, 128)));
        assert!(!ips.contains(&std::net::Ipv4Addr::new(192, 168, 1, 0)));
        assert!(!ips.contains(&std::net::Ipv4Addr::new(192, 168, 1, 255)));
        assert!(nearby_lan_ips(std::net::Ipv4Addr::new(8, 8, 8, 8)).is_empty());
    }

    #[test]
    fn incomplete_release_stops_before_the_hub_is_opened() {
        let dir = std::env::temp_dir().join(format!("hng-files-{}", std::process::id()));
        let write = |name: &str, data: &[u8]| {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        };
        let mut elf = [0; 52];
        elf[..6].copy_from_slice(b"\x7fELF\x01\x02");
        elf[19] = 8;
        write(
            "kernel6/harmony-hub-flash.uImage",
            &[0x27, 0x05, 0x19, 0x56],
        );
        write("kernel6/harmony-hub-rootfs.sqfs", b"hsqs");
        write("kernel6/static/hub_util", &elf);
        for file in system::RESCUE_SCRIPTS {
            write(&format!("kernel6/{file}"), b"#!/bin/sh");
        }
        write("VERSION", b"4.0.0");
        write("www/index.html", b"<html>");
        write("scripts/init.sh", b"#!/bin/sh");
        write("scripts/rcS.local", b"#!/bin/sh");
        for name in deploy::REQUIRED_PROGRAMS {
            write(&format!("bin/{name}"), &elf);
        }
        assert!(validate_files(&dir).is_err());
        write("tools/bin/busybox", &elf);
        assert!(validate_files(&dir).is_err()); // no marker, unknown bundle
        write("bin/platform", b"v4");
        validate_files(&dir).unwrap();
        write("bin/hub_daemon", b"corrupt");
        assert!(validate_files(&dir).is_err());
        write("bin/hub_daemon", &elf);
        write("tools/bin/busybox", b"corrupt");
        assert!(validate_files(&dir).is_err());
        write("tools/bin/busybox", &elf);
        std::fs::remove_file(dir.join("kernel6/harmony-hub-rootfs.sqfs")).unwrap();
        assert!(validate_files(&dir).is_err());
        assert!(check_backup_dir(&dir.join("VERSION")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[ignore = "Opt-in USB and network status check with an unpacked release, no install"]
    fn check_selected_stock_hub_without_installing() {
        let address = std::env::var("HNG_TEST_ADDRESS").unwrap();
        let hub = status::over_usb().unwrap();
        let target = Target {
            medium: Medium::Usb,
            lan_model: None,
            unit: hub.unit,
            address,
            old_setup: OldSetup::Keep,
            resume: false,
            switched_618: false,
            relocated_hosts: None,
        };
        target.verify_usb(&hub).unwrap();
        preflight(&target).unwrap();
        let host = host(&target).unwrap();
        if net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap() {
            let setup = ssh_setup().unwrap();
            let mut session = ssh::Session::connect(&host, &setup.key, &setup.known_hosts).unwrap();
            target.verify_session(&mut session).unwrap();
            eprintln!("Existing SSH session matches the selected USB Hub");
        }
        let folder = backup::harmony_folder().unwrap();
        let payload = deploy::Payload::in_folder(&folder);
        let matches = hng_core::hub::rollback::unit_backups(
            &folder.join(backup::BACKUP_DIR),
            target.unit().unwrap(),
        );
        for entry in &matches {
            hng_core::hub::rollback::RollbackRequest::new(&entry.dir, &folder, false)
                .load()
                .expect("Saved partitions must pass the offline rollback checks");
        }
        eprintln!(
            "Release {:?}, platform {}, {} verified partition backups",
            payload.version(),
            payload.platform(),
            matches.len()
        );
        eprintln!("{}", find_on_network(&target).unwrap().summary);
    }
}
