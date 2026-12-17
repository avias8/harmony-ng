//! What a Hub on the 6.18 system has to spare, read before an update changes anything, and what
//! its services and radios do, read before and after one.
//!
//! Only reads: no service is stopped, nothing is written to the Hub. [`room`] repeats the choices
//! of [`super::deploy`] (a new copy next to the old one, or through RAM when flash is short) on the
//! Hub's own figures, so an update that cannot fit is refused while the old one still runs.

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use thiserror::Error;

use crate::hub::deploy::{md5_hex, Payload, HASH_PATTERN};
use crate::hub::system::STOCK_FIRMWARE;
use crate::hub_ssh::{Remote, SshError};

const QUICK: Duration = Duration::from_secs(60);
/// Below this much available memory an update is not started. A 32 MB Hub has about 11 MB
/// available in normal use, and the update itself needs little besides the staged file.
pub const MIN_MEMORY_KB: u64 = 4096;
/// Left available on top of a file that waits in RAM.
const STAGE_MARGIN_KB: u64 = 2048;
/// The spare room the deploy asks for with each file.
const FILE_MARGIN_KB: u64 = 32;
const ASSETS: &str = "/cache/www/assets/";

/// `name value…` lines. BusyBox only, and each line stands alone, so one missing tool loses one
/// figure and not the rest.
const SNAPSHOT: &str = r#"awk '/^(MemTotal|MemAvailable|SwapTotal|SwapFree):/{sub(":","",$1); print "mem", $1, $2}' /proc/meminfo 2>/dev/null
for d in /tmp /data /cache /etc/init.d; do a=$( (/cache/bin/busybox df -k "$d" 2>/dev/null || df -k "$d" 2>/dev/null) | awk 'END { if (NR > 1 && NF >= 5) print $(NF-4), $(NF-2) }'); echo "df $d $a"; done
echo "version $(head -c 40 /data/harmony/VERSION 2>/dev/null)"
for p in hub_daemon hub_rf hub_btstack; do pidof $p >/dev/null 2>&1 && echo "service $p"; done
[ -e /sys/class/bluetooth/hci0 ] && echo "hci0"
[ -f /data/harmony/bt_disabled.conf ] && echo "bluetooth_off"
for f in csr8811-a06.psr csr8811-a08.psr csr8811-a08-pb1.psr; do [ -s "/lib/firmware/$f" ] || echo "bluetooth_file_missing $f"; done
ps 2>/dev/null | grep -v grep | grep -q 'update\.sh.* apply' && echo "updating"
s=$(sed -n 's/^state=//p' /tmp/hub_update.state 2>/dev/null | head -n 1); [ -n "$s" ] && echo "update_state $s"
s=$(sed -n 's/.*"state":"\([a-z_]*\)".*/\1/p' /data/harmony/last_update_health.json 2>/dev/null | head -n 1); [ -n "$s" ] && echo "update_health $s"
echo "oom $(dmesg 2>/dev/null | grep -ci 'out of memory\|oom-kill')"
echo "crashes $(ls /data/harmony/crashlogs 2>/dev/null | wc -l)"
true"#;

/// A file system's size and free room, in KB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub total_kb: u64,
    pub free_kb: u64,
}

/// What the Hub reports about itself. No address, name, serial number or network.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub version: Option<String>,
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub swap_total_kb: Option<u64>,
    pub swap_free_kb: Option<u64>,
    pub space: HashMap<String, Space>,
    pub services: Vec<String>,
    /// The Bluetooth adapter answered the kernel (`hci0`).
    pub hci0: bool,
    pub bluetooth_off: bool,
    /// The radio's settings files from the Logitech firmware that are not on the Hub
    /// ([`super::bt_firmware`] puts them back).
    pub bluetooth_files_missing: Vec<&'static str>,
    /// An update started on the Hub itself runs now.
    pub updating: bool,
    pub update_state: Option<String>,
    pub update_health: Option<String>,
    pub out_of_memory: u64,
    pub crashes: u64,
}

fn word(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()
        && text.len() <= 40
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c)))
    .then(|| text.to_owned())
}

impl Snapshot {
    pub fn read(remote: &mut dyn Remote) -> Result<Self, SshError> {
        Ok(Self::parse(
            &remote.exec(SNAPSHOT, b"", QUICK)?.stdout_text(),
        ))
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let number = |i: usize| words.get(i).and_then(|w| w.parse::<u64>().ok());
            match words.as_slice() {
                ["mem", "MemTotal", _] => s.mem_total_kb = number(2),
                ["mem", "MemAvailable", _] => s.mem_available_kb = number(2),
                ["mem", "SwapTotal", _] => s.swap_total_kb = number(2),
                ["mem", "SwapFree", _] => s.swap_free_kb = number(2),
                ["df", place, _, _] => {
                    // 0 KB in all is a file system without a usable figure
                    if let (Some(total_kb @ 1..), Some(free_kb)) = (number(2), number(3)) {
                        s.space
                            .insert((*place).to_owned(), Space { total_kb, free_kb });
                    }
                }
                ["version", v] => s.version = word(v),
                ["service", name] => s.services.extend(word(name)),
                ["hci0"] => s.hci0 = true,
                ["bluetooth_off"] => s.bluetooth_off = true,
                ["bluetooth_file_missing", name] => s
                    .bluetooth_files_missing
                    .extend(STOCK_FIRMWARE.iter().copied().find(|f| f == name)),
                ["updating"] => s.updating = true,
                ["update_state", v] => s.update_state = word(v),
                ["update_health", v] => s.update_health = word(v),
                ["oom", _] => s.out_of_memory = number(1).unwrap_or(0),
                ["crashes", _] => s.crashes = number(1).unwrap_or(0),
                _ => {}
            }
        }
        s
    }

    /// 32 for a Hub with 32 MB of RAM (the kernel keeps some of it), 64 for the usual one.
    pub fn memory_class_mb(&self) -> Option<u64> {
        self.mem_total_kb.map(|kb| match kb {
            0..=32_768 => 32,
            32_769..=65_536 => 64,
            _ => kb.div_ceil(1024).next_power_of_two(),
        })
    }

    pub fn bluetooth(&self) -> &'static str {
        match (self.bluetooth_off, self.hci0) {
            (true, _) => "Turned off",
            (_, false) if !self.bluetooth_files_missing.is_empty() => "Settings file missing",
            (_, false) => "Not detected",
            _ if self.running("hub_btstack") => "Running",
            _ => "Detected, service not running",
        }
    }

    pub fn running(&self, service: &str) -> bool {
        self.services.iter().any(|s| s == service)
    }

    /// Label and value for the screen and for copied details.
    pub fn rows(&self) -> Vec<(&'static str, String)> {
        let kb = |v: Option<u64>| v.map_or_else(|| "Unknown".to_owned(), |v| format!("{v} KB"));
        let space = |place: &str| kb(self.space.get(place).map(|s| s.free_kb));
        let running = |s| {
            if self.running(s) {
                "Running"
            } else {
                "Not running"
            }
            .to_owned()
        };
        vec![
            (
                "Hub software",
                self.version.clone().unwrap_or_else(|| "Unknown".into()),
            ),
            (
                "Memory model",
                self.memory_class_mb()
                    .map_or_else(|| "Unknown".into(), |mb| format!("{mb} MB")),
            ),
            ("Memory", kb(self.mem_total_kb)),
            ("Available memory", kb(self.mem_available_kb)),
            (
                "Compressed swap",
                match (self.swap_total_kb, self.swap_free_kb) {
                    (Some(total @ 1..), Some(free)) => {
                        format!("{} of {total} KB used", total.saturating_sub(free))
                    }
                    (Some(0), _) => "Off".into(),
                    _ => "Unknown".into(),
                },
            ),
            ("Free storage", space("/data")),
            ("Free cache storage", space("/cache")),
            ("Free temporary storage", space("/tmp")),
            ("Hub service", running("hub_daemon")),
            ("Remote radio", running("hub_rf")),
            ("Bluetooth", self.bluetooth().into()),
            (
                "Last update on the Hub",
                match (&self.update_state, &self.update_health) {
                    (None, None) => "No record".into(),
                    (state, health) => [state, health]
                        .into_iter()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", "),
                },
            ),
            ("Out-of-memory events", self.out_of_memory.to_string()),
            ("Crash records", self.crashes.to_string()),
        ]
    }

    /// The copied summary: versions, figures and states only.
    pub fn text(&self, setup_version: &str) -> String {
        let mut out = format!("Harmony-NG Setup {setup_version}\nHub diagnostic, read only\n");
        for (label, value) in self.rows() {
            out.push_str(&format!("{label}: {value}\n"));
        }
        out
    }
}

/// Why an update is not started. Nothing on the Hub was changed.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Blocked {
    #[error(
        "The Hub is installing an update of its own. Wait until it finishes, then check again"
    )]
    Updating,
    #[error(
        "The Hub has {available_kb} KB of memory available and this update needs {needed_kb} KB. \
         Unplug the Hub's power, plug it in again, wait two minutes and check again"
    )]
    Memory { available_kb: u64, needed_kb: u64 },
    #[error(
        "The Hub has {free_kb} KB of temporary storage and this update needs {needed_kb} KB. \
         Unplug the Hub's power, plug it in again, wait two minutes and check again"
    )]
    Temporary { free_kb: u64, needed_kb: u64 },
    #[error(
        "The Hub has {free_kb} KB of storage free and {file} needs {needed_kb} KB. Remove a plugin \
         or custom icons you no longer use in the Hub's web page, then check again. Setup doesn't \
         delete your settings to make room"
    )]
    Storage {
        free_kb: u64,
        needed_kb: u64,
        file: String,
    },
}

/// What an update will do to a Hub that has room for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Room {
    pub files: usize,
    pub bytes: u64,
    /// The largest file that waits in RAM, because flash cannot hold it next to the old one.
    pub staged_kb: u64,
    /// The least free flash while it runs.
    pub lowest_free_kb: Option<u64>,
}

#[derive(Debug, Error)]
pub enum RoomError {
    #[error(transparent)]
    Ssh(#[from] SshError),
    #[error("{}: {error}", path.display())]
    Local {
        path: PathBuf,
        error: std::io::Error,
    },
    #[error("{0}")]
    Blocked(#[from] Blocked),
}

/// One file of the update, against the copy on the Hub.
struct Item {
    dst: String,
    size: u64,
    md5: String,
}

/// The Hub's files: MD5 and size by path.
type OnHub = HashMap<String, (String, u64)>;

fn parse_files(text: &str) -> OnHub {
    let mut files = OnHub::new();
    for line in text.lines() {
        let Some((kind, rest)) = line.split_once(' ') else {
            continue;
        };
        let mut words = rest.split_whitespace();
        let (Some(value), Some(path), None) = (words.next(), words.next(), words.next()) else {
            continue;
        };
        let entry = files.entry(path.to_owned()).or_default();
        match kind {
            "md5" => entry.0 = value.to_lowercase(),
            "size" => entry.1 = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    files
}

/// Whether the files of `payload` that differ fit on the Hub, in the order the deploy sends them.
pub fn room(
    remote: &mut dyn Remote,
    payload: &Payload,
    snapshot: &Snapshot,
) -> Result<Room, RoomError> {
    let mut items = Vec::new();
    for (path, dst) in payload.destinations() {
        let data = fs::read(&path).map_err(|error| RoomError::Local { path, error })?;
        items.push(Item {
            dst,
            size: data.len() as u64,
            md5: md5_hex(&data),
        });
    }
    let out = remote.exec(
        &format!(
            "md5sum {HASH_PATTERN} 2>/dev/null | sed 's/^/md5 /'; \
             stat -c 'size %s %n' {HASH_PATTERN} 2>/dev/null; true"
        ),
        b"",
        Duration::from_secs(120),
    )?;
    Ok(plan(&items, &parse_files(&out.stdout_text()), snapshot)?)
}

fn plan(items: &[Item], hub: &OnHub, snapshot: &Snapshot) -> Result<Room, Blocked> {
    if snapshot.updating {
        return Err(Blocked::Updating);
    }
    if let Some(available_kb) = snapshot.mem_available_kb {
        if available_kb < MIN_MEMORY_KB {
            return Err(Blocked::Memory {
                available_kb,
                needed_kb: MIN_MEMORY_KB,
            });
        }
    }
    // Places on one partition have the same figures: they share their room.
    let mut free: Vec<(Space, u64)> = Vec::new();
    let mut place = HashMap::new();
    for (name, space) in &snapshot.space {
        let index = free
            .iter()
            .position(|(s, _)| s == space)
            .unwrap_or_else(|| {
                free.push((*space, space.free_kb));
                free.len() - 1
            });
        place.insert(name.as_str(), index);
    }
    let kb = |bytes: u64| bytes.div_ceil(1024);
    // What the deploy removes once, when a web file does not fit
    let mut old_assets: u64 = hub
        .iter()
        .filter(|(path, _)| {
            path.strip_prefix(ASSETS).is_some_and(|n| !n.contains('/'))
                && !items.iter().any(|i| i.dst == **path)
        })
        .map(|(_, (_, size))| kb(*size))
        .sum();
    let mut room = Room::default();
    for item in items {
        let old = hub.get(&item.dst);
        if old.is_some_and(|(md5, _)| *md5 == item.md5) {
            continue;
        }
        room.files += 1;
        room.bytes += item.size;
        let top = if item.dst.starts_with("/etc/") {
            "/etc/init.d"
        } else if item.dst.starts_with("/cache/") {
            "/cache"
        } else {
            "/data"
        };
        // Unknown room is left to the check the deploy makes before each file.
        let Some(&index) = place.get(top) else {
            continue;
        };
        let old_kb = old.map_or(0, |(_, size)| kb(*size));
        let (size_kb, needed_kb) = (kb(item.size), kb(item.size) + FILE_MARGIN_KB);
        let left = &mut free[index].1;
        if *left + old_kb < needed_kb && item.dst.starts_with("/cache/www/") {
            *left += std::mem::take(&mut old_assets);
        }
        if *left < needed_kb {
            if *left + old_kb < needed_kb {
                return Err(Blocked::Storage {
                    free_kb: *left,
                    needed_kb,
                    file: item.dst.rsplit('/').next().unwrap_or_default().to_owned(),
                });
            }
            room.staged_kb = room.staged_kb.max(size_kb);
        } else {
            // the new copy lies next to the old one for a moment
            let low = *left - size_kb;
            room.lowest_free_kb = Some(room.lowest_free_kb.map_or(low, |l| l.min(low)));
        }
        *left = (*left + old_kb).saturating_sub(size_kb);
        let low = *left;
        room.lowest_free_kb = Some(room.lowest_free_kb.map_or(low, |l| l.min(low)));
    }
    if room.staged_kb > 0 {
        if let Some(tmp) = snapshot.space.get("/tmp") {
            if tmp.free_kb < room.staged_kb {
                return Err(Blocked::Temporary {
                    free_kb: tmp.free_kb,
                    needed_kb: room.staged_kb,
                });
            }
        }
        if let Some(available_kb) = snapshot.mem_available_kb {
            let needed_kb = room.staged_kb + STAGE_MARGIN_KB;
            if available_kb < needed_kb {
                return Err(Blocked::Memory {
                    available_kb,
                    needed_kb,
                });
            }
        }
    }
    Ok(room)
}

/// The Hub's own logs, for the person who runs the update. They can name networks and devices.
const EVIDENCE: &str = r#"t() { echo; echo "== $1"; }
t system; uname -a; cat /proc/uptime /proc/meminfo /proc/swaps; df -k 2>/dev/null; ps 2>/dev/null
for f in /data/harmony/VERSION /tmp/hub_update.state /data/harmony/last_update_health.json /tmp/update_apply.log /tmp/harmony-init.log /tmp/harmony-network.log /tmp/harmony-boot.log; do [ -f "$f" ] || continue; t "$f"; tail -c 65536 "$f"; done
for f in $(ls -t /data/harmony/crashlogs 2>/dev/null | head -n 3); do t "crashlogs/$f"; head -c 32768 "/data/harmony/crashlogs/$f"; done
t dmesg; dmesg 2>/dev/null | tail -c 32768
true"#;

/// Saves the Hub's logs as they are now in a new file only this user can read, and returns it.
/// The update that follows restarts the services and can lose them.
pub fn save_evidence(remote: &mut dyn Remote, dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let out = remote
        .exec(EVIDENCE, b"", QUICK)
        .map_err(std::io::Error::other)?;
    fs::create_dir_all(dir)?;
    let path = dir.join(name);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path)?;
    file.write_all(&out.stdout)?;
    file.sync_all()?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub_ssh::Output;

    /// The figures of a 32 MB Hub on 4.0.2 (27476 KB, about 11 MB available, 3.2 MB flash free).
    const SMALL: &str = "mem MemTotal 27476\nmem MemAvailable 11316\nmem SwapTotal 6868\n\
        mem SwapFree 6100\ndf /tmp 13736 13500\ndf /data 22528 3276\ndf /cache 22528 3276\n\
        df /etc/init.d 22528 3276\nversion 4.0.2\nservice hub_daemon\nservice hub_rf\n\
        update_state failed\noom 0\ncrashes 2\n";

    fn small() -> Snapshot {
        Snapshot::parse(SMALL)
    }

    fn item(dst: &str, kb: u64) -> Item {
        Item {
            dst: dst.into(),
            size: kb * 1024,
            md5: "new".into(),
        }
    }

    fn hub(files: &[(&str, u64)]) -> OnHub {
        files
            .iter()
            .map(|(path, kb)| ((*path).to_owned(), ("old".to_owned(), kb * 1024)))
            .collect()
    }

    const DAEMON: &str = "/data/harmony/bin/hub_daemon";

    #[test]
    fn a_small_hub_is_read_and_reported_without_private_details() {
        let s = small();
        assert_eq!(s.memory_class_mb(), Some(32));
        assert_eq!(s.bluetooth(), "Not detected");
        let text = s.text("0.60.0");
        for expected in [
            "Memory model: 32 MB",
            "Available memory: 11316 KB",
            "Free storage: 3276 KB",
            "Compressed swap: 768 of 6868 KB used",
            "Bluetooth: Not detected",
            "Last update on the Hub: failed",
            "Crash records: 2",
        ] {
            assert!(text.contains(expected), "{expected}: {text}");
        }
        let missing = Snapshot::parse(&format!(
            "{SMALL}bluetooth_file_missing csr8811-a08.psr\nbluetooth_file_missing other.psr\n"
        ));
        assert_eq!(missing.bluetooth_files_missing, ["csr8811-a08.psr"]);
        assert_eq!(missing.bluetooth(), "Settings file missing");
        for name in STOCK_FIRMWARE {
            assert!(SNAPSHOT.contains(name));
        }
        // a value that is not a plain word never reaches the summary
        let odd = Snapshot::parse("version ../home/me\nupdate_state a\"b\nservice x y\nnoise\n");
        assert_eq!(odd, Snapshot::default());
        assert!(odd.text("0.60.0").contains("Available memory: Unknown"));
        assert_eq!(
            Snapshot::parse("mem MemTotal 59000\n").memory_class_mb(),
            Some(64)
        );
    }

    #[test]
    fn a_small_hub_has_room_for_the_usual_update() {
        let hub = hub(&[(DAEMON, 940), ("/cache/www/assets/old.js.gz", 300)]);
        let items = [item(DAEMON, 937), item("/cache/www/assets/new.js.gz", 320)];
        let room = plan(&items, &hub, &small()).unwrap();
        assert_eq!((room.files, room.staged_kb), (2, 0));
        // /data and /cache are one partition here: both files come out of the same room
        assert_eq!(room.lowest_free_kb, Some(3276 - 937));
        let same = [Item {
            md5: "old".into(),
            ..item(DAEMON, 940)
        }];
        assert_eq!(plan(&same, &hub, &small()).unwrap(), Room::default());
    }

    #[test]
    fn short_flash_goes_through_ram_only_when_ram_can_take_it() {
        let hub = hub(&[(DAEMON, 940)]);
        let items = [item(DAEMON, 937)];
        let with = |flash: u64, tmp: u64, memory: u64| {
            let mut s = small();
            for place in ["/data", "/cache", "/etc/init.d"] {
                s.space.get_mut(place).unwrap().free_kb = flash;
            }
            s.space.get_mut("/tmp").unwrap().free_kb = tmp;
            s.mem_available_kb = Some(memory);
            plan(&items, &hub, &s)
        };
        assert_eq!(with(200, 13_500, 11_316).unwrap().staged_kb, 937);
        assert!(matches!(
            with(200, 500, 11_316),
            Err(Blocked::Temporary { .. })
        ));
        assert!(matches!(
            with(3276, 13_500, 3000),
            Err(Blocked::Memory { .. })
        ));
        assert!(matches!(
            with(0, 13_500, 11_316),
            Err(Blocked::Storage { .. })
        ));
    }

    #[test]
    fn old_web_files_make_room_once_and_settings_never_do() {
        let mut s = small();
        for space in s.space.values_mut() {
            if space.total_kb == 22528 {
                space.free_kb = 100;
            }
        }
        let on_hub = hub(&[
            ("/cache/www/assets/old.js.gz", 600),
            ("/data/harmony/config/devices.json", 900),
        ]);
        let web = |kb| [item("/cache/www/assets/new.js.gz", kb)];
        assert!(plan(&web(500), &on_hub, &s).is_ok());
        let error = plan(&web(800), &on_hub, &s).unwrap_err();
        assert!(matches!(&error, Blocked::Storage { file, .. } if file == "new.js.gz"));
        assert!(error.to_string().contains("doesn't delete your settings"));
    }

    #[test]
    fn unknown_figures_are_left_to_the_deploy_and_a_running_update_is_not() {
        let items = [item(DAEMON, 937)];
        assert!(plan(&items, &OnHub::new(), &Snapshot::default()).is_ok());
        let busy = Snapshot::parse("updating\n");
        assert_eq!(
            plan(&items, &OnHub::new(), &busy).unwrap_err(),
            Blocked::Updating
        );
    }

    struct Recorder(Vec<String>);
    impl Remote for Recorder {
        fn exec(&mut self, command: &str, input: &[u8], _: Duration) -> Result<Output, SshError> {
            assert!(input.is_empty());
            self.0.push(command.to_owned());
            Ok(Output {
                status: Some(0),
                stdout: SMALL.into(),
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

    #[test]
    fn reading_never_writes_stops_or_restarts_anything() {
        let tmp = tempfile::tempdir().unwrap();
        let mut remote = Recorder(vec![]);
        let snapshot = Snapshot::read(&mut remote).unwrap();
        assert_eq!(snapshot, small());
        let path = save_evidence(&mut remote, tmp.path(), "evidence.txt").unwrap();
        assert!(save_evidence(&mut remote, tmp.path(), "evidence.txt").is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert_eq!(fs::read(path).unwrap(), SMALL.as_bytes());
        for command in &remote.0 {
            let quiet = command
                .replace("2>/dev/null", "")
                .replace(">/dev/null 2>&1", "");
            for redirect in [">/", "> /", ">>", ">\"", "> \"", ">$", "> $"] {
                assert!(!quiet.contains(redirect), "{quiet}");
            }
            for word in [
                "rm ", "mv ", "kill -", "killall", "touch", "reboot", "init.sh ", "mount",
                "ifconfig", "cp ",
            ] {
                assert!(!quiet.contains(word), "{word} in {quiet}");
            }
        }
    }
}
