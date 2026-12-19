//! Read-only first, with a separate one-time consent for limited Hubs.
//! A verified backup never starts an installation on its own.
use super::*;
#[cfg(any(desktop_owner, all(test, not(feature = "upgrade-only"))))]
use hng_core::hub_ssh::SshError;
use hng_core::{
    hub::{
        status,
        stock_export::{self as export, fixture, Receipt},
        unit_id::UnitId,
    },
    hub_ssh as ssh,
};
use install::Stop;
use std::path::{Path, PathBuf};

#[cfg(desktop_owner)]
mod compat;
#[cfg(not(any(target_os = "android", feature = "upgrade-only")))]
pub(crate) mod lan;

const TRUST_MISSING: &str = "No trusted Hub record";
const TRUST_SELECTED: &str = "Trusted-hosts file selected";
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rehearsal {
    Files(fixture::Case),
    ChooseTrust,
    #[cfg(any(desktop_owner, target_os = "android"))]
    SlowRead,
    #[cfg(desktop_owner)]
    MissingCleanup,
}
#[derive(Clone)]
struct Selection {
    target: install::Target,
    backend: Backend,
    #[cfg(desktop_owner)]
    key: Option<PathBuf>,
    #[cfg(desktop_owner)]
    revision: Option<owner_files::Files>,
    hosts: Option<PathBuf>,
    rehearsal: Option<Rehearsal>,
}
impl Selection {
    #[cfg(desktop_owner)]
    fn owner_paths(&self) -> Result<(PathBuf, PathBuf), Stop> {
        let current = owner_files::files(self.key.as_deref(), self.hosts.as_deref())?;
        if self.revision != Some(current) || self.backend != Backend::Usb {
            return Err(Stop::new(
                "Owner files changed",
                "Start over and verify the owner key and trusted hosts again.",
            )
            .with_diagnostic(Diagnostic::OwnerFiles));
        }
        Ok((
            self.key.clone().ok_or_else(install::identity_stop)?,
            self.hosts.clone().ok_or_else(install::identity_stop)?,
        ))
    }
    fn matches(&self, current: &install::Target, backend: Backend) -> bool {
        let same_host = self.target.address == current.address
            || (current.relocated_hosts.is_some()
                && self.target.unit.is_some()
                && self.target.unit == current.unit);
        self.backend == backend
            && self.target.medium == current.medium
            && self.target.lan_model == current.lan_model
            && same_host
            && self.target.unit == current.unit
            && self.target.old_setup == current.old_setup
            && (backend == Backend::Simulated || current.unit.is_some())
    }
    fn unit(&self) -> Result<UnitId, Stop> {
        match self.backend {
            Backend::Usb => self.target.unit.ok_or_else(install::identity_stop),
            Backend::Simulated => Ok(fixture::unit()),
        }
    }
}

#[derive(Clone)]
pub(super) struct Saved {
    selected: Selection,
    receipt: Option<Receipt>,
    temporary: bool,
}

/// Constructed only in response to the Continue button, never by saving a file.
#[derive(Clone)]
pub(super) struct Approval(Saved);
impl Approval {
    #[cfg(desktop_owner)]
    pub(super) fn owner_paths(&self) -> Result<(PathBuf, PathBuf), Stop> {
        self.0.selected.owner_paths()
    }
    #[cfg(factory_install)]
    pub(super) fn has_owner_files(&self) -> bool {
        self.0.selected.revision.is_some()
    }
    pub(super) fn is_resumed_618(&self) -> bool {
        self.0.receipt.is_none()
    }
    pub(super) fn resumed_618(
        target: install::Target,
        backend: Backend,
        #[cfg(desktop_owner)] key: Option<PathBuf>,
        #[cfg(desktop_owner)] revision: Option<owner_files::Files>,
        hosts: Option<PathBuf>,
    ) -> Result<Self, Stop> {
        if !target.switched_618 || !target.is_lan() {
            return Err(install::identity_stop());
        }
        let selected = Selection {
            target,
            backend,
            #[cfg(desktop_owner)]
            key,
            #[cfg(desktop_owner)]
            revision,
            hosts,
            rehearsal: None,
        };
        #[cfg(desktop_owner)]
        if backend == Backend::Usb {
            selected.owner_paths()?;
        }
        Ok(Self(Saved {
            selected,
            receipt: None,
            temporary: false,
        }))
    }
    pub(super) fn matches(&self, target: &install::Target, backend: Backend) -> bool {
        self.0.selected.matches(target, backend)
    }
    /// The approved Hub's factory identity: its owner key is the one remembered for it.
    #[cfg(any(not(desktop_owner), factory_install))]
    pub(super) fn unit(&self) -> Option<UnitId> {
        self.0.selected.target.unit
    }
    pub(super) fn verify_file(&self, target: &install::Target) -> Result<(), Stop> {
        if !self.matches(target, self.0.selected.backend) {
            return Err(install::identity_stop());
        }
        match &self.0.receipt {
            Some(receipt) => receipt
                .verify(self.0.selected.unit()?)
                .map_err(backup_problem),
            None if target.switched_618 => Ok(()),
            None => Err(install::identity_stop()),
        }
    }
}

#[derive(Clone)]
pub(super) struct Failure {
    selected: Selection,
    stop: Stop,
}
pub(super) enum Page {
    Busy(Arc<Mutex<String>>),
    Cancelling(Arc<Mutex<String>>),
    Failed(Arc<Failure>),
    #[cfg(desktop_owner)]
    Limited(compat::Stage),
    Saved(Arc<Saved>),
    /// A preview can exercise both decisions without invoking any installer.
    PreviewComplete,
}

// Only closed categories go on the clipboard. Never copy Stop strings, SSH
// errors, file names, USB output or the saved path into a support report.
#[allow(dead_code)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Diagnostic {
    #[default]
    Preflight,
    TrustMissing,
    TrustChanged,
    OwnerKey,
    OwnerRejected,
    Connection,
    Export(export::Error),
    #[cfg(any(desktop_owner, all(test, unix)))]
    OwnerFiles,
    Temporary(export::temporary::Problem),
    CleanupUnconfirmed(export::temporary::Problem),
    VerifiedCleanupUnconfirmed,
}

impl Diagnostic {
    // Only fixed labels may leave the app. A new failure variant must be
    // reviewed here before it can enter a support report, even if it carries data.
    fn report(self) -> String {
        fn export_code(error: export::Error) -> &'static str {
            use export::Error::*;
            match error {
                Connection => "Connection",
                Identity => "Identity",
                Folders => "Folders",
                Tools => "Tools",
                Metadata => "Metadata",
                Unsupported => "Unsupported",
                Enumeration => "Enumeration",
                FileMetadata => "FileMetadata",
                ArchiveRead => "ArchiveRead",
                Read => "Read",
                Changed => "Changed",
                Archive => "Archive",
                Digest => "Digest",
                Local => "Local",
            }
        }
        fn helper_code(problem: export::temporary::Problem) -> String {
            use export::temporary::Problem::*;
            match problem {
                Bundle => "Bundle".into(),
                Storage => "Storage".into(),
                Reservation => "Reservation".into(),
                Transfer => "Transfer".into(),
                Readback => "Readback".into(),
                Permissions => "Permissions".into(),
                Probe => "Probe".into(),
                Backup(error) => format!("Backup({})", export_code(error)),
            }
        }
        let code: String = match self {
            Self::Preflight => "Preflight".into(),
            Self::TrustMissing => "TrustMissing".into(),
            Self::TrustChanged => "TrustChanged".into(),
            Self::OwnerKey => "OwnerKey".into(),
            Self::OwnerRejected => "OwnerRejected".into(),
            Self::Connection => "Connection".into(),
            Self::Export(error) => format!("Export({})", export_code(error)),
            #[cfg(any(desktop_owner, all(test, unix)))]
            Self::OwnerFiles => "OwnerFiles".into(),
            Self::Temporary(problem) => format!("Temporary({})", helper_code(problem)),
            Self::CleanupUnconfirmed(problem) => format!("CleanupUnconfirmed({})", helper_code(problem)),
            Self::VerifiedCleanupUnconfirmed => "VerifiedCleanupUnconfirmed".into(),
        };
        format!(
            "Harmony-NG Setup {} / {} {} / stock backup / {code}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
        )
    }

    pub(super) fn button(self, cx: &mut Context<Setup>) -> AnyElement {
        secondary_button(
            "copy-backup-diagnostic",
            "Copy diagnostic details",
            cx,
            move |_, _, cx| {
                #[cfg(target_os = "android")]
                {
                    let _ = cx;
                    hng_android_platform::hint(if hng_android_platform::copy(&self.report()) {
                        "Diagnostic details copied"
                    } else {
                        "Clipboard unavailable"
                    });
                }
                #[cfg(not(target_os = "android"))]
                cx.write_to_clipboard(ClipboardItem::new_string(self.report()))
            },
        )
        .into_any_element()
    }
}

#[cfg(any(desktop_owner, all(test, not(feature = "upgrade-only"))))]
fn access_problem(error: &SshError) -> Stop {
    match error {
        SshError::KnownHostsFile{..}=>Stop::new(TRUST_MISSING,
            "Choose the existing known_hosts file you used to connect to this Hub. Setup won’t add or replace a key."),
        SshError::HostKeyChanged{..}=>Stop::new("The Hub’s SSH identity changed",
            "Stop here. Confirm the selected Hub and its trusted record before retrying. Don’t remove the old entry."),
        SshError::Key{..}=>Stop::new("Cannot read the owner key",
            "Use the original unencrypted OpenSSH private key. A .pub or PuTTY .ppk file won’t work."),
        SshError::NotAuthorized{..}=>Stop::new("Owner access wasn’t accepted",
            "Use the computer and existing owner key authorized for this Hub. Setup won’t change access."),
        _=>Stop::new("The SSH connection stopped",
            "Keep USB connected, check the Hub’s network and wait for it to finish starting. Then retry."),
    }.with_diagnostic(match error {
        SshError::KnownHostsFile { .. } => Diagnostic::TrustMissing,
        SshError::HostKeyChanged { .. } => Diagnostic::TrustChanged,
        SshError::Key { .. } => Diagnostic::OwnerKey,
        SshError::NotAuthorized { .. } => Diagnostic::OwnerRejected,
        _ => Diagnostic::Connection,
    })
}
fn backup_problem(error: export::Error) -> Stop {
    use export::Error as E;
    let title = match error {
        E::Connection => "The SSH connection stopped",
        E::Identity => "The selected Hub changed",
        E::Folders => "Check the Logitech Hub",
        E::Tools => "No supported way to copy the settings",
        E::Metadata => "The Hub couldn’t provide file metadata",
        E::Unsupported => "Some files can’t be copied safely",
        E::Enumeration => "Couldn’t list all the settings",
        E::FileMetadata => "Couldn’t read the settings file details",
        E::ArchiveRead => "The Hub couldn’t create the archive",
        E::Read => "Couldn’t read all the settings",
        E::Changed => "The settings changed",
        E::Archive => "The archive is incomplete",
        E::Digest => "The backup could not be verified",
        E::Local => "Couldn’t save the archive here",
    };
    let detail=match error {
        E::Tools=>"The Hub couldn’t create a TAR and Setup couldn’t read the full file list and metadata. No tool was uploaded. Keep the Hub on Logitech firmware.".to_owned(),
        E::Metadata=>"Setup couldn’t verify the file metadata needed to build a complete archive. Check the backup tools supported by this firmware. Nothing was installed.".to_owned(),
        E::Archive=>"Setup needs a readable /data folder and a complete /cache folder. An empty cache must be confirmed on the Hub.".to_owned(),
        E::Digest=>"Check that the TAR and its SHA-256 file are still together and unchanged. Retry to make a new backup.".to_owned(),
        E::Connection=>"Keep USB connected and check Wi-Fi. Wait for the Hub to finish starting, then retry.".to_owned(),
        _=>error.to_string()
    };
    Stop::new(title, detail).with_diagnostic(Diagnostic::Export(error))
}

/// The BusyBox of the extracted download, or the developer override. Never
/// None for a complete download: [`hng_core::hub::backup::packaged_folder`]
/// accepts a `Hub files` folder only when `tools/bin/busybox` is in it.
#[cfg(any(not(desktop_owner), factory_install))]
fn bundled_busybox() -> Option<PathBuf> {
    hng_core::hub::backup::find_stock_busybox(hng_core::hub::backup::harmony_folder().as_deref())
}

#[cfg(any(not(desktop_owner), factory_install, test))]
fn missing_busybox() -> Stop {
    Stop::new("Setup’s backup tool is missing",
        "This Hub’s original software can’t back up its own settings, so Setup brings a backup tool in Hub files. Extract the whole Setup ZIP into an empty folder, open Setup from there and retry. Nothing was installed.")
        .with_diagnostic(Diagnostic::Temporary(export::temporary::Problem::Bundle))
}

/// Never continue after a temporary-tool failure, even with a verified archive.
#[cfg(any(not(desktop_owner), factory_install, test))]
fn helper_problem(failure: export::temporary::Failure) -> Stop {
    use export::temporary::{Failure, Problem};
    match failure {
        Failure::SavedWithoutCleanup { .. } => Stop::new("Backup verified • removal unconfirmed",
            "Your settings were saved, but Setup couldn’t confirm it removed its backup tool from the Hub’s memory. Unplug the Hub for 10 seconds before retrying. Nothing was installed.")
            .with_diagnostic(Diagnostic::VerifiedCleanupUnconfirmed),
        Failure::CleanupUnconfirmed(problem) => Stop::new("Tool removal unconfirmed",
            format!("{problem} A temporary file may remain in Hub memory. Unplug the Hub for 10 seconds before retrying. Nothing was installed."))
            .with_diagnostic(Diagnostic::CleanupUnconfirmed(problem)),
        Failure::Failed(Problem::Backup(error)) => backup_problem(error)
            .with_diagnostic(Diagnostic::Temporary(Problem::Backup(error))),
        Failure::Failed(problem) => Stop::new("Backup stopped",
            format!("{problem} Check the Hub and the extracted Setup folder, then retry. Nothing was installed."))
            .with_diagnostic(Diagnostic::Temporary(problem)),
    }
}

#[cfg(windows)]
pub(super) fn fixed_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::{
        Storage::FileSystem::GetDriveTypeW, System::WindowsProgramming::DRIVE_FIXED,
    };
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    // SAFETY: root holds a NUL-terminated UTF-16 drive root for this call.
    path.is_absolute() && unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
}

/// Always choose a private application data directory, never the working
/// directory, Downloads, or a Parallels share containing the unzipped app.
pub(super) fn private_root() -> Result<PathBuf, Stop> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base =
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(target_os = "linux")]
    let base = crate::linux::backup_path();
    #[cfg(target_os = "android")]
    let base = hng_android_platform::files();
    backup_root(base)
}

fn backup_root(base: Option<PathBuf>) -> Result<PathBuf, Stop> {
    let base = base
        .filter(|p| p.is_absolute())
        .ok_or_else(|| backup_problem(export::Error::Local))?;
    #[cfg(windows)]
    if !fixed_drive(&base) {
        return Err(backup_problem(export::Error::Local));
    }
    if base.components().any(|p| {
        p.as_os_str()
            .to_string_lossy()
            .to_ascii_lowercase()
            .starts_with("onedrive")
    }) {
        return Err(backup_problem(export::Error::Local));
    }
    Ok(base.join("Harmony-NG").join("Backups").join("Logitech"))
}

fn checked_session(selection: &Selection) -> Result<ssh::Session, Stop> {
    if selection.backend != Backend::Usb {
        return Err(install::identity_stop());
    }
    if !selection.target.is_lan() {
        selection
            .target
            .verify_usb(&status::over_usb().map_err(|e| install::usb_stop(&e))?)?;
    }
    let host = install::host_at(&selection.target.address)?;
    #[cfg(all(desktop_owner, not(factory_install)))]
    let mut session = {
        let (private, trusted_file) = selection.owner_paths()?;
        let session = ssh::Session::connect_trusted(&host, &private, trusted_file.as_path())
            .map_err(|e| access_problem(&e))?;
        selection.owner_paths()?;
        session
    };
    #[cfg(factory_install)]
    let mut session = if selection.revision.is_some() {
        let (private, trusted_file) = selection.owner_paths()?;
        let session =
            ssh::Session::connect_trusted_or_relocated(&host, &private, trusted_file.as_path())
                .map_err(|e| access_problem(&e))?;
        selection.owner_paths()?;
        session
    } else {
        let key = usb_owner_key(selection)
            .map_err(|e| Stop::new("This computer's key cannot be prepared", format!("{e}.")))?;
        let known_hosts = selection
            .hosts
            .clone()
            .or_else(ssh::known_hosts_file)
            .ok_or_else(|| {
                Stop::new(
                    "This computer has no home folder for SSH",
                    "The Hub's SSH key is recorded in .ssh of your home folder, and there is none.",
                )
            })?;
        usb_connect(selection, &host, &key.private_path, &known_hosts)?
    };
    #[cfg(not(desktop_owner))]
    let mut session = {
        let key = usb_owner_key(selection)
            .map_err(|e| Stop::new("This computer's key cannot be prepared", format!("{e}.")))?;
        let known_hosts = selection
            .hosts
            .clone()
            .or_else(ssh::known_hosts_file)
            .ok_or_else(|| {
                Stop::new(
                    "This computer has no home folder for SSH",
                    "The Hub's SSH key is recorded in .ssh of your home folder, and there is none.",
                )
            })?;
        usb_connect(selection, &host, &key.private_path, &known_hosts)?
    };
    if selection.target.is_lan() {
        let expected = selection.unit()?;
        if selection.target.lan_model == Some("Pro 2400") {
            session.bind_stock_lan(expected);
        }
        if UnitId::from_session(&mut session).map_err(|e| install::ssh_stop(&e))? != Some(expected)
        {
            return Err(install::identity_stop());
        }
    }
    Ok(session)
}

/// Root a stock Hub over LAN if port 22 is closed, wait for SSH (no reboot), and
/// verify its factory identity over the resulting SSH session.
#[cfg(any(not(desktop_owner), factory_install))]
fn prepare_lan_session(
    selection: &Selection,
    progress: &Arc<Mutex<String>>,
) -> Result<ssh::Session, Stop> {
    use hng_core::hub::lan_root::{self, Error as LanErr, Stage as LanStage};
    use hng_core::net;

    let set_progress = |msg: String| {
        *progress.lock().unwrap_or_else(|e| e.into_inner()) = msg;
    };
    let unit = selection.unit()?;
    let expected_model = selection.target.lan_model.unwrap_or("Standard Hub");
    let host = install::host_at(&selection.target.address)?;
    let key = hng_core::owner_key::ssh_dir()
        .and_then(|dir| hng_core::owner_key::find_or_create(&dir))
        .map_err(|e| Stop::new("This computer's key cannot be made", format!("{e}.")))?;
    let known_hosts = selection
        .hosts
        .clone()
        .or_else(ssh::known_hosts_file)
        .ok_or_else(|| {
            Stop::new(
                "This computer has no home folder for SSH",
                "The Hub's SSH key is recorded in .ssh of your home folder, and there is none.",
            )
        })?;

    if !net::port_open(&host, lan_root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false) {
        let mut last = None;
        lan_root::root_over_lan(&host, unit, expected_model, &key.public, &mut |stage| {
            let words = match stage {
                LanStage::Connecting => "Connecting to Hub over LAN".to_owned(),
                LanStage::Probing => "Verifying Hub identity and model".to_owned(),
                LanStage::Arming => "Arming SSH access on the Hub".to_owned(),
                LanStage::Staging { sent, total } => {
                    format!("Opening Hub for SSH, {}%", sent * 100 / total.max(1))
                }
                LanStage::Triggering => "Starting SSH on the Hub".to_owned(),
                LanStage::WaitingForSsh => "Waiting for SSH on port 22".to_owned(),
            };
            if last.as_ref() != Some(&words) {
                set_progress(words.clone());
                last = Some(words);
            }
        })
        .map_err(|e| match e {
            LanErr::SerialMismatch | LanErr::ModelMismatch { .. } | LanErr::UnsupportedModel(_) => {
                Stop::new("Could not verify this Hub", e.to_string())
            }
            other => Stop::new("Could not open the Hub over LAN", other.to_string()),
        })?;
    }

    set_progress("Connecting to Hub over SSH".to_owned());
    let mut session = ssh::Session::connect(&host, &key.private_path, &known_hosts)
        .map_err(|e| install::ssh_stop(&e))?;
    if UnitId::from_session(&mut session).map_err(|e| install::ssh_stop(&e))? != Some(unit) {
        return Err(install::identity_stop());
    }
    Ok(session)
}

/// The owner key for the selected USB Hub: the one remembered for it, else the newest
/// `harmony_owner` key (made when there is none).
#[cfg(any(not(desktop_owner), factory_install))]
fn usb_owner_key(
    selection: &Selection,
) -> Result<hng_core::owner_key::OwnerKey, hng_core::owner_key::KeyFileError> {
    let device = selection.target.unit.map(hng_core::owner_key::Device::hub);
    hng_core::owner_key::find_or_create_for(&hng_core::owner_key::ssh_dir()?, device.as_ref())
}

/// In full (non-`owner-setup`) builds, a factory/stock Hub does not have SSH open yet.
/// Ensure this computer's owner key exists, root the selected USB Hub if port 22 is closed,
/// wait for SSH after the reboot, and connect (recording the host key on first login).
#[cfg(any(not(desktop_owner), factory_install))]
fn prepare_usb_session(
    selection: &Selection,
    progress: &Arc<Mutex<String>>,
) -> Result<ssh::Session, Stop> {
    use hng_core::hub::root::{self, RootError, SshWait, Stage};
    use hng_core::net;

    if selection.backend != Backend::Usb {
        return Err(install::identity_stop());
    }
    let set_progress = |msg: String| {
        *progress.lock().unwrap_or_else(|e| e.into_inner()) = msg;
    };
    let host = install::host_at(&selection.target.address)?;
    let key = usb_owner_key(selection)
        .map_err(|e| Stop::new("This computer's key cannot be made", format!("{e}.")))?;
    let known_hosts = selection
        .hosts
        .clone()
        .or_else(ssh::known_hosts_file)
        .ok_or_else(|| {
            Stop::new(
                "This computer has no home folder for SSH",
                "The Hub's SSH key is recorded in .ssh of your home folder, and there is none.",
            )
        })?;

    if !net::port_open(&host, root::SSH_PORT, Duration::from_secs(2)).unwrap_or(false) {
        let opened = hng_core::usb::device::open_hub().map_err(|e| install::usb_stop(&e))?;
        let mut client = hng_core::usb::client::Client::new(opened.transport);
        selection.target.verify_usb(
            &status::read(opened.model, &mut client).map_err(|e| install::usb_stop(&e))?,
        )?;
        let mut last = None;
        root::root(opened.model, &mut client, &key.public, true, &mut |stage| {
            let words = match stage {
                Stage::Staging { sent, total } => {
                    format!("Opening Hub for SSH, {}%", sent * 100 / total.max(1))
                }
                Stage::Arming => "Arming SSH boot trigger".to_owned(),
                Stage::Restarting => "Restarting Hub".to_owned(),
            };
            if last.as_ref() != Some(&words) {
                set_progress(words.clone());
                last = Some(words);
            }
        })
        .map_err(|e| match e {
            RootError::HarmonyNg => Stop::new(
                "This Hub runs Harmony-NG already",
                "There is nothing to install. Go back and choose Upgrade Harmony-NG.",
            ),
            RootError::Unknown => Stop::new(
                "The Hub's answer is not the stock firmware's",
                "Unplug it, plug it in again and start over.",
            ),
            RootError::Refused { .. } => Stop::new(
                "The Hub did not take the SSH server",
                format!(
                    "{e}. Nothing was armed, so the Hub restarts as it was. Unplug it, plug it in again and try again."
                ),
            ),
            RootError::Usb(usb) => install::usb_stop(&usb),
        })?;

        set_progress("Waiting for SSH after restart, up to two minutes".to_owned());
        let wait = root::wait_for_ssh(&host).map_err(|e| {
            Stop::new(
                "This computer lost the Hub after its restart",
                format!("{e}. Check that this computer is still on the Hub's network."),
            )
        })?;
        match wait {
            SshWait::Up => {}
            SshWait::NeverWentDown => {
                return Err(Stop::new(
                    "The Hub did not restart",
                    format!(
                        "Port 22 at {} stayed open. Unplug the Hub, plug it in again and try again.",
                        selection.target.address
                    ),
                ));
            }
            SshWait::NotUp => {
                return Err(Stop::new(
                    "The Hub restarted, but SSH did not open",
                    "Give it a minute more and press Retry backup. If it stays closed, unplug the Hub, plug it in again and try again.",
                ));
            }
        }
    } else {
        selection
            .target
            .verify_usb(&status::over_usb().map_err(|e| install::usb_stop(&e))?)?;
    }

    set_progress("Connecting to Hub over SSH".to_owned());
    usb_connect(selection, &host, &key.private_path, &known_hosts)
}

/// Logs in to the selected USB Hub with `key`, else with another owner key on this computer
/// (a Hub opened earlier from another key); the key it takes is remembered for it.
#[cfg(any(not(desktop_owner), factory_install))]
fn usb_connect(
    selection: &Selection,
    host: &hng_core::net::Host,
    key: &std::path::Path,
    known_hosts: &std::path::Path,
) -> Result<ssh::Session, Stop> {
    let others = hng_core::owner_key::ssh_dir()
        .map(|dir| hng_core::owner_key::candidates(&dir))
        .unwrap_or_default();
    let keys = std::iter::once(key.to_owned()).chain(others);
    let (session, used) = hng_core::owner_key::try_keys(keys, |key| {
        ssh::Session::connect(host, key, known_hosts)
    })
    .map_err(|e| install::ssh_stop(&e))?;
    if let Some(unit) = selection.target.unit {
        install::remember_key(&hng_core::owner_key::Device::hub(unit), &used);
    }
    Ok(session)
}

#[cfg(desktop_owner)]
pub(super) fn check_owner(
    target: install::Target,
    key: Option<PathBuf>,
    hosts: Option<PathBuf>,
) -> Result<owner_files::Files, Stop> {
    let revision = owner_files::files(key.as_deref(), hosts.as_deref())?;
    let selection = Selection {
        target,
        backend: Backend::Usb,
        key,
        hosts,
        revision: Some(revision),
        rehearsal: None,
    };
    let mut session = checked_session(&selection)?;
    if selection.target.switched_618 {
        let unit = selection.unit()?;
        if UnitId::from_lan_session(&mut session).map_err(|e| install::ssh_stop(&e))? != Some(unit)
        {
            return Err(install::identity_stop());
        }
        let run = |s: &mut ssh::Session, cmd: &str| {
            ssh::Remote::exec(s, cmd, b"", Duration::from_secs(15))
                .map(|o| o.stdout_text().trim().to_owned())
                .map_err(|e| install::ssh_stop(&e))
        };
        let kernel = run(&mut session, "uname -r")?;
        let mtd = run(&mut session, "cat /proc/mtd")?;
        if hng_core::hub::system::detect_mode(&kernel, &mtd).ok()
            != Some(hng_core::hub::system::Mode::Current)
        {
            return Err(Stop::new(
                "The Hub is not on Linux 6.18",
                "Go back and check this Hub again before continuing.",
            ));
        }
        let version = run(
            &mut session,
            "[ -x /data/harmony/init.sh ] && cat /data/harmony/VERSION 2>/dev/null; true",
        )?;
        if !version.is_empty() {
            return Err(Stop::new(
                "This Hub runs Harmony-NG already",
                "Go back to the start screen and choose Update Hub.",
            ));
        }
        return Ok(revision);
    }
    export::verify_selected(&mut session, selection.unit()?).map_err(backup_problem)?;
    Ok(revision)
}

pub(super) fn demo_case(state: &str) -> Rehearsal {
    use fixture::Case::*;
    Rehearsal::Files(match state {
        #[cfg(any(desktop_owner, target_os = "android"))]
        "install-backup-cancel" => return Rehearsal::SlowRead,
        #[cfg(desktop_owner)]
        "install-backup-no-cleanup" => return Rehearsal::MissingCleanup,
        "install-backup-trust" => return Rehearsal::ChooseTrust,
        "install-backup-no-metadata" => NoMetadata,
        "install-backup-builtin" => SystemBusyBox,
        "install-backup-no-tar" => NoTar,
        "install-backup-no-find" => NoFind,
        "install-backup-no-tools" => NoTools,
        "install-backup-empty" => EmptyCache,
        "install-backup-interrupted" => Interrupted,
        "install-backup-missing" => MissingRoot,
        "install-backup-truncated" => Truncated,
        _ => Good,
    })
}
#[cfg(not(target_os = "android"))]
fn reveal_label() -> &'static str {
    if cfg!(windows) {
        "Show in File Explorer"
    } else if cfg!(target_os = "macos") {
        "Show in Finder"
    } else {
        "Show in folder"
    }
}

fn progress_text(
    progress: &Arc<Mutex<String>>,
    temporary: bool,
) -> impl FnMut(export::Progress) + '_ {
    let mut last = None;
    move |stage| {
        use export::{Method, Progress::*};
        let msg = match stage {
            Checking if temporary => "Rechecking the selected Hub and settings folders".into(),
            Temporary(step) => {
                use export::temporary::Step;
                match step {
                    Step::Bundle => "Verifying the bundled BusyBox checksum",
                    Step::Storage => "Checking temporary storage in Hub RAM",
                    Step::Reservation => "Reserving a new file in Hub RAM",
                    Step::Transfer => "Copying BusyBox to Hub RAM",
                    Step::Readback => "Comparing the transferred tool with the bundled copy",
                    Step::Permissions => "Setting permissions on the verified tool",
                    Step::Probe => "Testing TAR on the Hub",
                    Step::Cleanup => "Removing BusyBox and confirming removal",
                }
                .into()
            }
            Checking => "Checking Hub identity and settings folders".into(),
            CheckingTools => "Checking available backup tools".into(),
            CheckingFiles => "Checking files for a local archive".into(),
            Copying(method, bytes) => {
                let tenth = bytes * 10 / 1_048_576;
                if last == Some(tenth) {
                    return;
                }
                last = Some(tenth);
                let what = if method == Method::ComputerArchive {
                    "Creating the TAR on this device"
                } else {
                    "Reading the Hub’s TAR"
                };
                format!("{what}  ·  {:.1} MiB", tenth as f64 / 10.)
            }
            Verifying => "Reading back the TAR and checking /cache and /data".into(),
            Checksum => "Verifying the saved archive and SHA-256 file".into(),
        };
        *progress.lock().unwrap_or_else(|e| e.into_inner()) = msg;
    }
}

fn copy(selected: Selection, progress: &Arc<Mutex<String>>) -> Result<Page, Stop> {
    let unit = selected.unit()?;
    let mut notify = progress_text(progress, false);
    #[allow(unused_mut)]
    let mut temporary = false;
    let (result, session) = match selected.backend {
        Backend::Usb => {
            #[cfg(all(desktop_owner, not(factory_install)))]
            let mut remote = checked_session(&selected)?;
            #[cfg(factory_install)]
            let mut remote = if selected.target.is_lan() {
                prepare_lan_session(&selected, progress)?
            } else if selected.owner_paths().is_ok()
                && install::host_at(&selected.target.address)
                    .ok()
                    .and_then(|host| {
                        hng_core::net::port_open(
                            &host,
                            hng_core::hub::root::SSH_PORT,
                            Duration::from_secs(2),
                        )
                        .ok()
                    })
                    .unwrap_or(false)
            {
                checked_session(&selected)?
            } else {
                prepare_usb_session(&selected, progress)?
            };
            #[cfg(not(desktop_owner))]
            let mut remote = if selected.target.is_lan() {
                prepare_lan_session(&selected, progress)?
            } else {
                prepare_usb_session(&selected, progress)?
            };
            let dir = unit.backup_dir(&private_root()?);
            if selected.target.is_lan() && selected.target.lan_model == Some("Pro 2400") {
                export::verify_selected(&mut remote, unit).map_err(backup_problem)?;
                notify(export::Progress::Verifying);
                let mut prior = export::existing_archive(&dir, unit).map_err(backup_problem)?;
                if prior.is_none() {
                    if let Some(folder) = std::env::current_exe().ok().and_then(|exe| {
                        let dir = exe.parent()?;
                        // Legacy archives sit beside the .app, outside its signed bundle.
                        let root = if dir.ends_with("Contents/MacOS") {
                            dir.ancestors().nth(3)?
                        } else {
                            dir
                        };
                        Some(root.to_owned())
                    }) {
                        for file in ["golden_hub_backup.tar", "stock_hub_backup_latest.tar"] {
                            prior = export::adopt_legacy(&mut remote, unit, &folder.join(file), &dir)
                                .map_err(backup_problem)?;
                            if prior.is_some() {
                                break;
                            }
                        }
                    }
                }
                if let Some(receipt) = prior {
                    return Ok(Page::Saved(Arc::new(Saved {
                        selected,
                        receipt: Some(receipt),
                        temporary,
                    })));
                }
            }
            #[allow(unused_mut)]
            let mut result = export::export(&mut remote, unit, &dir, &mut notify);
            // This build opened the Hub itself, so the bundled BusyBox needs no
            // separate consent. It must come from the extracted download.
            #[cfg(any(not(desktop_owner), factory_install))]
            if let Err(reason) = result {
                if reason.can_offer_temporary() {
                    let Some(tool) = bundled_busybox() else {
                        return Err(missing_busybox());
                    };
                    let mut temp_notify = progress_text(progress, true);
                    let receipt = export::temporary::export_with_consent(
                        &mut remote,
                        unit,
                        &dir,
                        &tool,
                        &mut temp_notify,
                    )
                    .map_err(helper_problem)?;
                    temporary = true;
                    result = Ok(receipt);
                }
            }
            (result, Some(remote))
        }
        Backend::Simulated => {
            #[cfg(all(not(test), not(target_os = "android")))]
            let dir = std::env::temp_dir()
                .join("Harmony-NG Preview")
                .join("Simulated Hub");
            #[cfg(all(not(test), target_os = "android"))]
            let dir = private_root()?.join("Preview");
            #[cfg(test)]
            let dir = fixture_dir();
            let case=match selected.rehearsal {
                Some(Rehearsal::Files(case))=>case,
                Some(Rehearsal::ChooseTrust) if selected.hosts.is_none()=>return Err(Stop::new(TRUST_MISSING,
                    "Choose the existing known_hosts file you used to connect to this Hub. Setup won’t add or replace a key.")),
                Some(Rehearsal::ChooseTrust)=>fixture::Case::NoTar,
                #[cfg(desktop_owner)]
                Some(Rehearsal::MissingCleanup) => fixture::Case::NoTools,
                #[cfg(any(desktop_owner, target_os = "android"))]
                Some(Rehearsal::SlowRead) => {
                    // A cancellable simulated transfer on the background worker.
                    std::thread::sleep(Duration::from_millis(2400));
                    fixture::Case::Good
                }
                None=>fixture::Case::Good,
            };
            (fixture::capture(case, &dir, &mut notify), None)
        }
    };
    #[cfg(desktop_owner)]
    if let Err(reason) = result {
        if reason.can_offer_temporary() {
            return Ok(compat::offer(selected, reason, session));
        }
    }
    drop(session);
    let receipt = result.map_err(backup_problem)?;
    Ok(Page::Saved(Arc::new(Saved {
        selected,
        receipt: Some(receipt),
        temporary,
    })))
}

fn approve(
    saved: Saved,
    current: &install::Target,
    backend: Backend,
    resume: bool,
) -> Result<Approval, Stop> {
    if !saved.selected.matches(current, backend) {
        return Err(install::identity_stop());
    }
    let approval = Approval(saved);
    approval.verify_file(current)?;
    if backend == Backend::Usb && !resume {
        let mut remote = checked_session(&approval.0.selected)?;
        export::verify_selected(&mut remote, approval.0.selected.unit()?)
            .map_err(backup_problem)?;
    }
    Ok(approval)
}

impl Setup {
    pub(super) fn copying_stock(&self) -> bool {
        #[cfg(desktop_owner)]
        if matches!(
            self.stock_backup,
            Some(Page::Limited(compat::Stage::Working(_)))
        ) {
            return true;
        }
        matches!(self.stock_backup, Some(Page::Busy(_) | Page::Cancelling(_)))
    }

    pub(super) fn backup_target(&self) -> Option<install::Target> {
        if cfg!(feature = "upgrade-only")
            || self.flow != Some(Flow::Install)
            || self.step != INSTALL
            || self.install.running
            || self.missing_stock_key
        {
            return None;
        }
        #[cfg(desktop_owner)]
        if self.backend == Backend::Usb && !self.owner.install_ready() {
            return None;
        }
        let target = self.install_target()?;
        if self.lan_stock.is_some() {
            return Some(target);
        }
        let hub = self.found()?;
        if !matches!(hub.system, System::Stock { .. }) {
            return None;
        }
        if self.backend == Backend::Usb
            && (target.unit.is_none()
                || (cfg!(any(target_os = "linux", target_os = "android"))
                    && !hub.standard_stock_hub()))
        {
            return None;
        }
        Some(target)
    }

    pub(super) fn begin_resumed_618_install(&mut self, cx: &mut Context<Self>) {
        if self.stock_backup.is_some() {
            return;
        }
        let Some(target) = self.backup_target().filter(|t| t.switched_618 && t.is_lan()) else {
            return;
        };
        #[cfg(desktop_owner)]
        let hosts = self.owner.hosts.clone();
        #[cfg(not(desktop_owner))]
        let hosts = if self.backend == Backend::Usb {
            ssh::known_hosts_file()
        } else {
            None
        };
        match Approval::resumed_618(
            target,
            self.backend,
            #[cfg(desktop_owner)]
            self.owner.key.clone(),
            #[cfg(desktop_owner)]
            self.owner.verified(),
            hosts,
        ) {
            Ok(approval) => self.start_confirmed_install(approval, cx),
            Err(stop) => {
                self.install.stop = Some(stop);
                cx.notify();
            }
        }
    }

    pub(super) fn begin_settings_backup(&mut self, cx: &mut Context<Self>) {
        if self.stock_backup.is_some() {
            return;
        }
        let Some(target) = self.backup_target() else {
            return;
        };
        if let Some(approval) = self
            .backup_approval
            .as_ref()
            .filter(|_| self.install.stop.is_some())
        {
            if approval.matches(&target, self.backend) {
                self.stock_backup = Some(Page::Saved(Arc::new(approval.0.clone())));
                cx.notify();
            }
            return;
        }
        #[cfg(desktop_owner)]
        let hosts = self.owner.hosts.clone();
        #[cfg(not(desktop_owner))]
        let hosts = if self.backend == Backend::Usb {
            ssh::known_hosts_file()
        } else {
            None
        };
        self.collect_settings(
            Selection {
                target,
                backend: self.backend,
                #[cfg(desktop_owner)]
                key: self.owner.key.clone(),
                #[cfg(desktop_owner)]
                revision: self.owner.verified(),
                hosts,
                rehearsal: self.backup_rehearsal,
            },
            cx,
        );
    }

    fn monitor_backup(&self, current: Arc<Mutex<String>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(275))
                .await;
            if !this
                .update(cx, |view, cx| {
                    if !view.backup_running(&current) {
                        return false;
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false)
            {
                return;
            }
        })
        .detach();
    }

    fn collect_settings(&mut self, selected: Selection, cx: &mut Context<Self>) {
        if self.copying_stock()
            || !self
                .backup_target()
                .is_some_and(|target| selected.matches(&target, self.backend))
        {
            return;
        }
        let progress = Arc::new(Mutex::new(
            if selected.target.is_lan() {
                if cfg!(factory_install) {
                    "Checking your Hub on the network"
                } else {
                    "Checking LAN and owner access"
                }
            } else if cfg!(feature = "owner-setup") {
                "Checking USB and existing owner access"
            } else if cfg!(factory_install) {
                "Checking your Hub and preparing backup"
            } else {
                "Checking USB and Hub SSH access"
            }
            .to_owned(),
        ));
        self.stock_backup = Some(Page::Busy(progress.clone()));
        cx.notify();
        self.monitor_backup(progress.clone(), cx);
        cx.spawn(async move |this, cx| {
            let selection = selected.clone();
            let shared = progress.clone();
            let result = cx
                .background_executor()
                .spawn(async move { copy(selection, &shared) })
                .await;
            let _ = this.update(cx, |view, cx| {
                if !view.accept_backup_result(&progress, cx) {
                    return;
                }
                let still_here = view
                    .backup_target()
                    .is_some_and(|t| selected.matches(&t, view.backend));
                view.stock_backup = Some(match result {
                    Ok(page) if still_here => page,
                    other => Page::Failed(Arc::new(Failure {
                        selected,
                        stop: other.err().unwrap_or_else(install::identity_stop),
                    })),
                });
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn cancel_backup(&mut self, cx: &mut Context<Self>) {
        if let Some(Page::Busy(id)) = &self.stock_backup {
            self.stock_backup = Some(Page::Cancelling(id.clone()));
            cx.notify();
        }
    }

    // Let the read-only worker close its files and USB session before starting
    // another journey. Even successful approval must be discarded on cancel.
    fn accept_backup_result(&mut self, id: &Arc<Mutex<String>>, cx: &mut Context<Self>) -> bool {
        if matches!(&self.stock_backup, Some(Page::Cancelling(p)) if Arc::ptr_eq(p, id)) {
            self.stock_backup = None;
            self.go_start(cx);
            return false;
        }
        self.backup_running(id)
    }

    fn backup_running(&self, id: &Arc<Mutex<String>>) -> bool {
        #[cfg(desktop_owner)]
        if let Some(Page::Limited(compat::Stage::Working(p))) = &self.stock_backup {
            return Arc::ptr_eq(p, id);
        }
        matches!(&self.stock_backup,Some(Page::Busy(p)) if Arc::ptr_eq(p,id))
    }
    fn retry_backup(&mut self, cx: &mut Context<Self>) {
        #[cfg(desktop_owner)]
        if let Some(Page::Limited(compat::Stage::Offer(request))) = &self.stock_backup {
            return self.collect_settings(request.selected.clone(), cx);
        }
        let Some(Page::Failed(f)) = &self.stock_backup else {
            return;
        };
        self.collect_settings(f.selected.clone(), cx);
    }

    fn choose_trust_file(&mut self, cx: &mut Context<Self>) {
        let Some(Page::Failed(previous)) = &self.stock_backup else {
            return;
        };
        if previous.stop.title != TRUST_MISSING && previous.stop.title != TRUST_SELECTED {
            return;
        }
        if self.backend == Backend::Simulated {
            if previous.selected.rehearsal != Some(Rehearsal::ChooseTrust) {
                return;
            }
            let mut selected = previous.selected.clone();
            // No picker, personal paths or trust records in the demonstration.
            selected.hosts = Some(PathBuf::from("fictional-record"));
            self.stock_backup = Some(Page::Failed(Arc::new(Failure {
                selected,
                stop: Stop::new(
                    TRUST_SELECTED,
                    "Retry to check the simulated record. No personal file was opened.",
                ),
            })));
            cx.notify();
        } else {
            // A real verified selection can only be changed at the USB step.
            #[cfg(not(any(desktop_owner, target_os = "android")))]
            {
                let previous = previous.clone();
                let choice = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Use existing trusted hosts".into()),
                });
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(paths))) = choice.await else {
                        return;
                    };
                    let [path] = paths.as_slice() else {
                        return;
                    };
                    let _ = this.update(cx, |view, cx| {
                        if !matches!(&view.stock_backup,Some(Page::Failed(f)) if Arc::ptr_eq(f,&previous)) {
                            return;
                        }
                        let mut selected = previous.selected.clone();
                        selected.hosts = Some(path.clone());
                        view.stock_backup = Some(Page::Failed(Arc::new(Failure {
                            selected,
                            stop: Stop::new(
                                TRUST_SELECTED,
                                "Retry to check this file against the Hub. No trust records were changed.",
                            ),
                        })));
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    // A queued click must belong to this exact checkpoint, even when a
    // retry reopens a backup at the same path for the same Hub.
    fn continue_displayed(&mut self, shown: &Arc<Saved>, cx: &mut Context<Self>) {
        if matches!(&self.stock_backup, Some(Page::Saved(now)) if Arc::ptr_eq(now, shown)) {
            self.continue_from_backup(cx);
        }
    }

    fn continue_from_backup(&mut self, cx: &mut Context<Self>) {
        let Some(Page::Saved(saved)) = &self.stock_backup else {
            return;
        };
        let saved = saved.as_ref().clone();
        let selected = saved.selected.clone();
        let Some(target) = self
            .backup_target()
            .filter(|target| selected.matches(target, self.backend))
        else {
            self.stock_backup = Some(Page::Failed(Arc::new(Failure {
                selected,
                stop: install::identity_stop(),
            })));
            cx.notify();
            return;
        };
        let backend = self.backend;
        let resume = self.install.stop.is_some()
            && self.backup_approval.as_ref().is_some_and(|prior| {
                prior.matches(&target, backend)
                    && prior.0.receipt.as_ref().map(Receipt::path)
                        == saved.receipt.as_ref().map(Receipt::path)
            })
            && self
                .install
                .phases
                .iter()
                .zip(PHASES)
                .any(|(s, p)| p == Phase::System && !matches!(s, PhaseState::Pending));
        let progress = Arc::new(Mutex::new(
            "Rechecking the saved file and selected Hub".to_owned(),
        ));
        self.stock_backup = Some(Page::Busy(progress.clone()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { approve(saved, &target, backend, resume) })
                .await;
            let _ = this.update(cx, |view, cx| {
                if !view.accept_backup_result(&progress, cx) {
                    return;
                }
                let still_here = view
                    .backup_target()
                    .is_some_and(|t| selected.matches(&t, view.backend));
                match result {
                    Ok(approval) if still_here => {
                        view.stock_backup = None;
                        if backend == Backend::Simulated && selected.rehearsal.is_some() {
                            view.stock_backup = Some(Page::PreviewComplete);
                        } else {
                            view.start_confirmed_install(approval, cx);
                        }
                    }
                    other => {
                        view.stock_backup = Some(Page::Failed(Arc::new(Failure {
                            selected,
                            stop: other.err().unwrap_or_else(install::identity_stop),
                        })))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn stock_backup_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let stop = |cx: &mut Context<Self>| {
            secondary_button("backup-stop", "Stop here", cx, |this, _, cx| {
                this.go_start(cx)
            })
            .into_any_element()
        };
        let narrow = self.narrow || self.remotes.viewport_h < 665.;
        match self.stock_backup.as_ref().expect("checkpoint page"){
            #[cfg(desktop_owner)]
            Page::Limited(stage)=>self.compat_view(stage, narrow, cx),
            Page::Busy(progress)=>step_layout(
                narrow,hub_illustration(HubLook::Working),"Checking your backup",
                if self.lan_stock.is_some() { "Keep Ethernet connected. Setup will pause before installation." } else { "Keep USB and Wi-Fi connected. Setup will pause before installation." },
                notice_card(theme::primary(),"Logitech settings",progress.lock().unwrap_or_else(|e|e.into_inner()).clone()),
                secondary_button("cancel-backup","Cancel installation",cx,|this,_,cx|this.cancel_backup(cx)),
            ).into_any_element(),
            Page::Cancelling(_)=>step_layout(
                narrow,hub_illustration(HubLook::Idle),"Installation cancelled",
                if self.lan_stock.is_some() { "Keep Ethernet connected until the current check finishes." } else { "Keep USB connected until the current check finishes." },
                hng_desktop::account_form::info("Setup will keep any completed backup and return to the start screen."),
                div(),
            ).into_any_element(),
            Page::Failed(problem)=>{
                let again=self.backup_target().is_some_and(|t|problem.selected.matches(&t,self.backend));
                let mut body=div().flex().flex_col().gap_3()
                    .child(notice_card(theme::warning(),problem.stop.title.clone(),problem.stop.detail.clone()));
                if problem.stop.title != TRUST_SELECTED {
                    body = body.child(div().flex().child(problem.stop.diagnostic.button(cx)));
                }
                if matches!(problem.stop.title.as_str(), TRUST_MISSING | TRUST_SELECTED)
                    && !(cfg!(desktop_owner) && self.backend==Backend::Usb) {
                    body=body.child(div().flex().child(secondary_button("backup-trust","Choose trusted-hosts file…",cx,|view,_,cx|view.choose_trust_file(cx))));
                }
                step_layout(narrow,hub_illustration(HubLook::Stopped),
                    if problem.stop.title==TRUST_SELECTED{"Ready to retry"}else{"Installation paused"},
                    "Setup needs a verified backup for this Hub. Earlier backups are safe. You can stop here.",
                    body,footer(Some(stop(cx)),primary_button("backup-retry","Retry backup",again,cx,|view,_,cx|view.retry_backup(cx))),
                ).into_any_element()
            }
            Page::Saved(saved)=>{
                let Some(r)=saved.receipt.as_ref() else {
                    return div().into_any_element();
                };
                let path=r.path().to_path_buf();
                let demo=saved.selected.backend==Backend::Simulated;
                let method=match r.method(){
                    export::Method::ExistingArchive=>"Existing backup verified",
                    export::Method::HubArchive if saved.temporary=>"Temporary backup utility · removal verified",
                    export::Method::HubArchive=>"TAR from the Hub",
                    export::Method::BusyBoxArchive=>"Built-in BusyBox on the Hub",
                    export::Method::ComputerArchive=>"TAR built on this device",
                };
                let dirs=if r.empty_cache(){"/data checked · /cache confirmed empty"}else{"/cache and /data checked"};
                let size=if r.bytes()<1_048_576 {format!("{} KiB",r.bytes().div_ceil(1024))}else{format!("{:.1} MiB",r.bytes() as f64/1_048_576.)};
                let summary=format!("{dirs}\n{method}  ·  {size}  ·  {} entries",r.entries());
                #[cfg(not(target_os = "android"))]
                let show = reveal_label();
                #[cfg(not(target_os = "android"))]
                let clipboard=path.to_string_lossy().into_owned();
                #[cfg(not(target_os="android"))]
                let location=div().flex().flex_col().gap_2()
                        .child(div().font_weight(FontWeight::MEDIUM).child(if demo{"Simulated file location"}else{"Saved on this computer"}))
                        .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::text_variant()).child(wrapped_path(&path)))
                        .child(div().flex().flex_wrap().gap_2()
                            .child(secondary_button("backup-reveal",show,cx,move|_,_,cx|cx.reveal_path(&path)))
                            .child(secondary_button("backup-copy-path","Copy path",cx,move|_,_,cx|cx.write_to_clipboard(ClipboardItem::new_string(clipboard.clone())))));
                #[cfg(target_os="android")]
                let location = {
                    let receipt = r.clone();
                    let unit = saved.selected.unit().ok();
                    div().flex().flex_col().gap_2()
                        .child(div().font_weight(FontWeight::MEDIUM).child(if demo { "Sample saved in this app" } else { "Saved privately in this app" }))
                        .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::text_variant()).child(wrapped_path(Path::new(path.file_name().unwrap_or_default()))))
                        .child("Uninstalling deletes app storage. A ZIP copy contains sensitive settings. Save it somewhere private.")
                        .child(secondary_button("backup-export","Save verified ZIP copy",cx,move|view,_,cx| {
                            if let Some(unit) = unit { view.export_settings(receipt.clone(), unit, cx); }
                        }))
                };
                let body=div().flex().flex_col().gap_3()
                    .child(notice_card(theme::live(),if demo{"Archive and SHA-256 verified"}else{"Owner access, archive and SHA-256 verified"},summary))
                    .child(div().flex().flex_col().p_4().rounded_lg().gap_2().bg(theme::card())
                        .child(location))
                    .child(div().text_size(px(14.)).line_height(px(20.)).text_color(theme::text_variant())
                        .child("Keep the TAR and its .sha256 file together in a private location. This copy covers settings. A full firmware recovery image is separate."));
                let ready=self.backup_target().is_some_and(|t|saved.selected.matches(&t,self.backend));
                // A second click in the location of Back up settings can only
                // stop the wizard. Never put install consent under that pointer.
                let shown = saved.clone();
                let next = ready.then(|| secondary_button(
                    "backup-continue", "Continue installation", cx,
                    move |view, _, cx| view.continue_displayed(&shown, cx),
                ).into_any_element());
                let address=&saved.selected.target.address;
                #[cfg(target_os="android")]
                let checkpoint = {
                    let action = match saved.selected.target.old_setup {
                        OldSetup::Keep => "Keep devices and activities",
                        OldSetup::StartFresh => "Start fresh without devices or activities",
                    };
                    if demo {
                        format!("Sample Hub at {address}. {action}. Stop here to keep the backup.")
                    } else {
                        format!("Install Harmony-NG {} on {address}. {action}. Keep power and USB connected. Stop here to save only the backup.", install::preview_version())
                    }
                };
                #[cfg(not(target_os="android"))]
                let checkpoint = if demo {
                    format!("Sample data from the simulated Hub at {address}. Stop here to keep the backup.")
                } else if cfg!(desktop_owner) && saved.selected.target.lan_model == Some("Pro 2400") {
                    format!("Settings saved for {address}. Continue to download signed Harmony-NG {} on this computer and install it over Ethernet. Keep the Hub powered.", hng_core::release::stable::PRO_VERSION)
                } else {
                    format!("Settings saved for {address}. Stop here to keep the backup, or continue to replace the Hub firmware. Keep the Hub powered.")
                };
                step_layout(narrow,hub_illustration(HubLook::Live),
                    if demo{"Preview backup verified"}else{"Backup complete"},
                    checkpoint,
                    body,footer(next,primary_button("backup-stop","Stop here",true,cx,|view,_,cx|view.go_start(cx))),
                ).into_any_element()
            }
            Page::PreviewComplete=>step_layout(
                narrow,hub_illustration(HubLook::Live),"Preview stopped before installation",
                "Setup rechecked the sample backup after you chose Continue. No hardware was contacted.",
                notice_card(theme::live(),"Confirmation received","The real installer was not started."),
                footer(None,primary_button("preview-finish","Done",true,cx,|this,_,cx|this.go_start(cx))),
            ).into_any_element()
        }
    }
}

/// Give narrow windows break opportunities without changing the actual path
/// passed to the file manager or copied to the clipboard.
pub(super) fn wrapped_path(path: &Path) -> String {
    let mut display = String::new();
    let mut count = 0;
    for c in path.to_string_lossy().chars() {
        display.push(c);
        count += 1;
        if matches!(c, '/' | '\\') || count >= 24 {
            display.push('\u{200b}');
            count = 0;
        }
    }
    display
}

// Each single-threaded GPUI test gets a private output directory. A parallel
// test must never race a preview that damages or deletes its own checksum.
#[cfg(test)]
fn fixture_dir() -> PathBuf {
    thread_local! {
        static DIR: tempfile::TempDir = tempfile::tempdir().expect("temporary fixture directory");
    }
    DIR.with(|dir| dir.path().to_owned())
}

#[cfg(all(test, not(feature = "upgrade-only")))]
mod tests;
