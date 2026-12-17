//! The Bluetooth radio's settings files, put back from the owner's own backup.
//!
//! The CSR8811 radio starts only with a settings file (PSKEY) from the Logitech firmware. The
//! switch to the 6.18 system copies the files to the data partition ([`super::system`]); no
//! release contains them, so a factory reset after the install loses them and Bluetooth never
//! starts again. The `root.bin` the switch saved on the owner's computer still has them.
//!
//! There is one file for each hardware revision, and the Hub's `init.sh` picks one from the radio
//! and the Hub's hardware version. All that are missing go back, so the right one always does.
//! They hold nothing about one Hub (its Bluetooth address is added when the radio starts), so
//! the backup of another Hub of the same owner serves as well.
//!
//! Nothing on the Hub is replaced: a file that is there stays. The Hub's supervisor tries
//! Bluetooth again by itself, at most 80 seconds apart; [`restore`] waits for it.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use thiserror::Error;

use crate::hub::deploy::md5_hex;
use crate::hub::readiness::Snapshot;
use crate::hub::rollback;
use crate::hub::system::STOCK_FIRMWARE;
use crate::hub::unit_id::UnitId;
use crate::hub_ssh::{Remote, SshError};
use crate::squashfs::{Image, ImageError};

/// The root partition's image in a backup folder.
pub const ROOT_IMAGE: &str = "root.bin";
/// The Hub's root partition is 4 MiB. A little more is allowed, not any file.
const MAX_IMAGE: u64 = 16 * 1024 * 1024;
/// The real ones are 8 to 10 KB.
const MAX_PSKEY: usize = 64 * 1024;
/// Left free on the data partition.
const SPARE_KB: u64 = 64;
const QUICK: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_secs(5);
/// Two of the supervisor's longest waits, and the start of the radio.
const POLLS: u32 = 40;

/// Both, or the Hub is between two tries.
const RUNNING: &str =
    "[ -e /sys/class/bluetooth/hci0 ] && pidof hub_btstack >/dev/null 2>&1 && echo up; true";
/// Releases before 4.0.4 keep what they made without the settings file, and would load that.
const FORGET_PARTIAL: &str = "[ -e /sys/class/bluetooth/hci0 ] || rm -f /tmp/pskeys.psr; true";
const REASON: &str =
    "grep '^Bluetooth: ' /tmp/harmony-init.log 2>/dev/null | tail -n 1 | head -c 120; true";

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("{}: {error}", path.display())]
    Read {
        path: PathBuf,
        error: std::io::Error,
    },
    #[error("{}: {error}", path.display())]
    Image { path: PathBuf, error: ImageError },
    #[error("{}: {name} is not a Bluetooth settings file", path.display())]
    NotPskey { path: PathBuf, name: &'static str },
}

#[derive(Debug, Error)]
pub enum RestoreError {
    #[error(transparent)]
    Ssh(#[from] SshError),
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error("the Hub is installing an update. Wait until it finishes")]
    Updating,
    #[error("the Hub has {free_kb} KB of storage free and the files need {needed_kb} KB")]
    Storage { free_kb: u64, needed_kb: u64 },
    #[error("{name} could not be written on the Hub: {detail}")]
    Write { name: &'static str, detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Checking,
    Writing(&'static str),
    Starting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bluetooth {
    Running,
    /// Turned off in the Hub's settings.
    Off,
    /// Not in the time given; the last reason in the Hub's log.
    NotStarted(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    pub files: Vec<&'static str>,
    pub bluetooth: Bluetooth,
}

/// A settings file is text: comments, and lines such as `&01ea = 0001 c200`. A comment in the A06
/// one has a typographic apostrophe, so it is not all ASCII.
fn is_pskey(data: &[u8]) -> bool {
    std::str::from_utf8(data).is_ok()
        && !data.contains(&0)
        && data.len() <= MAX_PSKEY
        && data
            .split(|b| *b == b'\n')
            .any(|line| line.starts_with(b"&") && line.contains(&b'='))
}

/// The settings files `names` in a backup: its folder, or its `root.bin`.
pub fn read_backup(
    backup: &Path,
    names: &[&'static str],
) -> Result<Vec<(&'static str, Vec<u8>)>, BackupError> {
    let path = if backup.is_dir() {
        backup.join(ROOT_IMAGE)
    } else {
        backup.to_owned()
    };
    let read = |error| BackupError::Read {
        path: path.clone(),
        error,
    };
    let mut data = Vec::new();
    fs::File::open(&path)
        .map_err(read)?
        .take(MAX_IMAGE)
        .read_to_end(&mut data)
        .map_err(read)?;
    let bad = |error| BackupError::Image {
        path: path.clone(),
        error,
    };
    let image = Image::open(&data).map_err(bad)?;
    names
        .iter()
        .map(|&name| {
            let file = image.read(&format!("lib/firmware/{name}")).map_err(bad)?;
            if !is_pskey(&file) {
                return Err(BackupError::NotPskey {
                    path: path.clone(),
                    name,
                });
            }
            Ok((name, file))
        })
        .collect()
}

/// This Hub's backups in the backups folder that have every settings file, newest first.
pub fn backups_with_files(backups: &Path, unit: UnitId) -> Vec<rollback::SwitchBackup> {
    rollback::unit_backups(backups, unit)
        .into_iter()
        .filter(|b| read_backup(&b.dir, &STOCK_FIRMWARE).is_ok())
        .collect()
}

/// Puts the missing settings files back and waits for Bluetooth. A Hub that has them all is only
/// waited for, so it can run again after one that did not see Bluetooth start.
pub fn restore(
    remote: &mut dyn Remote,
    backup: &Path,
    sleep: &mut dyn FnMut(Duration),
    progress: &mut dyn FnMut(Stage),
) -> Result<Restored, RestoreError> {
    progress(Stage::Checking);
    let hub = Snapshot::read(remote)?;
    if hub.updating {
        return Err(RestoreError::Updating);
    }
    let files = read_backup(backup, &hub.bluetooth_files_missing)?;
    let size: usize = files.iter().map(|(_, data)| data.len()).sum();
    let needed_kb = (size as u64).div_ceil(1024) + SPARE_KB;
    if let Some(space) = hub.space.get("/data") {
        if !files.is_empty() && space.free_kb < needed_kb {
            return Err(RestoreError::Storage {
                free_kb: space.free_kb,
                needed_kb,
            });
        }
    }
    for (name, data) in &files {
        progress(Stage::Writing(name));
        let md5 = md5_hex(data);
        // Under its own name only when whole. `-s` at the end goes the way the Hub itself looks.
        let out = remote.exec(
            &format!(
                "f=/kernel6/firmware/{name}; mkdir -p /kernel6/firmware && cat > \"$f.new\" && \
                 [ \"$(md5sum < \"$f.new\" | cut -d' ' -f1)\" = {md5} ] && chmod 644 \"$f.new\" && \
                 mv \"$f.new\" \"$f\" && sync && [ -s /lib/firmware/{name} ] || \
                 {{ rm -f \"$f.new\"; exit 1; }}"
            ),
            data,
            QUICK,
        )?;
        if !out.success() {
            let detail = out.stderr_text();
            return Err(RestoreError::Write {
                name,
                detail: if detail.is_empty() {
                    "the copy did not match".to_owned()
                } else {
                    detail
                },
            });
        }
    }
    let restored = |bluetooth| Restored {
        files: files.iter().map(|(name, _)| *name).collect(),
        bluetooth,
    };
    if hub.bluetooth_off {
        return Ok(restored(Bluetooth::Off));
    }
    remote.exec(FORGET_PARTIAL, b"", QUICK)?;
    progress(Stage::Starting);
    // Twice in a row: a service that stops at once was there for a moment too.
    let mut seen = 0;
    for _ in 0..POLLS {
        let up = remote.exec(RUNNING, b"", QUICK)?.stdout_text().trim() == "up";
        seen = if up { seen + 1 } else { 0 };
        if seen == 2 {
            return Ok(restored(Bluetooth::Running));
        }
        sleep(POLL);
    }
    let reason = remote.exec(REASON, b"", QUICK)?.stdout_text();
    let reason = reason.trim().trim_start_matches("Bluetooth: ");
    Ok(restored(Bluetooth::NotStarted(
        (!reason.is_empty()).then(|| reason.to_owned()),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub_ssh::Output;
    use crate::squashfs::fixture::firmware_image;
    use std::collections::BTreeMap;
    use std::io::Write;

    const PSKEY: &[u8] = b"// made up for this test\n&01ea = 0001 c200\n";

    fn backup(content: &[u8]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let files = STOCK_FIRMWARE.map(|name| (name, content));
        fs::write(dir.path().join(ROOT_IMAGE), firmware_image(&files)).unwrap();
        dir
    }

    /// Answers as the Hub does: Bluetooth comes up `delay` checks after the a08 file is there.
    struct FakeHub {
        files: BTreeMap<String, Vec<u8>>,
        extra: &'static str,
        free_kb: u64,
        delay: u32,
        corrupt: bool,
        writes: usize,
    }

    impl FakeHub {
        fn new(have: &[&str]) -> Self {
            Self {
                files: have
                    .iter()
                    .map(|n| ((*n).to_owned(), b"its own".to_vec()))
                    .collect(),
                extra: "",
                free_kb: 2604,
                delay: 3,
                corrupt: false,
                writes: 0,
            }
        }
    }

    impl Remote for FakeHub {
        fn exec(&mut self, command: &str, input: &[u8], _: Duration) -> Result<Output, SshError> {
            let mut status = 0;
            let stdout = if command == RUNNING {
                let ready = self.files.contains_key(STOCK_FIRMWARE[1]);
                if ready && self.delay == 0 {
                    "up\n".to_owned()
                } else {
                    self.delay = self.delay.saturating_sub(u32::from(ready));
                    String::new()
                }
            } else if command == REASON {
                "Bluetooth: missing /lib/firmware/csr8811-a08.psr".to_owned()
            } else if command == FORGET_PARTIAL {
                String::new()
            } else if let Some(rest) = command.strip_prefix("f=/kernel6/firmware/") {
                self.writes += 1;
                let name = rest.split(';').next().unwrap();
                assert!(command.contains(&md5_hex(input)));
                if self.corrupt {
                    status = 1;
                } else {
                    assert!(self.files.insert(name.to_owned(), input.to_vec()).is_none());
                }
                String::new()
            } else {
                assert!(command.contains("bluetooth_file_missing"), "{command}");
                let mut text = format!("df /data 10176 {}\n{}", self.free_kb, self.extra);
                for name in STOCK_FIRMWARE {
                    if !self.files.contains_key(name) {
                        text.push_str(&format!("bluetooth_file_missing {name}\n"));
                    }
                }
                text
            };
            Ok(Output {
                status: Some(status),
                stdout: stdout.into_bytes(),
                stderr: vec![],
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
            "hub"
        }
    }

    fn run(hub: &mut FakeHub, backup: &Path) -> Result<Restored, RestoreError> {
        restore(hub, backup, &mut |_| {}, &mut |_| {})
    }

    #[test]
    fn missing_files_go_back_and_present_ones_stay() {
        let dir = backup(PSKEY);
        let mut hub = FakeHub::new(&[STOCK_FIRMWARE[0]]);
        let done = run(&mut hub, dir.path()).unwrap();
        assert_eq!(done.files, STOCK_FIRMWARE[1..]);
        assert_eq!(done.bluetooth, Bluetooth::Running);
        assert_eq!(hub.files[STOCK_FIRMWARE[0]], b"its own");
        assert_eq!(hub.files[STOCK_FIRMWARE[1]], PSKEY);
        // again: nothing to write, and the root.bin itself can be named
        let done = run(&mut hub, &dir.path().join(ROOT_IMAGE)).unwrap();
        assert!(done.files.is_empty());
        assert_eq!((done.bluetooth, hub.writes), (Bluetooth::Running, 2));
    }

    #[test]
    fn a_hub_that_cannot_take_the_files_is_not_written() {
        let dir = backup(PSKEY);
        let mut busy = FakeHub::new(&[]);
        busy.extra = "updating\n";
        assert!(matches!(
            run(&mut busy, dir.path()),
            Err(RestoreError::Updating)
        ));
        let mut full = FakeHub::new(&[]);
        full.free_kb = 64;
        assert!(matches!(
            run(&mut full, dir.path()),
            Err(RestoreError::Storage { free_kb: 64, .. })
        ));
        let mut hub = FakeHub::new(&[]);
        let wrong = backup(b"not a settings file");
        assert!(matches!(
            run(&mut hub, wrong.path()),
            Err(RestoreError::Backup(BackupError::NotPskey { .. }))
        ));
        assert_eq!(busy.writes + full.writes + hub.writes, 0);
    }

    #[test]
    fn a_bad_copy_and_a_radio_that_stays_silent_are_told() {
        let dir = backup(PSKEY);
        let mut hub = FakeHub::new(&[]);
        hub.corrupt = true;
        assert!(matches!(
            run(&mut hub, dir.path()),
            Err(RestoreError::Write { .. })
        ));
        assert!(hub.files.is_empty());
        let mut silent = FakeHub::new(&[]);
        silent.delay = u32::MAX;
        let Bluetooth::NotStarted(Some(reason)) = run(&mut silent, dir.path()).unwrap().bluetooth
        else {
            panic!("Bluetooth did not start");
        };
        assert!(reason.starts_with("missing"));
        let mut off = FakeHub::new(&[]);
        off.extra = "bluetooth_off\n";
        assert_eq!(run(&mut off, dir.path()).unwrap().bluetooth, Bluetooth::Off);
        assert_eq!(off.writes, 3);
    }

    /// `HNG_TEST_ROOT_BIN=<a Hub's root.bin> cargo test -p hng-core real_backup -- --ignored`
    #[test]
    #[ignore = "needs the backup of a real Hub"]
    fn the_files_of_a_real_backup_are_accepted() {
        let path = std::env::var_os("HNG_TEST_ROOT_BIN").unwrap();
        let files = read_backup(Path::new(&path), &STOCK_FIRMWARE).unwrap();
        assert_eq!(files.len(), STOCK_FIRMWARE.len());
    }

    #[test]
    fn only_settings_files_are_accepted() {
        assert!(is_pskey(PSKEY));
        assert!(is_pskey("// won’t work\n&01ea = 0001 c200\n".as_bytes()));
        for bad in [
            &b""[..],
            b"// only a comment\n",
            b"&1 = 2\n\0",
            b"&1 = \xff\n",
        ] {
            assert!(!is_pskey(bad));
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            read_backup(dir.path(), &STOCK_FIRMWARE),
            Err(BackupError::Read { .. })
        ));
    }
}
