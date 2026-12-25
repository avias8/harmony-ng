//! The Linux 6.18 system of a screen remote (Elite, Ultimate, Touch, Pro 2400 remote: the one
//! "Juniper" board) over SSH on its USB network: the switch of a remote on the stock 2.6.37 kernel
//! to the Harmony-NG kernel and root file system, and the update of a remote on 6.18.
//!
//! Port of `tools/install_remote_kernel6.py` (`main()` and its `Installer`), command for command:
//! a test replays the Python tool's transcript of each case, answers included
//! (`tests/fixtures/install_remote_kernel6_transcript.py`).
//!
//! The switch (stock kernel), [`install`]:
//!
//! 1. Checks, before anything changes: the remote's `/data/busybox` has `ubiupdatevol` and runs on
//!    the stock kernel (a 64-bit time BusyBox does not: deploy the runtime's stock-only part
//!    first), `/data/init.sh` finishes a 6.18 factory reset, a "kernel" volume the 6.18 kernel
//!    fits, an Ed25519 key in root's `authorized_keys` (the 6.18 dropbear takes no other), room in
//!    the data volume.
//! 2. A backup of every UBI volume (`<backups>/remote-<date>/ubi0_N-<name>.img`, which
//!    `tools/rollback_remote_kernel6.py --backup` reads).
//! 3. The running stock kernel kept on the remote (`kernel6/stock.uImage` + `.md5`,
//!    `stock.release`) and written to "kernel2", so U-Boot's own fallback starts it if the write
//!    to "kernel" is ever cut.
//! 4. The 6.18 files staged in `kernel6/` of the data volume (the root file system image as
//!    `rootfs.sqfs.new`, which `/kernel6/init` promotes and marks unconfirmed), the old UI held
//!    off until the 6.18 runtime is deployed (`ui-upgrade-pending`).
//! 5. The kernel written to "kernel" and read back, the restart, the wait for the remote on the
//!    new root file system, and its confirmation (`rootfs.unconfirmed` removed). An image that is
//!    never confirmed goes back at the next boot.
//!
//! The update (6.18) does the same without the backup and the hold: the root file system image
//! only when it differs, the kernel always.
//!
//! After either, the caller deploys the 6.18 runtime (`remote::deploy`, a `v4-time64` bundle),
//! which releases the hold.
//!
//! Not ported: `--stock-from` and `--no-backup` (the switch always backs up here), the question
//! (the caller asks; [`WARNING`]).

use std::collections::BTreeMap;
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use md5::{Digest, Md5};
use serde::Serialize;
use thiserror::Error;

use crate::hub_ssh::{Remote, SshError};

const UIMAGE_MAGIC: u32 = 0x2705_1956;
/// The data volume's `kernel6/` on the stock system (its union root's top layer) and on 6.18.
const K6_STOCK: &str = "/kernel6";
const K6_CURRENT: &str = "/mnt/data/kernel6";
pub const AUTHORIZED_KEYS: &str = "/home/root/.ssh/authorized_keys";
const ED25519_KEY_SKIP: &str =
    r"^[[:blank:]]*\(ssh-\|ecdsa-\|sk-\)[^[:blank:]]*[[:blank:]]ssh-ed25519 ";
const ED25519_KEY_LINE: &str = r#"^\([[:blank:]]*\([^[:blank:]"]\|"[^"]*"\)\{1,\}[[:blank:]]\)\{0,1\}ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI[A-Za-z0-9+/]\{43\}\( \|$\)"#;
const SHARED_REMOTE_UI_CHECK: &str =
    "dd if=/data/remote_ui bs=1024 count=1 2>/dev/null | grep -c ld-uClibc; true";
const VOLUMES_CMD: &str =
    "for v in /sys/class/ubi/ubi0_*; do echo \"${v##*/} $(cat $v/name) $(cat $v/data_bytes) \
     $(cat $v/dev)\"; done 2>/dev/null; true";
const MADE_NODES: &str = "/tmp/k6_made_nodes";
const LOOP_BACKING: &str = "cat /sys/class/block/loop*/loop/backing_file 2>/dev/null; true";

const RUN: Duration = Duration::from_secs(600);
const COPY: Duration = Duration::from_secs(900);
const READ_IDLE: Duration = Duration::from_secs(60);
const RESTART: Duration = Duration::from_secs(30);

/// What the person is told before the switch (the Python tool's question).
pub const WARNING: &str = "The remote restarts on the Linux 6.18 kernel; keep it on USB until it \
                           is back (about a minute).";

/// What the remote runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The stock 2.6.37 kernel: the switch.
    Stock,
    /// The Harmony-NG 6.18 system: an update.
    Current,
}

/// Where [`install`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Checking,
    /// Reading a UBI volume into the backup.
    BackingUp {
        volume: String,
        bytes: u64,
    },
    KeepingStockKernel,
    /// Copying a file to the remote.
    Sending {
        what: String,
        sent: u64,
        total: u64,
    },
    WritingKernel,
    Restarting,
    /// Waiting for the remote on its new system.
    Waiting,
    /// Something was skipped or is not as usual; also in [`Installed::notes`].
    Note(String),
}

/// The switch or update done and confirmed.
#[derive(Debug, Clone, Serialize)]
pub struct Installed {
    pub mode: Mode,
    /// The backup of the switch, for `tools/rollback_remote_kernel6.py --backup`.
    pub backup: Option<PathBuf>,
    /// The running kernel after the restart (`uname -r`).
    pub release: String,
    /// What the Python tool prints as warnings along the way.
    pub notes: Vec<String>,
}

#[derive(Debug, Error)]
pub enum SystemError {
    #[error(transparent)]
    Ssh(#[from] SshError),

    #[error("the remote's Linux 6.18 files are missing: {}", list(missing))]
    Files { missing: Vec<PathBuf> },

    #[error("{} is {reason}", path.display())]
    BadFile { path: PathBuf, reason: String },

    #[error("{}: {error}", path.display())]
    Local {
        path: PathBuf,
        error: std::io::Error,
    },

    #[error("the remote runs kernel {0}: neither the stock 2.6.37 nor the 6.18 system")]
    UnknownKernel(String),

    #[error(
        "the remote's /data/busybox is missing or cannot run on this stock kernel: install the \
         runtime's stock-kernel part first. Nothing was changed"
    )]
    NoStockBusybox,

    #[error(
        "the remote's /data/init.sh is from an older Harmony-NG: a factory reset started on 6.18 \
         would not finish on the stock system. Update the remote first. Nothing was changed"
    )]
    OldInit,

    #[error("the remote has no UBI volume \"kernel\". Nothing was changed")]
    NoKernelVolume,

    #[error("the kernel ({size} bytes) does not fit the \"kernel\" volume ({volume} bytes). Nothing was changed")]
    KernelTooLarge { size: u64, volume: u64 },

    #[error(
        "the remote runs its previous root file system (rootfs.sqfs.old): this image did not \
         mount or gave no SSH there. Nothing was changed"
    )]
    FellBack,

    #[error(
        "this image is the remote's kernel6/rootfs.sqfs.failed: it did not mount or gave no SSH \
         there. Nothing was changed"
    )]
    FailedBefore,

    #[error(
        "{AUTHORIZED_KEYS} on the remote holds no Ed25519 key: the Linux 6.18 system's SSH \
         server takes Ed25519 keys only, so the remote would not be reachable after the restart. \
         Nothing was changed"
    )]
    NoEd25519Key,

    #[error("the data volume has {free_kb} KB free, {need_kb} KB needed. Nothing was changed")]
    Room { free_kb: u64, need_kb: u64 },

    #[error("the \"kernel\" volume holds {name}, not the running stock kernel {release}. Nothing was changed")]
    NotRunningKernel { name: String, release: String },

    #[error("no kept stock kernel for the U-Boot fallback. Nothing was changed")]
    NoKeptKernel,

    #[error(
        "writing the stock kernel to \"kernel2\" failed{0}. The \"kernel\" volume was not \
         touched: run this again"
    )]
    Fallback(String),

    #[error("{}", kernel_write_failed(detail, *fallback))]
    KernelWrite { detail: String, fallback: bool },

    #[error("on the remote, {what}: {detail}")]
    Command { what: String, detail: String },

    #[error("{0} on the remote does not match the local file")]
    Mismatch(String),

    #[error("the remote is back but not on the 6.18 root file system ({0})")]
    NotOnNewSystem(String),

    #[error(
        "the new root file system image did not mount or gave no SSH: the remote runs the \
         previous one"
    )]
    NewImageFailed,

    #[error(
        "the remote did not come back within 5 minutes. Unplug and plug the USB cable, then run \
         this again: it confirms the new system. Unconfirmed, the remote goes back to its \
         previous system at its next restart"
    )]
    NotBack,
}

impl SystemError {
    /// A short code for the apps' messages.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Ssh(_) => "unreachable",
            Self::Files { .. } | Self::BadFile { .. } => "kernel6_files",
            Self::Local { .. } => "backup",
            Self::UnknownKernel(_) => "kernel6_unknown",
            Self::NoStockBusybox | Self::OldInit => "kernel6_runtime",
            Self::NoKernelVolume | Self::KernelTooLarge { .. } | Self::NotRunningKernel { .. } => {
                "kernel6_volume"
            }
            Self::FellBack | Self::FailedBefore | Self::NewImageFailed => "kernel6_image",
            Self::NoEd25519Key => "kernel6_key",
            Self::Room { .. } => "space",
            Self::NoKeptKernel | Self::Fallback(_) => "kernel6_fallback",
            Self::KernelWrite { .. } => "kernel6_write",
            Self::Command { .. } | Self::Mismatch(_) => "kernel6_failed",
            Self::NotOnNewSystem(_) => "kernel6_not_back",
            Self::NotBack => "kernel6_timeout",
        }
    }
}

fn kernel_write_failed(detail: &str, fallback: bool) -> String {
    format!(
        "the kernel write failed{detail}. Run this again now, with the remote still connected.{}",
        if fallback {
            " (If the remote restarts first, it starts the stock kernel kept in \"kernel2\", with \
             USB network and SSH: run this again from there.)"
        } else {
            " Do not restart the remote: \"kernel2\" holds no checked stock kernel."
        }
    )
}

fn list(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The files of the 6.18 system, in a release bundle's layout (Setup's `Remote files`):
/// `kernel6/` (kernel, root file system image, `init`, `usb_gadget.sh`), `bin/` (`busybox`,
/// `dropbearmulti_musl`, `remote_ui`) and `factory_reset.sh`.
#[derive(Debug, Clone)]
pub struct Files {
    pub kernel: PathBuf,
    pub rootfs: PathBuf,
    /// Remote name in `kernel6/` and local file, in the Python tool's order.
    pub support: Vec<(&'static str, PathBuf)>,
    /// `/data/factory_reset.sh`: it must know the 6.18 system.
    pub reset_script: PathBuf,
    /// The bundle's static `remote_ui` (`keep_static_fallback`).
    pub static_remote_ui: PathBuf,
}

impl Files {
    pub fn from_bundle(dir: &Path) -> Self {
        let k6 = dir.join("kernel6");
        let bin = dir.join("bin");
        Self {
            kernel: k6.join("harmony-remote.uImage"),
            rootfs: k6.join("harmony-remote-rootfs.sqfs"),
            support: vec![
                ("init", k6.join("init")),
                ("usb_gadget.sh", k6.join("usb_gadget.sh")),
                ("busybox", bin.join("busybox")),
                ("dropbearmulti", bin.join("dropbearmulti_musl")),
            ],
            reset_script: dir.join("factory_reset.sh"),
            static_remote_ui: bin.join("remote_ui"),
        }
    }

    /// The files beside a runtime folder: a release bundle (`kernel6/` in it), or `remote/` of a
    /// checkout after the build (`build/output/kernel6_remote`, `build/kernel6_remote`,
    /// `remote/bin`), as the Python tool finds them.
    pub fn find(remote_dir: &Path) -> Self {
        if Self::present(remote_dir) {
            return Self::from_bundle(remote_dir);
        }
        let repo = remote_dir.parent().unwrap_or(remote_dir);
        let out = repo.join("build/output/kernel6_remote");
        let src = repo.join("build/kernel6_remote");
        let bin = remote_dir.join("bin");
        Self {
            kernel: out.join("harmony-remote.uImage"),
            rootfs: out.join("harmony-remote-rootfs.sqfs"),
            support: vec![
                ("init", src.join("init")),
                ("usb_gadget.sh", src.join("usb_gadget.sh")),
                ("busybox", bin.join("busybox")),
                ("dropbearmulti", bin.join("dropbearmulti_musl")),
            ],
            reset_script: remote_dir.join("factory_reset.sh"),
            static_remote_ui: bin.join("remote_ui"),
        }
    }

    /// Whether the bundle carries the 6.18 system at all (an older one has no `kernel6/`).
    pub fn present(dir: &Path) -> bool {
        dir.join("kernel6/harmony-remote.uImage").is_file()
    }

    /// The Python tool's `check_files`: every file there, the kernel a 6.18 remote kernel.
    pub fn check(&self) -> Result<(), SystemError> {
        let mut need = vec![self.kernel.clone(), self.rootfs.clone()];
        need.extend(self.support.iter().map(|(_, p)| p.clone()));
        need.push(self.reset_script.clone());
        let missing: Vec<PathBuf> = need.into_iter().filter(|p| !p.is_file()).collect();
        if !missing.is_empty() {
            return Err(SystemError::Files { missing });
        }
        let img = read(&self.kernel)?;
        let name = uimage_name(&img).map_err(|reason| SystemError::BadFile {
            path: self.kernel.clone(),
            reason,
        })?;
        if !name.contains("harmony") {
            return Err(SystemError::BadFile {
                path: self.kernel.clone(),
                reason: format!("{name}, not the 6.18 remote kernel"),
            });
        }
        Ok(())
    }
}

fn read(path: &Path) -> Result<Vec<u8>, SystemError> {
    fs::read(path).map_err(|error| SystemError::Local {
        path: path.to_owned(),
        error,
    })
}

pub fn md5_hex(data: &[u8]) -> String {
    hex(&Md5::digest(data))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What `uname -r` says the remote runs.
pub fn detect_mode(release: &str) -> Result<Mode, SystemError> {
    let rel = release.trim();
    if rel.starts_with("2.6.37") {
        Ok(Mode::Stock)
    } else if rel.contains("harmony") {
        Ok(Mode::Current)
    } else {
        Err(SystemError::UnknownKernel(rel.to_owned()))
    }
}

/// The image name of a U-Boot uImage (e.g. "Linux-2.6.37-ge384483").
pub fn uimage_name(img: &[u8]) -> Result<String, String> {
    if img.len() < 64 || be32(img, 0) != UIMAGE_MAGIC {
        return Err("not a U-Boot kernel image (uImage)".into());
    }
    let size = be32(img, 12) as usize + 64;
    if size > img.len() {
        return Err(format!(
            "a cut kernel image ({} of {size} bytes)",
            img.len()
        ));
    }
    let name = &img[32..64];
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    Ok(String::from_utf8_lossy(&name[..end]).into_owned())
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The uImage without the padding of a volume copy.
fn trimmed(img: &[u8]) -> &[u8] {
    &img[..(be32(img, 12) as usize + 64).min(img.len())]
}

/// Lines "<ubi0_N> <name> <bytes> <major:minor>" to {name: (node, bytes)}.
pub fn parse_volumes(out: &str) -> BTreeMap<String, (String, u64)> {
    let mut vols = BTreeMap::new();
    for line in out.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() == 4 {
            if let Ok(bytes) = p[2].parse() {
                vols.insert(p[1].to_owned(), (format!("/dev/{}", p[0]), bytes));
            }
        }
    }
    vols
}

fn ed25519_user_key_check() -> String {
    format!(
        "f={AUTHORIZED_KEYS}; [ -f \"$f\" ] && grep -v '^[[:blank:]]*#' \"$f\" | grep -v '{ED25519_KEY_SKIP}' | \
         grep -q '{ED25519_KEY_LINE}' && echo yes || echo no"
    )
}

fn mknods_cmd() -> String {
    format!(
        "for v in /sys/class/ubi/ubi0_*; do n=/dev/${{v##*/}}; [ -c $n ] || \
         {{ /data/busybox mknod $n c $(sed 's/:/ /' $v/dev) && echo $n >> {MADE_NODES}; }}; done"
    )
}

fn unmknods_cmd() -> String {
    format!("[ -f {MADE_NODES} ] && rm -f $(cat {MADE_NODES}) {MADE_NODES}; true")
}

/// Scripts lose CRLF (a Windows checkout has it).
fn script_bytes(local: &Path, data: Vec<u8>) -> Vec<u8> {
    let script = local.file_name().is_some_and(|n| n == "init")
        || local.extension().is_some_and(|e| e == "sh");
    if !script {
        return data;
    }
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i] == b'\r' && data.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        out.push(data[i]);
        i += 1;
    }
    out
}

fn first_line(command: &str) -> String {
    command
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .take(80)
        .collect()
}

/// The remote over SSH, with the Python tool's `Remote` methods.
struct Link<'a> {
    remote: &'a mut dyn Remote,
}

impl Link<'_> {
    /// `run(check=True)`.
    fn run(&mut self, command: &str) -> Result<String, SystemError> {
        let out = self.remote.exec(command, b"", RUN)?;
        if !out.success() {
            return Err(SystemError::Command {
                what: first_line(command),
                detail: if out.stderr_text().is_empty() {
                    out.status.map_or_else(
                        || "no exit status".to_owned(),
                        |s| format!("exit status {s}"),
                    )
                } else {
                    out.stderr_text().trim().to_owned()
                },
            });
        }
        Ok(out.stdout_text())
    }

    /// `run(check=False)`: its output, nothing when SSH failed.
    fn run_quietly(&mut self, command: &str, timeout: Duration) -> String {
        self.remote
            .exec(command, b"", timeout)
            .map(|out| out.stdout_text())
            .unwrap_or_default()
    }

    /// Copies `data` to `path` and checks its MD5 there.
    fn push(
        &mut self,
        data: &[u8],
        path: &str,
        progress: &mut dyn FnMut(Stage),
    ) -> Result<(), SystemError> {
        let total = data.len() as u64;
        let what = path.rsplit('/').next().unwrap_or(path).to_owned();
        let out = self
            .remote
            .exec_input(&format!("cat > '{path}'"), data, COPY, &mut |sent| {
                progress(Stage::Sending {
                    what: what.clone(),
                    sent,
                    total,
                })
            })?;
        if !out.success() {
            return Err(SystemError::Command {
                what: format!("copying to {path}"),
                detail: out.stderr_text().trim().to_owned(),
            });
        }
        let have = self.run(&format!("md5sum '{path}'"))?;
        if have.split_whitespace().next() != Some(md5_hex(data).as_str()) {
            return Err(SystemError::Mismatch(path.to_owned()));
        }
        Ok(())
    }

    /// Reads `path` into `local` and checks the copy's MD5 against the remote's.
    fn pull(
        &mut self,
        path: &str,
        local: &Path,
        volume: &str,
        progress: &mut dyn FnMut(Stage),
    ) -> Result<(), SystemError> {
        let fail = |error| SystemError::Local {
            path: local.to_owned(),
            error,
        };
        let file = fs::File::create(local).map_err(fail)?;
        let mut out = BufWriter::new(file);
        let (status, stderr) = self.remote.exec_to(
            &format!("cat '{path}'"),
            &mut out,
            READ_IDLE,
            &mut |bytes| {
                progress(Stage::BackingUp {
                    volume: volume.to_owned(),
                    bytes,
                })
            },
        )?;
        out.into_inner()
            .map_err(|e| fail(e.into_error()))?
            .sync_all()
            .map_err(fail)?;
        if status != Some(0) {
            return Err(SystemError::Command {
                what: format!("reading {path}"),
                detail: String::from_utf8_lossy(&stderr).trim().to_owned(),
            });
        }
        let copy = read(local)?;
        let have = self.run(&format!("md5sum '{path}'"))?;
        if have.split_whitespace().next() != Some(md5_hex(&copy).as_str()) {
            return Err(SystemError::Mismatch(format!("the copy of {path}")));
        }
        Ok(())
    }
}

/// The Python tool's `Installer`.
struct Installer<'a, 'p> {
    r: Link<'a>,
    files: &'a Files,
    progress: &'p mut dyn FnMut(Stage),
    mode: Mode,
    /// BusyBox prefix for the applets the stock BusyBox lacks.
    bb: &'static str,
    k6: &'static str,
    vols: BTreeMap<String, (String, u64)>,
    fallback: bool,
    rootfs_md5: String,
    notes: Vec<String>,
}

impl Installer<'_, '_> {
    fn note(&mut self, text: String) {
        (self.progress)(Stage::Note(text.clone()));
        self.notes.push(text);
    }

    fn md5_on_remote(&mut self, path: &str) -> Result<Option<String>, SystemError> {
        let out = self
            .r
            .run(&format!("{}md5sum '{path}' 2>/dev/null; true", self.bb))?;
        Ok(out.split_whitespace().next().map(str::to_owned))
    }

    fn probe(&mut self) -> Result<(), SystemError> {
        let release = self.r.run("uname -r")?;
        self.mode = detect_mode(&release)?;
        self.k6 = if self.mode == Mode::Stock {
            K6_STOCK
        } else {
            K6_CURRENT
        };
        if self.mode == Mode::Stock {
            self.bb = "/data/busybox ";
            let ok = self.r.run(
                "/data/busybox ubiupdatevol --help >/dev/null 2>&1 && /data/busybox stat / >/dev/null 2>&1 && echo ok; true",
            )?;
            if ok.trim() != "ok" {
                return Err(SystemError::NoStockBusybox);
            }
        }
        let pending = self
            .r
            .run("grep -c factory_reset_pending /data/init.sh 2>/dev/null; true")?;
        if matches!(pending.trim(), "" | "0") {
            return Err(SystemError::OldInit);
        }
        self.vols = parse_volumes(&self.r.run(VOLUMES_CMD)?);
        let Some((_, volume)) = self.vols.get("kernel").cloned() else {
            return Err(SystemError::NoKernelVolume);
        };
        let size = fs::metadata(&self.files.kernel)
            .map_err(|error| SystemError::Local {
                path: self.files.kernel.clone(),
                error,
            })?
            .len();
        if size > volume {
            return Err(SystemError::KernelTooLarge { size, volume });
        }
        if self.mode == Mode::Stock {
            // a stale mark from a remote taken back to stock while unconfirmed would make
            // /kernel6/init revert the reinstall at its first boot
            self.r.run_quietly(
                &format!("rm -f '{}/rootfs.unconfirmed'; true", self.k6),
                RUN,
            );
        } else if self.confirm()? {
            self.notes
                .push("the running 6.18 root file system is confirmed".into());
        } else if self.booted_rootfs()? == "rootfs.sqfs.old" {
            let have = self.r.run(&format!(
                "md5sum '{}/rootfs.sqfs' 2>/dev/null; true",
                self.k6
            ))?;
            if have.split_whitespace().next() == Some(self.rootfs_md5.as_str()) {
                return Err(SystemError::FellBack);
            }
        }
        let failed = self.r.run(&format!(
            "md5sum '{}/rootfs.sqfs.failed' 2>/dev/null; true",
            self.k6
        ))?;
        if failed.split_whitespace().next() == Some(self.rootfs_md5.as_str()) {
            return Err(SystemError::FailedBefore);
        }
        Ok(())
    }

    fn check_user_key(&mut self) -> Result<(), SystemError> {
        if self.r.run_quietly(&ed25519_user_key_check(), RUN).trim() == "yes" {
            Ok(())
        } else {
            Err(SystemError::NoEd25519Key)
        }
    }

    fn keep_static_fallback(&mut self) -> Result<(), SystemError> {
        if self.mode != Mode::Current
            || matches!(
                self.r.run_quietly(SHARED_REMOTE_UI_CHECK, RUN).trim(),
                "" | "0"
            )
        {
            return Ok(());
        }
        if self
            .r
            .run_quietly("[ -x /data/remote_ui.static ] && echo yes; true", RUN)
            .trim()
            == "yes"
        {
            return Ok(());
        }
        if !self.files.static_remote_ui.is_file() {
            self.notes.push(format!(
                "/data/remote_ui is a shared-library build and {} is missing: no static fallback \
                 for a root file system without its C library",
                self.files.static_remote_ui.display()
            ));
            return Ok(());
        }
        let data = read(&self.files.static_remote_ui)?;
        self.push_bytes(&data, "/data/remote_ui.static", "755")
    }

    fn keep_stock_kernel(&mut self, img: &[u8]) -> Result<(), SystemError> {
        let release = self.r.run("uname -r")?.trim().to_owned();
        let name = uimage_name(img).map_err(|reason| SystemError::BadFile {
            path: PathBuf::from("the \"kernel\" volume"),
            reason,
        })?;
        if !name.ends_with(&release) {
            return Err(SystemError::NotRunningKernel { name, release });
        }
        (self.progress)(Stage::KeepingStockKernel);
        let img = trimmed(img).to_vec();
        self.r.run(&format!("mkdir -p '{}'", self.k6))?;
        let k6 = self.k6;
        self.push_bytes(&img, &format!("{k6}/stock.uImage"), "644")?;
        self.push_bytes(
            md5_hex(&img).as_bytes(),
            &format!("{k6}/stock.uImage.md5"),
            "644",
        )?;
        self.push_bytes(release.as_bytes(), &format!("{k6}/stock.release"), "644")
    }

    fn has_stock_kernel(&mut self) -> Result<bool, SystemError> {
        Ok(self
            .r
            .run(&format!(
                "[ -s '{}/stock.uImage.md5' ] && echo yes; true",
                self.k6
            ))?
            .trim()
            == "yes")
    }

    fn stock_copy_valid(&mut self) -> Result<bool, SystemError> {
        let want = self
            .r
            .run(&format!(
                "cat {}/stock.uImage.md5 2>/dev/null; true",
                self.k6
            ))?
            .trim()
            .to_owned();
        let have = self.md5_on_remote(&format!("{}/stock.uImage", self.k6))?;
        Ok(!want.is_empty() && have.as_deref() == Some(want.as_str()))
    }

    fn stock_kernel_kept(&mut self) -> Result<bool, SystemError> {
        let kept = self
            .r
            .run(&format!("cat {}/stock.release 2>/dev/null; true", self.k6))?;
        let running = self.r.run("uname -r")?;
        if kept.trim() != running.trim() {
            return Ok(false);
        }
        self.stock_copy_valid()
    }

    fn ensure_stock_fallback(&mut self) -> Result<(), SystemError> {
        let Some((node, _)) = self.vols.get("kernel2").cloned() else {
            self.note(
                "no \"kernel2\" volume: U-Boot has no stock fallback if a kernel write is cut"
                    .into(),
            );
            return Ok(());
        };
        let (k6, bb) = (self.k6, self.bb);
        let want = self
            .r
            .run(&format!("cat {k6}/stock.uImage.md5 2>/dev/null; true"))?
            .trim()
            .to_owned();
        let size = self
            .r
            .run(&format!("{bb}wc -c < {k6}/stock.uImage 2>/dev/null; true"))?
            .trim()
            .to_owned();
        if want.is_empty() || size.is_empty() || !size.bytes().all(|b| b.is_ascii_digit()) {
            return Err(SystemError::NoKeptKernel);
        }
        let read_back = format!("{bb}dd if={node} bs={size} count=1 2>/dev/null | {bb}md5sum");
        let first = |s: String| s.split_whitespace().next().map(str::to_owned);
        if first(self.r.run_quietly(&read_back, RUN)).as_deref() == Some(want.as_str()) {
            self.fallback = true;
            return Ok(());
        }
        let out = self.r.run_quietly(
            &format!("{bb}ubiupdatevol {node} {k6}/stock.uImage 2>&1; echo \"rc=$?\""),
            RUN,
        );
        if !out.contains("rc=0") {
            return Err(SystemError::Fallback(format!(": {}", out.trim())));
        }
        if first(self.r.run_quietly(&read_back, RUN)).as_deref() != Some(want.as_str()) {
            return Err(SystemError::Fallback(" (read back differs)".into()));
        }
        self.fallback = true;
        Ok(())
    }

    fn booted_rootfs(&mut self) -> Result<String, SystemError> {
        let out = self.r.run(LOOP_BACKING)?;
        for line in out.lines() {
            let file = line.split(" (deleted)").next().unwrap_or("").trim();
            let name = file.rsplit('/').next().unwrap_or("");
            if name == "rootfs.sqfs" || name == "rootfs.sqfs.old" {
                return Ok(name.to_owned());
            }
        }
        Ok(String::new())
    }

    fn confirm(&mut self) -> Result<bool, SystemError> {
        if self.booted_rootfs()? != "rootfs.sqfs" {
            return Ok(false);
        }
        self.r
            .run("rm -f /mnt/data/kernel6/rootfs.unconfirmed; sync")?;
        Ok(true)
    }

    fn check_space(&mut self) -> Result<(), SystemError> {
        let len = |p: &Path| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mut need = len(&self.files.rootfs)
            + self.files.support.iter().map(|(_, p)| len(p)).sum::<u64>()
            + (1 << 20);
        if self.mode == Mode::Stock {
            if let Some((_, bytes)) = self.vols.get("kernel") {
                need += bytes;
            }
        }
        let out = self
            .r
            .run(&format!("{}df -k /mnt/data | sed -n 2p; true", self.bb))?;
        let fields: Vec<&str> = out.split_whitespace().collect();
        if let Some(free) = fields.get(3).and_then(|f| f.parse::<u64>().ok()) {
            if free * 1024 < need {
                return Err(SystemError::Room {
                    free_kb: free,
                    need_kb: need / 1024,
                });
            }
        }
        Ok(())
    }

    fn backup(&mut self, dir: &Path, kept: bool) -> Result<(), SystemError> {
        fs::create_dir_all(dir).map_err(|error| SystemError::Local {
            path: dir.to_owned(),
            error,
        })?;
        let mounted = self.r.run("cat /proc/mounts")?;
        let mut vols: Vec<(String, String)> = self
            .vols
            .iter()
            .map(|(name, (node, _))| (node.clone(), name.clone()))
            .collect();
        vols.sort();
        for (node, name) in vols {
            let base = node.rsplit('/').next().unwrap_or(&node).to_owned();
            let local = dir.join(format!("{base}-{name}.img"));
            if kept && name == "kernel" {
                let path = format!("{}/stock.uImage", self.k6);
                self.r.pull(&path, &local, &name, self.progress)?;
                continue;
            }
            if let Err(e) = self.r.pull(&node, &local, &name, self.progress) {
                // only a mounted volume can change meanwhile; a full disk or a lost connection
                // leaves no usable copy
                if !matches!(e, SystemError::Mismatch(_))
                    || !mounted.contains(&format!("ubi0:{name} "))
                {
                    return Err(e);
                }
                self.note(format!(
                    "{name} changed while it was read (mounted): the copy is from one moment of it"
                ));
            }
        }
        Ok(())
    }

    fn push_atomic(&mut self, local: &Path, path: &str, mode: &str) -> Result<(), SystemError> {
        let data = script_bytes(local, read(local)?);
        self.push_bytes(&data, path, mode)
    }

    fn push_bytes(&mut self, data: &[u8], path: &str, mode: &str) -> Result<(), SystemError> {
        if self.md5_on_remote(path)?.as_deref() == Some(md5_hex(data).as_str()) {
            return Ok(());
        }
        self.r.push(data, &format!("{path}.tmp"), self.progress)?;
        self.r.run(&format!(
            "chmod {mode} '{path}.tmp' && mv -f '{path}.tmp' '{path}'"
        ))?;
        Ok(())
    }

    fn stage(&mut self) -> Result<(), SystemError> {
        let k6 = self.k6;
        self.r.run(&format!(
            "mkdir -p '{k6}'; rm -f '{k6}'/*.tmp '{k6}/rootfs.sqfs.failed'; true"
        ))?;
        for (dst, src) in self.files.support.clone() {
            self.push_atomic(&src, &format!("{k6}/{dst}"), "755")?;
        }
        let reset = self.files.reset_script.clone();
        self.push_atomic(&reset, "/data/factory_reset.sh", "755")?;
        let current = self.md5_on_remote(&format!("{k6}/rootfs.sqfs"))?.as_deref()
            == Some(self.rootfs_md5.as_str());
        let rootfs = self.files.rootfs.clone();
        match self.mode {
            Mode::Stock => {
                self.push_bytes(
                    b"Deploy the 6.18 remote runtime before starting the UI.\n",
                    &format!("{k6}/ui-upgrade-pending"),
                    "644",
                )?;
                let keep = if current {
                    format!("mv -f '{k6}/rootfs.sqfs' '{k6}/rootfs.sqfs.new'")
                } else {
                    format!("rm -f '{k6}/rootfs.sqfs'")
                };
                self.r
                    .run(&format!("rm -f '{k6}/rootfs.sqfs.old'; {keep}; true"))?;
                if !current {
                    self.push_atomic(&rootfs, &format!("{k6}/rootfs.sqfs.new"), "644")?;
                }
            }
            Mode::Current if current => {
                self.r.run(&format!("rm -f '{k6}/rootfs.sqfs.new'; true"))?;
                self.notes
                    .push("the root file system image is current".into());
            }
            Mode::Current => {
                self.push_atomic(&rootfs, &format!("{k6}/rootfs.sqfs.new"), "644")?;
            }
        }
        Ok(())
    }

    fn write_kernel(&mut self) -> Result<(), SystemError> {
        (self.progress)(Stage::WritingKernel);
        let (node, _) = self.vols["kernel"].clone();
        let kernel = read(&self.files.kernel)?;
        let bb = self.bb;
        self.r.push(&kernel, "/tmp/k6.uImage", self.progress)?;
        let out = self.r.run_quietly(
            &format!("{bb}ubiupdatevol {node} /tmp/k6.uImage 2>&1; echo \"rc=$?\""),
            RUN,
        );
        let back = self.r.run_quietly(
            &format!(
                "{bb}dd if={node} bs={} count=1 2>/dev/null | {bb}md5sum",
                kernel.len()
            ),
            RUN,
        );
        self.r.run_quietly("rm -f /tmp/k6.uImage; true", RUN);
        if !out.contains("rc=0")
            || back.split_whitespace().next() != Some(md5_hex(&kernel).as_str())
        {
            if self.mode == Mode::Current {
                self.r
                    .run_quietly(&format!("rm -f '{}/rootfs.sqfs.new'; true", self.k6), RUN);
            }
            return Err(SystemError::KernelWrite {
                detail: if out.contains("rc=0") {
                    " (read back differs)".into()
                } else {
                    format!(": {}", out.trim())
                },
                fallback: self.fallback,
            });
        }
        Ok(())
    }

    fn restart(&mut self) {
        (self.progress)(Stage::Restarting);
        let bb = self.bb;
        self.r.run_quietly(
            &format!(
                "{bb}sync; /bin/sh -c true && ({bb}setsid {bb}sh -c 'sleep 2; {bb}reboot' \
                 >/dev/null 2>&1 </dev/null &)"
            ),
            RESTART,
        );
    }

    /// The switch and update up to the restart (the Python tool's `main()` after `probe`).
    fn run(&mut self, backup_dir: &Path) -> Result<Option<PathBuf>, SystemError> {
        self.check_space()?;
        let mut backup = None;
        let result = (|| {
            match self.mode {
                Mode::Stock => {
                    self.r.run(&mknods_cmd())?;
                    let kept = self.stock_kernel_kept()?;
                    self.backup(backup_dir, kept)?;
                    backup = Some(backup_dir.to_owned());
                    if kept {
                        self.notes.push(
                            "the stock kernel is already kept on the remote (a previous run): \
                             reusing it"
                                .into(),
                        );
                    } else {
                        let img = self.stock_kernel_image(backup_dir)?;
                        self.keep_stock_kernel(&img)?;
                    }
                    self.ensure_stock_fallback()?;
                }
                Mode::Current => {
                    if self.stock_copy_valid()? {
                        self.ensure_stock_fallback()?;
                    } else if !self.has_stock_kernel()? {
                        self.notes.push(
                            "no copy of the stock kernel on the remote (installed by an older \
                             tool): the factory reset and the automatic way back need it"
                                .into(),
                        );
                    }
                }
            }
            self.keep_static_fallback()?;
            self.stage()?;
            self.write_kernel()
        })();
        if self.mode == Mode::Stock {
            self.r.run_quietly(&unmknods_cmd(), RUN);
        }
        result.map(|()| backup)
    }

    /// The "kernel" volume as the backup has it.
    fn stock_kernel_image(&mut self, dir: &Path) -> Result<Vec<u8>, SystemError> {
        let found: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|error| SystemError::Local {
                path: dir.to_owned(),
                error,
            })?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("ubi0_") && n.ends_with("-kernel.img"))
            })
            .collect();
        match found.as_slice() {
            [one] => read(one),
            _ => Err(SystemError::NoKernelVolume),
        }
    }
}

/// How long [`install`] waits for the remote after the restart.
#[derive(Debug, Clone, Copy)]
pub struct Wait {
    pub first: Duration,
    pub poll: Duration,
    pub attempts: u32,
}

impl Default for Wait {
    /// The Python tool's: 20 s, then every 5 s for 5 minutes.
    fn default() -> Self {
        Self {
            first: Duration::from_secs(20),
            poll: Duration::from_secs(5),
            attempts: 60,
        }
    }
}

/// What the remote runs, without changing anything: `Ok(mode)` when [`install`] can run.
pub fn plan(remote: &mut dyn Remote, files: &Files) -> Result<Mode, SystemError> {
    files.check()?;
    let rootfs_md5 = md5_hex(&read(&files.rootfs)?);
    let mut progress = |_: Stage| {};
    let mut inst = Installer {
        r: Link { remote },
        files,
        progress: &mut progress,
        mode: Mode::Stock,
        bb: "",
        k6: K6_STOCK,
        vols: BTreeMap::new(),
        fallback: false,
        rootfs_md5,
        notes: Vec::new(),
    };
    let release = inst.r.run("uname -r")?;
    let mode = detect_mode(&release)?;
    inst.check_user_key()?;
    Ok(mode)
}

/// Switches a stock remote to the Linux 6.18 system, or updates a 6.18 one, and waits for it to
/// come back confirmed. `backups`: the folder the switch's `remote-<date>/` goes in.
/// `reconnect`: a new session with the same remote after the restart (`None` while it is not
/// back). The caller has asked the person ([`WARNING`]) and deploys the 6.18 runtime afterwards.
pub fn install(
    remote: &mut dyn Remote,
    files: &Files,
    backups: &Path,
    reconnect: &mut dyn FnMut() -> Option<Box<dyn Remote>>,
    wait: Wait,
    progress: &mut dyn FnMut(Stage),
) -> Result<Installed, SystemError> {
    progress(Stage::Checking);
    files.check()?;
    let rootfs_md5 = md5_hex(&read(&files.rootfs)?);
    let backup_dir = backups.join(format!(
        "remote-{}",
        crate::hub::backup::timestamp(SystemTime::now()).replace('_', "-")
    ));
    let mut inst = Installer {
        r: Link { remote },
        files,
        progress,
        mode: Mode::Stock,
        bb: "",
        k6: K6_STOCK,
        vols: BTreeMap::new(),
        fallback: false,
        rootfs_md5: rootfs_md5.clone(),
        notes: Vec::new(),
    };
    inst.probe()?;
    inst.check_user_key()?;
    let backup = inst.run(&backup_dir)?;
    inst.restart();
    let mode = inst.mode;
    let mut notes = std::mem::take(&mut inst.notes);
    let progress = inst.progress;
    progress(Stage::Waiting);
    let release = wait_back(reconnect, &rootfs_md5, wait)?;
    notes.push(format!("back: {release}, root file system confirmed"));
    Ok(Installed {
        mode,
        backup,
        release,
        notes,
    })
}

fn wait_back(
    reconnect: &mut dyn FnMut() -> Option<Box<dyn Remote>>,
    rootfs_md5: &str,
    wait: Wait,
) -> Result<String, SystemError> {
    std::thread::sleep(wait.first);
    for attempt in 0..wait.attempts {
        if attempt > 0 {
            std::thread::sleep(wait.poll);
        }
        let Some(mut session) = reconnect() else {
            continue;
        };
        let mut r = Link {
            remote: session.as_mut(),
        };
        let release = r.run("uname -r")?.trim().to_owned();
        let root = r.run("grep -c '^overlay / overlay' /proc/mounts; true")?;
        let mut probe = Installer {
            r,
            files: &Files::from_bundle(Path::new("")),
            progress: &mut |_| {},
            mode: Mode::Current,
            bb: "",
            k6: K6_CURRENT,
            vols: BTreeMap::new(),
            fallback: false,
            rootfs_md5: rootfs_md5.to_owned(),
            notes: Vec::new(),
        };
        let booted = probe.booted_rootfs()?;
        if detect_mode(&release).ok() != Some(Mode::Current) || root.trim() != "1" {
            return Err(SystemError::NotOnNewSystem(release));
        }
        let have = probe
            .r
            .run("md5sum '/mnt/data/kernel6/rootfs.sqfs' 2>/dev/null; true")?;
        if booted != "rootfs.sqfs" || have.split_whitespace().next() != Some(rootfs_md5) {
            return Err(SystemError::NewImageFailed);
        }
        probe
            .r
            .run("rm -f /mnt/data/kernel6/rootfs.unconfirmed; sync")?;
        return Ok(release);
    }
    Err(SystemError::NotBack)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub_ssh::Output;
    use std::collections::VecDeque;
    use std::io::Write;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// Answers from the Python tool's transcript; checks each command against it.
    struct Replay {
        entries: std::rc::Rc<std::cell::RefCell<VecDeque<serde_json::Value>>>,
        case: String,
    }

    impl Replay {
        fn next(&mut self, kind: &str, command: &str) -> serde_json::Value {
            let entry = self
                .entries
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| panic!("{}: no entry left for {kind} {command}", self.case));
            assert_eq!(
                (entry[0].as_str().unwrap(), entry[1].as_str().unwrap_or("")),
                (kind, command),
                "{}: the command differs",
                self.case
            );
            entry
        }
    }

    impl Remote for Replay {
        fn exec(&mut self, command: &str, input: &[u8], _: Duration) -> Result<Output, SshError> {
            if !input.is_empty() || command.starts_with("cat > ") {
                let e = self.next("send", command);
                assert_eq!(
                    e[2].as_str().unwrap(),
                    md5_hex(input),
                    "{}: {command}",
                    self.case
                );
                assert_eq!(e[3].as_u64().unwrap(), input.len() as u64);
                return Ok(Output {
                    status: Some(0),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                });
            }
            let e = self.next("run", command);
            Ok(Output {
                status: Some(e[3].as_u64().unwrap() as u32),
                stdout: e[2].as_str().unwrap().as_bytes().to_vec(),
                stderr: Vec::new(),
            })
        }

        fn exec_to(
            &mut self,
            command: &str,
            out: &mut dyn Write,
            _: Duration,
            progress: &mut dyn FnMut(u64),
        ) -> Result<(Option<u32>, Vec<u8>), SshError> {
            let e = self.next("read", command);
            let data = unhex(e[2].as_str().unwrap());
            out.write_all(&data).unwrap();
            progress(data.len() as u64);
            Ok((Some(0), Vec::new()))
        }

        fn host(&self) -> &str {
            "192.168.2.1"
        }
    }

    fn fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../tests/fixtures/install_remote_kernel6_transcript.json"
        ))
        .unwrap()
    }

    fn bundle(fixture: &serde_json::Value) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, data) in fixture["bundle"].as_object().unwrap() {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, unhex(data.as_str().unwrap())).unwrap();
        }
        dir
    }

    fn replay(case: &str) -> (Result<Installed, SystemError>, VecDeque<serde_json::Value>) {
        let fixture = fixture();
        let dir = bundle(&fixture);
        let backups = tempfile::tempdir().unwrap();
        let mut log: VecDeque<serde_json::Value> = fixture[case]["log"]
            .as_array()
            .unwrap()
            .iter()
            .cloned()
            .collect();
        // the first is the Python tool's check that it can log in: the caller's session here
        assert_eq!(log.pop_front().unwrap()[0], "reconnect");
        let entries = std::rc::Rc::new(std::cell::RefCell::new(log));
        let mut first = Replay {
            entries: entries.clone(),
            case: case.to_owned(),
        };
        let e2 = entries.clone();
        let name = case.to_owned();
        let mut reconnect = move || -> Option<Box<dyn Remote>> {
            let mut q = e2.borrow_mut();
            // the restart's mark, then the new session
            if q.front().is_some_and(|e| e[0] == "restart") {
                q.pop_front();
            }
            let e = q.pop_front().expect("a reconnect");
            assert_eq!(e[0], "reconnect", "{name}");
            Some(Box::new(Replay {
                entries: e2.clone(),
                case: name.clone(),
            }))
        };
        let wait = Wait {
            first: Duration::ZERO,
            poll: Duration::ZERO,
            attempts: 1,
        };
        let result = install(
            &mut first,
            &Files::from_bundle(dir.path()),
            backups.path(),
            &mut reconnect,
            wait,
            &mut |_| {},
        );
        if let Ok(done) = &result {
            if let Some(b) = &done.backup {
                // every volume, named as the rollback tool reads them
                let names: Vec<String> = fs::read_dir(b)
                    .unwrap()
                    .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect();
                assert!(names.contains(&"ubi0_0-kernel.img".to_owned()), "{names:?}");
                assert_eq!(names.len(), 6);
            }
        }
        let rest = entries.borrow().clone();
        (result, rest)
    }

    #[test]
    fn sends_what_the_python_tool_sends() {
        for case in [
            "stock",
            "stock-rerun",
            "update",
            "update-current",
            "update-shared-ui",
        ] {
            let (result, rest) = replay(case);
            let done = result.unwrap_or_else(|e| panic!("{case}: {e}"));
            assert_eq!(rest.len(), 1, "{case}: entries left: {rest:?}");
            assert_eq!(rest[0][0], "done");
            assert_eq!(
                rest[0][1].as_bool().unwrap(),
                done.backup.is_some(),
                "{case}"
            );
            assert_eq!(done.release, "6.18.65-harmony");
        }
    }

    #[test]
    fn stops_where_the_python_tool_stops() {
        for (case, want) in [
            ("stock-rsa", "kernel6_key"),
            ("stock-old-init", "kernel6_runtime"),
            ("update-fell-back", "kernel6_image"),
        ] {
            let (result, rest) = replay(case);
            let err = result.err().unwrap_or_else(|| panic!("{case}: no error"));
            assert_eq!(err.code(), want, "{case}: {err}");
            assert_eq!(rest.len(), 1, "{case}: entries left: {rest:?}");
            assert_eq!(rest[0][0], "error");
        }
    }

    #[test]
    fn pure_functions() {
        assert_eq!(detect_mode("2.6.37-ge384483\n").unwrap(), Mode::Stock);
        assert_eq!(detect_mode("6.18.65-harmony").unwrap(), Mode::Current);
        assert!(detect_mode("4.15.330").is_err());
        let vols = parse_volumes("ubi0_0 kernel 4096 253:1\nbad line\nubi0_1 kernel2 x 253:2\n");
        assert_eq!(vols["kernel"], ("/dev/ubi0_0".to_owned(), 4096));
        assert_eq!(vols.len(), 1);
        assert_eq!(
            script_bytes(Path::new("x/init"), b"a\r\nb\r\n\rc".to_vec()),
            b"a\nb\n\rc"
        );
        assert_eq!(
            script_bytes(Path::new("x/busybox"), b"a\r\n".to_vec()),
            b"a\r\n"
        );
        assert!(uimage_name(b"short").is_err());
    }

    #[test]
    fn the_key_patterns_are_the_python_tools() {
        let py = include_str!("../../../../tools/install_remote_kernel6.py");
        assert!(py.contains(&format!("ED25519_KEY_SKIP = r\"{ED25519_KEY_SKIP}\"")));
        assert!(py.contains(SHARED_REMOTE_UI_CHECK));
    }
}
