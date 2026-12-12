//! The stock backup: everything in `/cache` and `/data` of a rooted Hub still on the stock
//! firmware, copied to this computer as one tar archive before anything of the Hub is changed.
//!
//! Port of `backup_stock_partitions` of `tools/root_hub_usb.py` (`--backup-only` there), with the
//! same commands on the Hub and the same files here, so `tools/restore_stock.py` finds what this
//! saves:
//!
//! 1. The BusyBox to use. The stock system's own has no `tar` that works for this: a BusyBox for
//!    the stock kernel, the 2017.05-toolchain build (`build/build_busybox.sh`, `tools/bin/busybox`
//!    in a release), is staged to `/tmp/busybox` unless the Hub has one that passes the check, and
//!    removed again at the end. A build for the Linux 6.18 system does not pass: its `tar` stops at
//!    the first file on the 2.6 kernel.
//! 2. The Hub must still be stock (the 2.6 kernel, no `/data/harmony`): a backup of a Hub that
//!    is not is no stock backup.
//! 3. `tar -cf - /cache /data` streamed to `backups/stock_hub_backup_<date>.tar`, then checked: at
//!    least 1000 bytes, and an archive with entries (a `tar` that could read nothing still writes
//!    its 1024 end bytes).
//! 4. `stock_hub_backup_latest.tar` updated (or kept, see [`Request::keep_latest`]), and
//!    `golden_hub_backup.tar` made when there is none: the first stock backup, kept for good.
//!
//! Differences from the Python tool: the archive is written as `<name>.part` and renamed once
//! checked, so a backup cut off (the app closed, the computer asleep) never looks like one; a
//! `tar` that exits with 2 or more is a failed backup rather than a warning; the date in the name
//! is UTC; and the stock check runs every time, not with `--backup-only` only.

use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use thiserror::Error;

use crate::output::Output;
use crate::ssh::{Remote, SshError};

/// Prints the path of a BusyBox the Hub has already (a run before staged one), or an empty line.
pub const BUSYBOX_LOOKUP: &str = "if [ -x /cache/bin/busybox ]; then echo /cache/bin/busybox; \
     elif [ -x /data/harmony/bin/busybox ]; then echo /data/harmony/bin/busybox; \
     elif [ -x /tmp/busybox ]; then echo /tmp/busybox; else echo ''; fi";

/// The places [`BUSYBOX_LOOKUP`] can answer.
const HUB_BUSYBOXES: [&str; 3] = [
    "/cache/bin/busybox",
    "/data/harmony/bin/busybox",
    STAGED_BUSYBOX,
];

/// The kernel, and `harmony-ng` when Harmony-NG is installed.
pub const STOCK_CHECK: &str = "uname -r; [ -e /data/harmony ] && echo harmony-ng; true";

/// Run after a BusyBox path: succeeds only when its `tar` can read a file on this kernel.
pub const BUSYBOX_PROBE: &str = "tar -cf - /etc/passwd >/dev/null 2>&1";

/// Where the BusyBox from this computer goes on the Hub.
pub const STAGED_BUSYBOX: &str = "/tmp/busybox";

/// Names another stock BusyBox than the one of the Harmony-NG folder.
pub const BUSYBOX_ENV: &str = "HNG_STOCK_BUSYBOX";

/// The folder, in the Harmony-NG folder, the Python tools keep their backups in.
pub const BACKUP_DIR: &str = "backups";
/// The newest stock backup, the one `restore_stock.py` takes first.
pub const LATEST: &str = "stock_hub_backup_latest.tar";
/// The first stock backup, never replaced.
pub const GOLDEN: &str = "golden_hub_backup.tar";

/// Less than this is no backup (the Python tool's limit).
const MIN_BYTES: u64 = 1000;
/// The copy stops when the Hub sends nothing for this long.
const COPY_IDLE: Duration = Duration::from_secs(60);
const QUICK: Duration = Duration::from_secs(30);
const STAGING: Duration = Duration::from_secs(120);

/// What a backup needs to know.
#[derive(Debug, Clone)]
pub struct Request {
    /// Where the archives go: `backups` of the Harmony-NG folder, for `restore_stock.py`.
    pub dir: PathBuf,
    /// The stock BusyBox on this computer, staged when the Hub has none that works
    /// ([`find_stock_busybox`]).
    pub busybox: Option<PathBuf>,
    /// Keep a `stock_hub_backup_latest.tar` there already (`--backup-only` of the Python tool, a
    /// Hub rooted earlier: the backup from before may be the closer one to stock). The new backup
    /// is still saved, under its date.
    pub keep_latest: bool,
}

/// Where the backup is, for progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Checking that the Hub is stock, and its BusyBox.
    Checking,
    /// Sending this computer's BusyBox to the Hub.
    StagingBusybox { bytes: u64 },
    /// Copying; `bytes` so far.
    Copying { bytes: u64 },
    /// Reading the archive back.
    Verifying,
}

/// A backup taken.
#[derive(Debug, Clone, Serialize)]
pub struct Backup {
    pub host: String,
    /// The archive, named with its date.
    pub path: PathBuf,
    pub bytes: u64,
    pub entries: usize,
    pub seconds: f64,
    /// `stock_hub_backup_latest.tar`.
    pub latest: PathBuf,
    /// The latest was there already and kept ([`Request::keep_latest`]).
    pub latest_kept: bool,
    /// `golden_hub_backup.tar`, when this backup made it.
    pub golden_created: Option<PathBuf>,
    /// The BusyBox that read the Hub: one it had, or [`STAGED_BUSYBOX`] from this computer.
    pub busybox: String,
}

impl Output for Backup {
    fn render_text(&self) -> String {
        let mut text = format!(
            "Stock backup of {} saved: {} ({:.2} MB, {} entries, {:.1} s).",
            self.host,
            self.path.display(),
            self.bytes as f64 / (1024.0 * 1024.0),
            self.entries,
            self.seconds
        );
        if self.latest_kept {
            text.push_str(&format!(
                "\nKept {}: a backup from before (restore the new one with \
                 restore_stock.py --backup {}).",
                LATEST,
                self.path.display()
            ));
        } else {
            text.push_str(&format!("\nUpdated {}.", self.latest.display()));
        }
        if let Some(golden) = &self.golden_created {
            text.push_str(&format!(
                "\nMade {}: the first stock backup, kept for good.",
                golden.display()
            ));
        }
        text
    }
}

/// Why no backup was taken. Nothing was saved, and nothing of the Hub was changed: a BusyBox
/// staged for the backup is removed.
#[derive(Debug, Error)]
pub enum BackupError {
    #[error(transparent)]
    Ssh(#[from] SshError),

    /// The Hub did not answer a check.
    #[error("the Hub did not answer the check before the backup ({0})")]
    CheckIncomplete(String),

    /// The Hub is not on the stock firmware any more.
    #[error(
        "this Hub is no longer stock: {reason}. A backup now would not be a stock backup, so \
         nothing was saved. The stock state is only in backups taken before, if any ({}: {GOLDEN}, \
         stock_hub_backup_<date>.tar)",
        dir.display()
    )]
    NotStock { reason: String, dir: PathBuf },

    /// The Hub has no BusyBox that works, and none was found here.
    #[error(
        "no BusyBox for the stock Hub on this computer: it is tools/bin/busybox in the Harmony-NG \
         release (or payload/bin/busybox_stock from build/build_busybox.sh with \
         TOOLCHAIN_VER=2017.05). Run from the Harmony-NG folder, or name it with {BUSYBOX_ENV}"
    )]
    NoBusybox,

    /// The BusyBox file here is not one for the Hub.
    #[error("{} is not a BusyBox for the Hub: {reason}", path.display())]
    BusyboxFile { path: PathBuf, reason: String },

    /// The BusyBox could not be sent to the Hub.
    #[error("the BusyBox could not be copied to the Hub ({0})")]
    Staging(String),

    /// The BusyBox sent does not work on the stock kernel.
    #[error(
        "the BusyBox from {} does not run on this Hub (its tar cannot read a file): it is not \
         the build for the stock kernel (the 2017.05 toolchain)",
        path.display()
    )]
    BusyboxDoesNotRun { path: PathBuf },

    /// `tar` on the Hub failed.
    #[error("tar on the Hub failed (exit status {})", status.map_or_else(|| "none".to_owned(), |s| s.to_string()))]
    Tar { status: Option<u32> },

    /// What came back is too small to be a backup.
    #[error("the backup is empty or cut off ({bytes} bytes)")]
    Empty { bytes: u64 },

    /// An archive with nothing in it: `tar` could read no file.
    #[error("the backup archive has no entries: nothing was read from /cache and /data")]
    NoEntries,

    /// The archive does not read back.
    #[error("the backup archive does not read back: {0}")]
    Damaged(String),

    /// Writing here failed.
    #[error("{}: {error}", path.display())]
    Local {
        path: PathBuf,
        error: std::io::Error,
    },
}

/// Names the Harmony-NG folder outright, ahead of the search of [`harmony_folder`]: the macOS
/// setup app sets it when the system runs it from a copy away from its folder (App Translocation).
pub const FOLDER_ENV: &str = "HARMONY_NG_FOLDER";

/// A packaged download keeps the payload alongside the executable or macOS app.
pub fn packaged_folder(program_dir: &Path) -> Option<PathBuf> {
    let root = if program_dir.ends_with("Contents/MacOS") {
        program_dir.ancestors().nth(3)?
    } else {
        program_dir
    };
    let folder = root.join("Hub files");
    is_release_folder(&folder).then_some(folder)
}

fn is_release_folder(folder: &Path) -> bool {
    folder.join("tools/root_hub_usb.py").is_file()
        || (folder.join("VERSION").is_file()
            && folder.join("bin/hub_daemon").is_file()
            && folder.join("bin/hub_rf").is_file()
            && folder.join("tools/bin/busybox").is_file())
}

/// An explicit folder takes precedence over a packaged download, then a legacy
/// release or checkout. The legacy layout has a folder that holds
/// `tools/root_hub_usb.py`. [`FOLDER_ENV`] when it names one; else looked for from the current
/// folder and from the program's own, and up from each (a macOS app bundle inside the folder is
/// found from `Contents/MacOS`).
pub fn harmony_folder() -> Option<PathBuf> {
    let named = std::env::var_os(FOLDER_ENV)
        .filter(|p| !p.is_empty())
        .map(PathBuf::from);
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_owned));
    let starts = [
        program.as_deref().and_then(packaged_folder),
        std::env::current_dir().ok(),
        program,
    ];
    find_harmony_folder(named, starts.into_iter().flatten())
}

/// [`harmony_folder`] from `named` and `starts`.
pub fn find_harmony_folder(
    named: Option<PathBuf>,
    starts: impl IntoIterator<Item = PathBuf>,
) -> Option<PathBuf> {
    let is_folder = is_release_folder;
    if let Some(dir) = named.filter(|d| is_folder(d)) {
        return Some(dir);
    }
    starts
        .into_iter()
        .flat_map(|start| start.ancestors().map(Path::to_owned).collect::<Vec<_>>())
        .find(|dir| is_folder(dir))
}

/// The stock BusyBox on this computer: [`BUSYBOX_ENV`], else where the Python tools look in
/// `folder` (`tools/bin/busybox` of a release, `payload/bin/busybox_stock` of a build).
pub fn find_stock_busybox(folder: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(BUSYBOX_ENV).filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let folder = folder?;
    [
        folder.join("tools").join("bin").join("busybox"),
        folder.join("payload").join("bin").join("busybox_stock"),
        folder.join("bin").join("busybox"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// Takes the stock backup of the Hub at the other end of `remote`.
pub fn backup_stock(
    remote: &mut dyn Remote,
    request: &Request,
    progress: &mut dyn FnMut(Stage),
) -> Result<Backup, BackupError> {
    progress(Stage::Checking);
    let local = |path: &Path| {
        let path = path.to_owned();
        move |error| BackupError::Local { path, error }
    };
    fs::create_dir_all(&request.dir).map_err(local(&request.dir))?;

    let lookup = remote.exec(BUSYBOX_LOOKUP, b"", QUICK)?;
    if !lookup.success() {
        return Err(BackupError::CheckIncomplete(failed(
            "the BusyBox lookup",
            &lookup,
        )));
    }
    let stock = remote.exec(STOCK_CHECK, b"", QUICK)?;
    // an answer without a kernel line (uname missing, a dropped connection) is no answer
    if !stock.success() || stock.stdout_text().split_whitespace().next().is_none() {
        return Err(BackupError::CheckIncomplete(failed(
            "the stock check",
            &stock,
        )));
    }
    if let Some(reason) = not_stock_reason(&stock.stdout_text()) {
        return Err(BackupError::NotStock {
            reason,
            dir: request.dir.clone(),
        });
    }

    let on_hub = lookup.stdout_text().trim().to_owned();
    let (busybox, staged) = pick_busybox(remote, &on_hub, request, progress)?;
    let taken = copy(remote, &busybox, request, progress);
    if staged {
        // best effort, as the Python tool: a /tmp file goes at the next restart anyway
        let _ = remote.exec(
            &format!("rm -f {STAGED_BUSYBOX}"),
            b"",
            Duration::from_secs(15),
        );
    }
    let mut backup = taken?;
    backup.busybox = busybox;
    Ok(backup)
}

/// Why the answer of [`STOCK_CHECK`] is not a stock Hub, or `None` when it is.
pub fn not_stock_reason(answer: &str) -> Option<String> {
    let words: Vec<&str> = answer.split_whitespace().collect();
    if words.contains(&"harmony-ng") {
        return Some("Harmony-NG is installed (/data/harmony)".to_owned());
    }
    match words.first() {
        Some(kernel) if !kernel.starts_with("2.") => {
            Some(format!("it runs Linux {kernel}, not the stock 2.6 kernel"))
        }
        _ => None,
    }
}

/// The BusyBox to use: the Hub's own when it passes the check, else this computer's staged and
/// checked (a copy on the Hub that fails, a wrong build staged by an earlier run, never blocks a
/// good one from here). Returns its path on the Hub, and whether it was staged.
fn pick_busybox(
    remote: &mut dyn Remote,
    on_hub: &str,
    request: &Request,
    progress: &mut dyn FnMut(Stage),
) -> Result<(String, bool), BackupError> {
    if HUB_BUSYBOXES.contains(&on_hub) && runs(remote, on_hub)? {
        return Ok((on_hub.to_owned(), false));
    }
    let path = request.busybox.as_deref().ok_or(BackupError::NoBusybox)?;
    let bytes = fs::read(path).map_err(|error| BackupError::BusyboxFile {
        path: path.to_owned(),
        reason: error.to_string(),
    })?;
    if let Some(reason) = not_a_hub_program(&bytes) {
        return Err(BackupError::BusyboxFile {
            path: path.to_owned(),
            reason,
        });
    }
    progress(Stage::StagingBusybox {
        bytes: bytes.len() as u64,
    });
    let cleanup = |remote: &mut dyn Remote| {
        let _ = remote.exec(
            &format!("rm -f {STAGED_BUSYBOX}"),
            b"",
            Duration::from_secs(15),
        );
    };
    let sent = remote.exec(
        &format!("cat > {STAGED_BUSYBOX} && chmod 755 {STAGED_BUSYBOX}"),
        &bytes,
        STAGING,
    );
    match sent {
        Ok(out) if out.success() => {}
        Ok(out) => {
            cleanup(remote);
            return Err(BackupError::Staging(failed("the copy", &out)));
        }
        Err(e) => {
            cleanup(remote);
            return Err(e.into());
        }
    }
    if !runs(remote, STAGED_BUSYBOX)? {
        cleanup(remote);
        return Err(BackupError::BusyboxDoesNotRun {
            path: path.to_owned(),
        });
    }
    Ok((STAGED_BUSYBOX.to_owned(), true))
}

/// Whether the BusyBox at `path` on the Hub can read a file with its `tar`.
fn runs(remote: &mut dyn Remote, path: &str) -> Result<bool, BackupError> {
    Ok(remote
        .exec(
            &format!("{path} {BUSYBOX_PROBE}"),
            b"",
            Duration::from_secs(60),
        )?
        .success())
}

/// Why `bytes` cannot run on the Hub: it must be a 32-bit big-endian MIPS ELF program.
fn not_a_hub_program(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 20 || &bytes[..4] != b"\x7fELF" {
        return Some("not a program (no ELF header)".to_owned());
    }
    if bytes[4] != 1 || bytes[5] != 2 || bytes[18..20] != [0, 8] {
        return Some(
            "a program for another processor (the Hub is 32-bit big-endian MIPS)".to_owned(),
        );
    }
    None
}

/// Streams the archive, checks it, and puts it in place.
fn copy(
    remote: &mut dyn Remote,
    busybox: &str,
    request: &Request,
    progress: &mut dyn FnMut(Stage),
) -> Result<Backup, BackupError> {
    let started = Instant::now();
    let name = format!("stock_hub_backup_{}.tar", timestamp(SystemTime::now()));
    let path = request.dir.join(&name);
    let part = request.dir.join(format!("{name}.part"));
    let result = stream_and_check(remote, busybox, &part, progress);
    let (bytes, entries) = match result {
        Ok(found) => found,
        Err(e) => {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
    };
    let local = |path: &Path| {
        let path = path.to_owned();
        move |error| BackupError::Local { path, error }
    };
    fs::rename(&part, &path).map_err(local(&path))?;

    let latest = request.dir.join(LATEST);
    let latest_kept = request.keep_latest && latest.is_file();
    if !latest_kept {
        fs::copy(&path, &latest).map_err(local(&latest))?;
    }
    let golden = request.dir.join(GOLDEN);
    let golden_created = if golden.exists() {
        None
    } else {
        fs::copy(&path, &golden).map_err(local(&golden))?;
        Some(golden)
    };
    Ok(Backup {
        host: remote.host().to_owned(),
        path,
        bytes,
        entries,
        seconds: started.elapsed().as_secs_f64(),
        latest,
        latest_kept,
        golden_created,
        busybox: String::new(),
    })
}

fn stream_and_check(
    remote: &mut dyn Remote,
    busybox: &str,
    part: &Path,
    progress: &mut dyn FnMut(Stage),
) -> Result<(u64, usize), BackupError> {
    let local = |error| BackupError::Local {
        path: part.to_owned(),
        error,
    };
    let file = fs::File::create(part).map_err(local)?;
    let mut out = BufWriter::with_capacity(256 * 1024, file);
    let (status, _) = remote.exec_to(
        &format!("{busybox} tar -cf - /cache /data 2>/dev/null"),
        &mut out,
        COPY_IDLE,
        &mut |bytes| progress(Stage::Copying { bytes }),
    )?;
    let file = out.into_inner().map_err(|e| local(e.into_error()))?;
    file.sync_all().map_err(local)?;
    drop(file);
    // 1: some file changed or vanished while read (a log), as GNU tar; the archive is whole
    if !matches!(status, Some(0) | Some(1)) {
        return Err(BackupError::Tar { status });
    }
    let bytes = fs::metadata(part).map_err(local)?.len();
    if bytes < MIN_BYTES {
        return Err(BackupError::Empty { bytes });
    }
    progress(Stage::Verifying);
    let entries = count_entries(part)?;
    if entries == 0 {
        return Err(BackupError::NoEntries);
    }
    Ok((bytes, entries))
}

/// The entries of the tar archive at `path`, read through to the end.
fn count_entries(path: &Path) -> Result<usize, BackupError> {
    let file = fs::File::open(path).map_err(|error| BackupError::Local {
        path: path.to_owned(),
        error,
    })?;
    let mut archive = tar::Archive::new(std::io::BufReader::new(file));
    let damaged = |e: std::io::Error| BackupError::Damaged(e.to_string());
    let mut count = 0;
    for entry in archive.entries().map_err(damaged)? {
        let mut entry = entry.map_err(damaged)?;
        // read the data: an archive cut off inside a file fails here, not at the next header
        std::io::copy(&mut entry, &mut std::io::sink()).map_err(damaged)?;
        count += 1;
    }
    Ok(count)
}

/// `YYYYmmdd_HHMMSS` in UTC, the Python tool's name pattern.
pub(crate) fn timestamp(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}_{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// A command that answered with a failure, in a few words: its exit status and its first error
/// line.
fn failed(what: &str, out: &crate::ssh::Output) -> String {
    let status = out.status.map_or_else(
        || "no exit status".to_owned(),
        |s| format!("exit status {s}"),
    );
    match out.stderr_text().lines().next() {
        Some(line) if !line.is_empty() => format!("{what}: {status}, {line}"),
        _ => format!("{what}: {status}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn packaged_setup_finds_its_own_payload() {
        let root = std::env::temp_dir().join(format!("hng-package-{}", std::process::id()));
        let payload = root.join("Hub files");
        std::fs::create_dir_all(payload.join("tools")).unwrap();
        std::fs::write(payload.join("tools/root_hub_usb.py"), b"").unwrap();
        assert_eq!(super::packaged_folder(&root), Some(payload.clone()));
        let mac = root.join("Harmony-NG Setup.app/Contents/MacOS");
        assert_eq!(super::packaged_folder(&mac), Some(payload));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn packaged_setup_finds_upgrade_data_without_host_scripts() {
        let root = std::env::temp_dir().join(format!("hng-upgrade-{}", std::process::id()));
        let payload = root.join("Hub files");
        std::fs::create_dir_all(payload.join("tools/bin")).unwrap();
        std::fs::create_dir_all(payload.join("bin")).unwrap();
        for name in ["VERSION", "bin/hub_daemon", "bin/hub_rf"] {
            std::fs::write(payload.join(name), b"test").unwrap();
        }
        assert_eq!(super::packaged_folder(&root), None);
        std::fs::write(payload.join("tools/bin/busybox"), b"test").unwrap();
        assert_eq!(super::packaged_folder(&root), Some(payload.clone()));
        assert_eq!(
            super::find_harmony_folder(None, [payload.clone()]),
            Some(payload)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_folder_is_found_from_an_app_bundle_or_by_name() {
        let root = std::env::temp_dir().join(format!("hng-folder-{}", std::process::id()));
        let tools = root.join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::write(tools.join("root_hub_usb.py"), b"").unwrap();
        let macos = root
            .join("Harmony-NG Setup.app")
            .join("Contents")
            .join("MacOS");
        assert_eq!(
            super::find_harmony_folder(None, [macos]),
            Some(root.clone())
        );
        let elsewhere = std::env::temp_dir().join("AppTranslocation").join("x");
        assert_eq!(super::find_harmony_folder(None, [elsewhere.clone()]), None);
        assert_eq!(
            super::find_harmony_folder(Some(root.clone()), [elsewhere.clone()]),
            Some(root.clone())
        );
        // A name that is not a Harmony-NG folder is passed over
        assert_eq!(super::find_harmony_folder(Some(elsewhere), []), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    use super::*;
    use crate::ssh::Output as Answer;
    use std::io::Write;

    /// A stock Hub as far as the backup sees it.
    struct FakeHub {
        kernel: &'static str,
        harmony_ng: bool,
        /// What the BusyBox lookup answers.
        has_busybox: &'static str,
        /// Whether the Hub's own BusyBox passes the probe.
        own_runs: bool,
        /// Whether a staged one passes it.
        staged_runs: bool,
        staged: Option<Vec<u8>>,
        archive: Vec<u8>,
        tar_status: u32,
        commands: Vec<String>,
    }

    impl FakeHub {
        fn stock() -> Self {
            Self {
                kernel: "2.6.37",
                harmony_ng: false,
                has_busybox: "",
                own_runs: false,
                staged_runs: true,
                staged: None,
                archive: archive(&[("cache/a", b"one"), ("data/b", &[9; 5000])]),
                tar_status: 0,
                commands: Vec::new(),
            }
        }

        fn ran(&self, start: &str) -> bool {
            self.commands.iter().any(|c| c.starts_with(start))
        }
    }

    fn ok(stdout: &str) -> Answer {
        Answer {
            status: Some(0),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        }
    }

    impl Remote for FakeHub {
        fn exec(&mut self, command: &str, input: &[u8], _: Duration) -> Result<Answer, SshError> {
            self.commands.push(command.to_owned());
            Ok(match command {
                BUSYBOX_LOOKUP => ok(&format!("{}\n", self.has_busybox)),
                STOCK_CHECK => ok(&format!(
                    "{}\n{}",
                    self.kernel,
                    if self.harmony_ng { "harmony-ng\n" } else { "" }
                )),
                c if c.starts_with("cat > /tmp/busybox") => {
                    self.staged = Some(input.to_vec());
                    ok("")
                }
                c if c.starts_with("rm -f /tmp/busybox") => {
                    self.staged = None;
                    ok("")
                }
                c if c.ends_with(BUSYBOX_PROBE) => {
                    let works = if c.starts_with(STAGED_BUSYBOX) {
                        self.staged.is_some() && self.staged_runs
                    } else {
                        self.own_runs
                    };
                    Answer {
                        status: Some(if works { 0 } else { 1 }),
                        ..Answer::default()
                    }
                }
                other => panic!("unexpected command {other}"),
            })
        }

        fn exec_to(
            &mut self,
            command: &str,
            out: &mut dyn Write,
            _: Duration,
            progress: &mut dyn FnMut(u64),
        ) -> Result<(Option<u32>, Vec<u8>), SshError> {
            self.commands.push(command.to_owned());
            assert!(command.ends_with("tar -cf - /cache /data 2>/dev/null"));
            for (i, chunk) in self.archive.chunks(4096).enumerate() {
                out.write_all(chunk).map_err(SshError::Local)?;
                progress(((i + 1) * 4096).min(self.archive.len()) as u64);
            }
            Ok((Some(self.tar_status), Vec::new()))
        }

        fn host(&self) -> &str {
            "10.0.0.9"
        }
    }

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, data) in files {
            let mut header = tar::Header::new_ustar();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        builder.into_inner().unwrap()
    }

    /// A file that looks like the Hub's BusyBox: a MIPS32 big-endian ELF header.
    fn mips_program(dir: &Path) -> PathBuf {
        let mut bytes = vec![0u8; 64];
        bytes[..4].copy_from_slice(b"\x7fELF");
        bytes[4] = 1;
        bytes[5] = 2;
        bytes[18..20].copy_from_slice(&[0, 8]);
        let path = dir.join("busybox");
        fs::write(&path, bytes).unwrap();
        path
    }

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("hng-backup-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn request(&self, keep_latest: bool) -> Request {
            Request {
                dir: self.0.join("backups"),
                busybox: Some(mips_program(&self.0)),
                keep_latest,
            }
        }
        fn backups(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.0.join("backups"))
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            names.sort();
            names
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_stock_hub_is_backed_up_with_a_staged_busybox() {
        let dir = Dir::new("stock");
        let mut hub = FakeHub::stock();
        let mut stages = Vec::new();
        let backup = backup_stock(&mut hub, &dir.request(false), &mut |s| stages.push(s)).unwrap();

        assert_eq!(backup.entries, 2);
        assert_eq!(backup.busybox, STAGED_BUSYBOX);
        assert_eq!(fs::read(&backup.path).unwrap(), hub.archive);
        assert_eq!(fs::read(&backup.latest).unwrap(), hub.archive);
        assert!(backup.golden_created.is_some());
        let names = dir.backups();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|n| !n.ends_with(".part")));
        assert!(names[1].starts_with("stock_hub_backup_2"));
        // the staged BusyBox is gone again, and the copy used it
        assert!(hub.staged.is_none());
        assert!(hub.ran("/tmp/busybox tar -cf - /cache /data"));
        assert_eq!(stages.first(), Some(&Stage::Checking));
        assert!(stages.contains(&Stage::StagingBusybox { bytes: 64 }));
        assert!(stages.contains(&Stage::Verifying));
        assert!(backup.render_text().contains("Made "));
    }

    #[test]
    fn the_hubs_own_busybox_is_used_when_it_works() {
        let dir = Dir::new("own");
        let mut hub = FakeHub::stock();
        hub.has_busybox = "/cache/bin/busybox";
        hub.own_runs = true;
        let request = Request {
            busybox: None,
            ..dir.request(false)
        };
        let backup = backup_stock(&mut hub, &request, &mut |_| {}).unwrap();
        assert_eq!(backup.busybox, "/cache/bin/busybox");
        assert!(!hub.ran("cat >"));
        assert!(!hub.ran("rm -f"));
    }

    #[test]
    fn a_busybox_on_the_hub_that_fails_is_passed_over() {
        let dir = Dir::new("wrong-build");
        let mut hub = FakeHub::stock();
        hub.has_busybox = "/tmp/busybox";
        let backup = backup_stock(&mut hub, &dir.request(false), &mut |_| {}).unwrap();
        assert_eq!(backup.busybox, STAGED_BUSYBOX);
        assert!(hub.ran("cat > /tmp/busybox"));
    }

    #[test]
    fn no_busybox_anywhere_stops_before_anything() {
        let dir = Dir::new("none");
        let mut hub = FakeHub::stock();
        let request = Request {
            busybox: None,
            ..dir.request(false)
        };
        assert!(matches!(
            backup_stock(&mut hub, &request, &mut |_| {}),
            Err(BackupError::NoBusybox)
        ));
        assert!(!hub.ran("cat >"));
        assert!(dir.backups().is_empty());
    }

    #[test]
    fn a_busybox_that_does_not_run_is_removed() {
        let dir = Dir::new("does-not-run");
        let mut hub = FakeHub::stock();
        hub.staged_runs = false;
        assert!(matches!(
            backup_stock(&mut hub, &dir.request(false), &mut |_| {}),
            Err(BackupError::BusyboxDoesNotRun { .. })
        ));
        assert!(hub.staged.is_none());
        assert!(dir.backups().is_empty());
    }

    #[test]
    fn a_file_for_another_processor_is_not_sent() {
        let dir = Dir::new("x86");
        let mut hub = FakeHub::stock();
        let request = dir.request(false);
        let path = request.busybox.clone().unwrap();
        let mut bytes = fs::read(&path).unwrap();
        bytes[5] = 1; // little-endian
        fs::write(&path, bytes).unwrap();
        assert!(matches!(
            backup_stock(&mut hub, &request, &mut |_| {}),
            Err(BackupError::BusyboxFile { .. })
        ));
        assert!(!hub.ran("cat >"));
    }

    #[test]
    fn a_hub_that_is_not_stock_is_refused() {
        let dir = Dir::new("not-stock");
        let mut hub = FakeHub::stock();
        hub.harmony_ng = true;
        match backup_stock(&mut hub, &dir.request(false), &mut |_| {}) {
            Err(BackupError::NotStock { reason, .. }) => assert!(reason.contains("Harmony-NG")),
            other => panic!("{other:?}"),
        }
        let mut hub = FakeHub::stock();
        hub.kernel = "6.18.65-harmony";
        match backup_stock(&mut hub, &dir.request(false), &mut |_| {}) {
            Err(BackupError::NotStock { reason, .. }) => assert!(reason.contains("6.18.65")),
            other => panic!("{other:?}"),
        }
        assert!(!hub.ran("cat >"));
        assert!(dir.backups().is_empty());
    }

    #[test]
    fn an_archive_with_nothing_in_it_is_no_backup() {
        let dir = Dir::new("no-entries");
        let mut hub = FakeHub::stock();
        // what a tar that could stat nothing writes: the end blocks only
        hub.archive = archive(&[]);
        assert!(hub.archive.len() >= 1000);
        assert!(matches!(
            backup_stock(&mut hub, &dir.request(false), &mut |_| {}),
            Err(BackupError::NoEntries)
        ));
        assert!(dir.backups().is_empty());
        assert!(hub.staged.is_none());
    }

    #[test]
    fn a_cut_off_or_failed_copy_leaves_nothing() {
        let dir = Dir::new("cut");
        let mut hub = FakeHub::stock();
        hub.archive.truncate(2048); // inside the second file
        assert!(matches!(
            backup_stock(&mut hub, &dir.request(false), &mut |_| {}),
            Err(BackupError::Damaged(_))
        ));
        let mut hub = FakeHub::stock();
        hub.archive.truncate(100);
        assert!(matches!(
            backup_stock(&mut hub, &dir.request(false), &mut |_| {}),
            Err(BackupError::Empty { bytes: 100 })
        ));
        let mut hub = FakeHub::stock();
        hub.tar_status = 2;
        assert!(matches!(
            backup_stock(&mut hub, &dir.request(false), &mut |_| {}),
            Err(BackupError::Tar { status: Some(2) })
        ));
        assert!(dir.backups().is_empty());
    }

    #[test]
    fn a_tar_that_skipped_a_changed_file_is_still_a_backup() {
        let dir = Dir::new("status-1");
        let mut hub = FakeHub::stock();
        hub.tar_status = 1;
        assert!(backup_stock(&mut hub, &dir.request(false), &mut |_| {}).is_ok());
    }

    #[test]
    fn latest_and_golden_from_before() {
        let dir = Dir::new("before");
        let backups = dir.0.join("backups");
        fs::create_dir_all(&backups).unwrap();
        fs::write(backups.join(LATEST), b"earlier").unwrap();
        fs::write(backups.join(GOLDEN), b"first").unwrap();

        let mut hub = FakeHub::stock();
        let kept = backup_stock(&mut hub, &dir.request(true), &mut |_| {}).unwrap();
        assert!(kept.latest_kept);
        assert_eq!(fs::read(backups.join(LATEST)).unwrap(), b"earlier");
        assert!(kept.golden_created.is_none());
        assert!(kept.render_text().contains("Kept "));

        let mut hub = FakeHub::stock();
        let updated = backup_stock(&mut hub, &dir.request(false), &mut |_| {}).unwrap();
        assert!(!updated.latest_kept);
        assert_eq!(fs::read(backups.join(LATEST)).unwrap(), hub.archive);
        // the golden backup is never replaced
        assert_eq!(fs::read(backups.join(GOLDEN)).unwrap(), b"first");
    }

    #[test]
    fn stock_answers() {
        assert_eq!(not_stock_reason("2.6.37\n"), None);
        assert!(not_stock_reason("2.6.37\nharmony-ng\n").is_some());
        assert!(not_stock_reason("6.18.65-harmony\n").is_some());
    }

    #[test]
    fn utc_names() {
        let at = UNIX_EPOCH + Duration::from_secs(1_796_985_045); // 2026-12-11 10:30:45 UTC
        assert_eq!(timestamp(at), "20261211_103045");
        assert_eq!(timestamp(UNIX_EPOCH), "19700101_000000");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400); // 2000-02-29
        assert_eq!(timestamp(leap), "20000229_000000");
    }
}
