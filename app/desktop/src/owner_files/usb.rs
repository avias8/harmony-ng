//! Desktop Setup remembers an explicit direct-cable approval only after
//! owner authentication and a successful factory read. No secrets or paths
//! are stored. The receipt can never authorize LAN or enroll a new SSH key.
use super::{revision, Files, Revision};
use crate::install;
use hng_core::{hub::unit_id::UnitId, hub_ssh::UsbIdentity, owner_key};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use crate::stock_backup::fixed_drive as private_path;

/// Only remember approvals in an owner-controlled folder. Do not follow
/// symlinks or automatically choose a private key readable by other users.
#[cfg(unix)]
fn private_path(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    // SAFETY: geteuid has no preconditions.
    let uid = unsafe { libc::geteuid() };
    path.is_absolute()
        && meta.uid() == uid
        && ((meta.is_dir() && meta.mode() & 0o022 == 0)
            || (meta.is_file() && meta.mode() & 0o077 == 0))
}

/// Some existing Setup installs have the private file but no .pub sidecar.
/// Never guess an unrelated SSH identity or generate a replacement.
pub(crate) fn standard_key(dir: &Path) -> Option<PathBuf> {
    let key = dir.join("harmony_owner_ed25519");
    (private_path(dir)
        && private_path(&key)
        && key.with_extension("pub").try_exists().ok() == Some(false)
        && revision(&key).is_some())
    .then_some(key)
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Approval {
    path: PathBuf,
    unit: String,
}

fn receipt(dir: &Path, pin: &str, file: Revision, hosts: Option<&Path>) -> PathBuf {
    let mut hash = Sha256::new();
    hash.update(pin.as_bytes());
    for n in [
        file.device,
        file.inode,
        file.changed.0 as u64,
        file.modified.0 as u64,
        file.length,
    ] {
        hash.update(n.to_le_bytes());
    }
    #[cfg(unix)]
    {
        hash.update(file.changed.1.to_le_bytes());
        hash.update(file.modified.1.to_le_bytes());
    }
    if let Some(hosts) = hosts {
        hash.update(hosts.as_os_str().as_encoded_bytes());
    }
    dir.join(format!("harmony_ng_usb_{:x}.trust", hash.finalize()))
}

fn location(id: &UsbIdentity, file: Revision, hosts: Option<&Path>) -> Option<PathBuf> {
    let dir = owner_key::ssh_dir().ok()?;
    if !private_path(&dir) {
        return None;
    }
    Some(receipt(&dir, &id.local_pin_id(), file, hosts))
}

fn read(path: PathBuf) -> Option<Approval> {
    if !private_path(&path) || revision(&path)?.length != 32 {
        return None;
    }
    let unit = std::fs::read_to_string(&path).ok()?;
    (unit.len() == 32 && unit.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(Approval { path, unit })
}

pub(crate) fn lookup(id: &UsbIdentity, key: &Path, hosts: Option<&Path>) -> Option<Approval> {
    if !private_path(key) {
        return None;
    }
    read(location(id, revision(key)?, hosts)?)
}

impl Approval {
    pub(crate) fn forget(&self) -> bool {
        read(self.path.clone()).as_ref() == Some(self) && std::fs::remove_file(&self.path).is_ok()
    }

    pub(crate) fn matches(&self, unit: UnitId) -> bool {
        self.unit == unit.fingerprint()
    }

    /// Recheck both the actual file selected for SSH and the saved approval
    /// after the UI's discovery snapshot. Never promote stale UI to consent.
    pub(crate) fn check(
        &self,
        id: &UsbIdentity,
        files: Files,
        hosts: Option<&Path>,
    ) -> Result<(), install::Stop> {
        if location(id, files.0, hosts).and_then(read).as_ref() == Some(self) {
            Ok(())
        } else {
            Err(install::Stop::new(
                "USB access changed",
                "Choose Look again to verify this Hub and the owner key.",
            ))
        }
    }
}

fn write(path: &Path, unit: UnitId) -> Option<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent()?).ok()?;
    temp.write_all(unit.fingerprint().as_bytes()).ok()?;
    temp.persist_noclobber(path).ok()?;
    Some(())
}

/// Storage failure only means the next visit will need confirmation again.
pub(crate) fn remember(id: &UsbIdentity, files: Files, hosts: Option<&Path>, unit: UnitId) {
    if let Some(path) = location(id, files.0, hosts) {
        let _ = write(&path, unit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recognize_the_existing_harmony_file_without_a_sidecar() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        std::fs::write(dir.join("id_ed25519"), "unrelated").unwrap();
        assert!(standard_key(dir).is_none());
        let path = dir.join("harmony_owner_ed25519");
        std::fs::write(&path, "example").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(standard_key(dir).is_none());
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert_eq!(standard_key(dir).as_ref(), Some(&path));
        std::fs::write(path.with_extension("pub"), "invalid").unwrap();
        assert!(standard_key(dir).is_none());
    }

    #[test]
    fn approval_survives_reopen_and_cannot_follow_a_different_key_or_unit() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let key = dir.join("owner");
        std::fs::write(&key, "dummy").unwrap();
        let file = revision(&key).unwrap();
        let path = receipt(dir, "usb-a", file, None);
        let unit = UnitId::from_serial("20200101000000-000001").unwrap();
        let other = UnitId::from_serial("20200101000000-000002").unwrap();
        assert!(read(path.clone()).is_none());
        write(&path, unit).unwrap();
        assert!(write(&path, other).is_none());
        let saved = read(path.clone()).unwrap();
        assert!(saved.matches(unit) && !saved.matches(other));
        assert!(read(receipt(dir, "usb-b", file, None)).is_none());
        assert!(read(receipt(dir, "usb-a", file, Some(&key))).is_none());
        std::fs::write(&key, "replaced").unwrap();
        assert!(read(receipt(dir, "usb-a", revision(&key).unwrap(), None)).is_none());
        std::fs::write(&path, "x".repeat(32)).unwrap();
        assert!(!saved.forget());
        assert!(read(path).is_none());
    }
}
