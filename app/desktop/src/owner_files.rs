//! Snapshot of the owner key or Keystore marker and trusted-hosts file used by
//! a USB backup. Both must still match throughout installation and reboot.
use super::install;
use std::{os::unix::fs::MetadataExt, path::Path};

// File identity and revision only. The SSH adapter is the only reader of secret bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Revision {
    device: u64,
    inode: u64,
    changed: (i64, i64),
    modified: (i64, i64),
    length: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Files(Revision, Revision);

pub(super) fn inspect(key: Option<&Path>, hosts: Option<&Path>) -> Result<Files, &'static str> {
    fn revision(path: &Path) -> Option<Revision> {
        let m = path.symlink_metadata().ok()?;
        (m.is_file() && m.len() > 0).then(|| Revision {
            device: m.dev(),
            inode: m.ino(),
            changed: (m.ctime(), m.ctime_nsec()),
            modified: (m.mtime(), m.mtime_nsec()),
            length: m.len(),
        })
    }
    let key = key.ok_or("Choose the private owner key already accepted by this Hub.")?;
    if key
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pub"))
    {
        return Err("Choose the private key without the .pub extension.");
    }
    let a = revision(key)
        .ok_or("Choose a readable, nonempty private key file, without a symbolic link.")?;
    let b = hosts
        .and_then(revision)
        .ok_or("Choose the existing known_hosts file containing this Hub’s trusted record.")?;
    if (a.device, a.inode) == (b.device, b.inode) {
        return Err("Choose two different files for the private key and trusted hosts.");
    }
    Ok(Files(a, b))
}

pub(super) fn files(key: Option<&Path>, hosts: Option<&Path>) -> Result<Files, install::Stop> {
    inspect(key, hosts).map_err(|reason| install::Stop::new("Check your owner files", reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_either_file_after_review_invalidates_the_pair() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("owner");
        let hosts = dir.path().join("known_hosts");
        let snapshot = || files(Some(&marker), Some(&hosts)).ok();
        assert!(snapshot().is_none());
        std::fs::write(&marker, "fixture id").unwrap();
        std::fs::write(&hosts, "fixture hosts").unwrap();
        for path in [&marker, &hosts] {
            let before = snapshot().unwrap();
            let replacement = dir.path().join("replacement");
            std::fs::copy(path, &replacement).unwrap();
            std::fs::rename(replacement, path).unwrap();
            assert!(snapshot().unwrap() != before);
            let before = snapshot().unwrap();
            std::fs::write(path, "changed").unwrap();
            assert!(snapshot().unwrap() != before);
        }
        std::fs::remove_file(&hosts).unwrap();
        std::os::unix::fs::symlink(&marker, &hosts).unwrap();
        assert!(snapshot().is_none());
    }
}
