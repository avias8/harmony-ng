//! The touchscreen remote's read-only diagnostic: what is on USB, whether this computer can reach
//! it safely, and how far an installation got.
//!
//! It changes nothing on the remote (no file is staged, not even in `/tmp`), records no host key,
//! opens no route and creates no folder here. Every line it can report is a fixed sentence, a
//! count, a size or the model name, so the copied text cannot carry a key, path, address, serial
//! number or command output.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use super::{backup, deploy, usb_net, usb_net::UsbLinkState};
use crate::hub_ssh::Remote;

const READ: Duration = Duration::from_secs(30);

/// How far a remote got from Logitech's software to Harmony-NG.
#[derive(Debug, Deserialize, Default, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// Not looked at, or not enough could be read to say.
    #[default]
    Unknown,
    /// Logitech's software, unchanged.
    Stock,
    /// Opened for its owner over USB, Harmony-NG not installed: the Logitech interface no longer
    /// starts, so the remote stays on its start-up logo until the installation.
    Converted,
    /// Some of Harmony-NG's files are there and some are not.
    Partial,
    /// Every file is there, and the interface is not running.
    NotRunning,
    Running,
}

/// What the remote answered. Only these values leave this module.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Facts {
    present: BTreeSet<String>,
    hashes: HashMap<String, String>,
    running: bool,
    supervised: bool,
    starts_at_boot: bool,
    unfinished_copy: bool,
    crash_pauses: u32,
    free_kb: Option<u64>,
}

/// One program in place of the interface counts as installed, under its names before the rename.
const INTERFACE: [&str; 3] = ["remote_ui", "elite_ui", "codex_elite"];
/// What every release has installed next to the interface.
const REQUIRED: [&str; 2] = ["remote_sync", "init.sh"];
/// Files a conversion does not leave, so any of them means an installation began.
const RUNTIME: [&str; 5] = [
    "remote_ui",
    "remote_sync",
    "init.sh",
    "remote_watchdog.sh",
    "remote_bidi_v1",
];

const FACTS: &str = concat!(
    "for f in remote_ui elite_ui codex_elite remote_sync elite_sync init.sh remote_watchdog.sh ",
    "remote_bidi_v1 busybox; do [ -s /data/$f ] && echo have=$f; done; ",
    "pidof remote_ui >/dev/null 2>&1 && echo running=1; ",
    "pidof elite_ui >/dev/null 2>&1 && echo running=1; ",
    "for p in $(cat /tmp/remote_supervisors.pid 2>/dev/null); do [ -d /proc/$p ] && echo supervised=1; done; ",
    "grep -q 'data/init.sh' /etc/init.d/rcS.local 2>/dev/null && echo boots=1; ",
    "for f in /data/*.new /data/themes/.*.new; do [ -e \"$f\" ] && echo unfinished=1; done; ",
    "echo pauses=$(cat /data/harmony_crash.log /tmp/harmony_crash.log 2>/dev/null | grep -c 'Rapid crash'); ",
    "echo df=$(df -k /data 2>/dev/null | tr '\\n' ' '); true",
);

pub fn read_facts<R: Remote>(ssh: &mut R) -> Result<Facts, &'static str> {
    let out = ssh.exec(FACTS, b"", READ).map_err(|_| "unreachable")?;
    let mut facts = Facts {
        hashes: deploy::remote_hashes(ssh).map_err(|_| "unreachable")?,
        ..Facts::default()
    };
    for line in out.stdout_text().lines() {
        let (key, value) = line.split_once('=').unwrap_or((line, ""));
        match key {
            "have" => {
                facts.present.insert(value.to_owned());
            }
            "running" => facts.running = true,
            "supervised" => facts.supervised = true,
            "boots" => facts.starts_at_boot = true,
            "unfinished" => facts.unfinished_copy = true,
            "pauses" => facts.crash_pauses = value.trim().parse().unwrap_or(0),
            "df" => {
                let columns: Vec<_> = value.split_whitespace().collect();
                facts.free_kb = columns
                    .len()
                    .checked_sub(3)
                    .and_then(|n| columns[n].parse().ok());
            }
            _ => {}
        }
    }
    Ok(facts)
}

impl Facts {
    fn has(&self, name: &str) -> bool {
        self.present.contains(name)
    }

    pub fn condition(&self) -> Condition {
        let interface = INTERFACE.iter().any(|name| self.has(name));
        if !interface {
            return if self.unfinished_copy || RUNTIME.iter().any(|name| self.has(name)) {
                Condition::Partial
            } else {
                Condition::Converted
            };
        }
        if self.unfinished_copy {
            return Condition::Partial;
        }
        if self.running {
            return Condition::Running;
        }
        // Builds from before the rename have their own names and start script.
        let legacy = !self.has("remote_ui");
        if legacy || (REQUIRED.iter().all(|name| self.has(name)) && self.starts_at_boot) {
            Condition::NotRunning
        } else {
            Condition::Partial
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label: &'static str,
    pub value: String,
    /// `None` when the line is information and neither good nor bad.
    pub good: Option<bool>,
}

/// What the diagnostic found, safe to show and to copy as it is.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    /// The problem code the interface explains; `None` when nothing stands in the way.
    pub code: Option<&'static str>,
    pub condition: Condition,
    pub rows: Vec<Row>,
}

impl Report {
    fn row(
        &mut self,
        label: &'static str,
        value: impl Into<String>,
        good: impl Into<Option<bool>>,
    ) {
        self.rows.push(Row {
            label,
            value: value.into(),
            good: good.into(),
        });
    }

    /// The text for "Copy diagnostic details".
    pub fn text(&self, setup_version: &str) -> String {
        let mut text = format!(
            "Harmony-NG Setup {setup_version}, {} {}\nTouchscreen remote diagnostic\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        for row in &self.rows {
            let _ = writeln!(text, "{}: {}", row.label, row.value);
        }
        let _ = writeln!(text, "Result: {}", self.code.unwrap_or("ok"));
        text
    }
}

/// Runs the diagnostic. Always returns a report: what could not be read is a line in it.
pub fn run(folder: &Path, version: &str, pins_json: Option<&str>) -> Report {
    let mut report = Report::default();
    let before = usb_net::detect_usb_state();
    describe_link(&mut report, &before);
    let Ok(UsbLinkState::Ethernet { .. }) = &before else {
        if matches!(before, Ok(UsbLinkState::Hid)) {
            describe_stock(&mut report);
        }
        return report;
    };
    let keys = match super::owner_keys(None, "") {
        Ok(keys) => keys,
        Err(code) => {
            report.row(
                "Owner connection",
                "No owner key was found on this computer",
                false,
            );
            report.code = Some(code);
            return report;
        }
    };
    let mut session = match super::connect(true, &keys) {
        Ok((session, _)) => {
            report.row("Owner connection", "Trusted", true);
            session
        }
        Err(code) => {
            let value = match code {
                "unrecorded" => "This computer has no record of this remote yet",
                "host_key" => "The remote's identity key differs from the one on record",
                "unreachable" => "The remote's USB address didn't answer",
                _ => "The remote or this computer refused the owner key",
            };
            report.row("Owner connection", value, false);
            report.code = Some(code);
            return report;
        }
    };
    describe_remote(&mut report, &mut session, folder, version, pins_json);
    drop(session);
    let same = usb_net::detect_usb_state() == before;
    report.row(
        "USB connection during this check",
        if same { "Stayed the same" } else { "Changed" },
        same,
    );
    if !same {
        report.code = Some("interrupted");
    }
    report
}

fn describe_link(report: &mut Report, link: &Result<UsbLinkState, &'static str>) {
    let usb = match link {
        Ok(UsbLinkState::Hid) => ("Connected, Logitech mode", true),
        Ok(UsbLinkState::Disconnected) | Err("usb") => ("Not found", false),
        Err("multiple") => ("More than one found", false),
        Err("access") => (
            "Found, but another program or a permission blocks it",
            false,
        ),
        _ => ("Connected, network mode", true),
    };
    report.row("Remote on USB", usb.0, usb.1);
    if matches!(
        link,
        Ok(UsbLinkState::Ethernet { .. }) | Err("address" | "conflict" | "route" | "driver")
    ) {
        let interface = *link != Err("driver");
        report.row(
            "Network connection for the remote",
            if interface { "Present" } else { "Missing" },
            interface,
        );
        if interface {
            report.row(
                "Private address for the remote",
                match link {
                    Err("address") => "Not set on this computer",
                    Err(_) => "Not used while another network has this range",
                    Ok(_) => "Set",
                },
                link.is_ok(),
            );
            let clear = !matches!(link, Err("conflict" | "route"));
            report.row(
                "Other connection using the remote's address range",
                if clear { "None" } else { "Yes" },
                clear,
            );
        }
    }
    report.code = match link {
        Ok(UsbLinkState::Disconnected) => Some("usb"),
        Ok(_) => None,
        Err(code) => Some(code),
    };
}

#[cfg(not(feature = "remote-update-only"))]
fn describe_stock(report: &mut Report) {
    report.condition = Condition::Stock;
    report.row("Software", "Logitech, unchanged", None);
    match super::usb_info::stock_info() {
        Ok(info) => report.row("Model", info.model, None),
        Err(code) => {
            report.row("Model", "Could not be read", false);
            report.code = Some(code);
        }
    }
    let free = usb_net::check_range_is_free().is_ok();
    report.row(
        "Address range for the next step",
        if free {
            "Free"
        } else {
            "Used by another connection"
        },
        free,
    );
}

#[cfg(feature = "remote-update-only")]
fn describe_stock(report: &mut Report) {
    report.condition = Condition::Stock;
    report.row("Software", "Logitech, unchanged", None);
}

fn describe_remote<R: Remote>(
    report: &mut Report,
    ssh: &mut R,
    folder: &Path,
    version: &str,
    pins_json: Option<&str>,
) {
    let token = match super::inspect_remote(ssh) {
        Ok((model, token)) => {
            report.row("Model", model, None);
            token
        }
        Err(code) => {
            let value = match code {
                "model_missing" => "No factory record found",
                "model_device" => "The factory record has no device file",
                "model_read" => "The factory record couldn't be read",
                "identity" => "The factory record isn't a known kind",
                "unsupported" => "Not a supported touchscreen remote",
                _ => "The remote stopped answering",
            };
            report.row("Model", value, false);
            report.code = Some(code);
            return;
        }
    };
    let facts = match read_facts(ssh) {
        Ok(facts) => facts,
        Err(code) => {
            report.row("Software", "Could not be read", false);
            report.code = Some(code);
            return;
        }
    };
    let condition = facts.condition();
    report.condition = condition;
    let (software, good) = match condition {
        Condition::Converted => ("Ready for Harmony-NG, not installed yet", false),
        Condition::Partial => ("Harmony-NG is only partly installed", false),
        Condition::NotRunning => ("Harmony-NG is installed but not running", false),
        Condition::Running => ("Harmony-NG is running", true),
        Condition::Stock | Condition::Unknown => ("Unknown", false),
    };
    report.row("Software", software, good);
    report.code = match condition {
        Condition::Converted => Some("not_installed"),
        Condition::Partial => Some("partial"),
        Condition::NotRunning => Some("not_running"),
        _ => None,
    };
    if condition != Condition::Converted {
        let dir = super::resolve_remote_dir(folder, pins_json.is_some());
        let bundle = dir
            .as_deref()
            .ok_or("bundle")
            .and_then(|dir| deploy::check_bundle(dir, version, pins_json));
        match bundle.and_then(|b| deploy::matching_files(&b, &facts.hashes)) {
            Ok((same, all)) => report.row(
                "Files matching this Setup",
                format!("{same} of {all} (version {version})"),
                None,
            ),
            Err(_) => {
                let problem = match (&dir, pins_json) {
                    (Some(dir), Some(pins)) => deploy::pin_problem(dir, pins),
                    (None, _) => Some("no Remote files folder".into()),
                    _ => None,
                };
                let failed = "Setup's own files failed verification";
                report.row(
                    "Files matching this Setup",
                    problem.map_or_else(|| failed.to_owned(), |p| format!("{failed}: {p}")),
                    false,
                );
                // The remote may be fine, but this Setup can't update it: not "no problem".
                report.code = report.code.or(Some("bundle"));
            }
        }
        report.row(
            "Starts by itself",
            if facts.starts_at_boot { "Yes" } else { "No" },
            facts.starts_at_boot,
        );
        report.row(
            "Supervisor",
            if facts.supervised {
                "Running"
            } else {
                "Not running"
            },
            None,
        );
        report.row(
            "Pauses after repeated crashes",
            facts.crash_pauses.to_string(),
            facts.crash_pauses == 0,
        );
    }
    report.row(
        "Free storage on the remote",
        facts
            .free_kb
            .map_or_else(|| "Unknown".to_owned(), |kb| format!("{kb} KB")),
        None,
    );
    let saved = backup::verified_count(&folder.join("Hub files"), &token);
    report.row(
        "Verified backups of this remote here",
        saved.to_string(),
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub_ssh::{Output, SshError};
    use std::io::Write;
    use tempfile::TempDir;

    struct Fake {
        facts: &'static str,
        commands: Vec<String>,
        inputs: usize,
    }

    impl Remote for Fake {
        fn exec(&mut self, command: &str, input: &[u8], _: Duration) -> Result<Output, SshError> {
            self.commands.push(command.to_owned());
            self.inputs += input.len();
            let stdout = if command == "uname -m" {
                b"armv5tejl\n".to_vec()
            } else if command.contains("/proc/mtd") {
                crate::remote::tests::mfg_block()
            } else if command == FACTS {
                self.facts.into()
            } else {
                b"aaaa  /data/remote_ui\n".to_vec()
            };
            Ok(Output {
                status: Some(0),
                stdout,
                stderr: b"secret stderr /Users/someone".to_vec(),
            })
        }

        fn exec_to(
            &mut self,
            _: &str,
            _: &mut dyn Write,
            _: Duration,
            _: &mut dyn FnMut(u64),
        ) -> Result<(Option<u32>, Vec<u8>), SshError> {
            unreachable!("the diagnostic streams nothing")
        }

        fn host(&self) -> &str {
            "192.168.2.1"
        }
    }

    fn examine(facts: &'static str) -> (Report, Fake) {
        let mut fake = Fake {
            facts,
            commands: Vec::new(),
            inputs: 0,
        };
        let mut report = Report::default();
        let folder = TempDir::new().unwrap();
        describe_remote(&mut report, &mut fake, folder.path(), "4.0.2", Some("{}"));
        (report, fake)
    }

    const FULL: &str = "have=remote_ui\nhave=remote_sync\nhave=init.sh\nboots=1\n";

    #[test]
    fn each_interrupted_state_is_told_apart() {
        let condition = |facts: &'static str| examine(facts).0.condition;
        assert_eq!(condition("pauses=0\n"), Condition::Converted);
        // an earlier backup attempt may have left BusyBox; it is no installation
        assert_eq!(condition("have=busybox\n"), Condition::Converted);
        assert_eq!(condition("have=remote_bidi_v1\n"), Condition::Partial);
        assert_eq!(condition("unfinished=1\n"), Condition::Partial);
        assert_eq!(condition("have=remote_ui\nboots=1\n"), Condition::Partial);
        // the files are there and the boot script is still the conversion's
        assert_eq!(
            condition("have=remote_ui\nhave=remote_sync\nhave=init.sh\n"),
            Condition::Partial
        );
        assert_eq!(condition(FULL), Condition::NotRunning);
        assert_eq!(
            condition("have=remote_ui\nhave=remote_sync\nhave=init.sh\nboots=1\nrunning=1\n"),
            Condition::Running
        );
        assert_eq!(condition("have=elite_ui\nrunning=1\n"), Condition::Running);
        // a copy that stopped while the previous version kept running
        assert_eq!(
            condition("have=remote_ui\nrunning=1\nunfinished=1\n"),
            Condition::Partial
        );
    }

    #[test]
    fn setup_files_that_fail_are_a_problem_and_name_the_file() {
        let mut fake = Fake {
            facts: "have=remote_ui\nhave=remote_sync\nhave=init.sh\nboots=1\nrunning=1\n",
            commands: Vec::new(),
            inputs: 0,
        };
        let folder = TempDir::new().unwrap();
        let files = folder.path().join("Remote files");
        std::fs::create_dir(&files).unwrap();
        std::fs::write(files.join("notes.txt"), "x").unwrap();
        let pins = r#"{"VERSION":"00","bin/remote_ui":"00"}"#;
        let mut report = Report::default();
        describe_remote(&mut report, &mut fake, folder.path(), "4.0.2", Some(pins));
        assert_eq!(report.condition, Condition::Running);
        assert_eq!(report.code, Some("bundle"));
        assert!(report
            .text("0.64.1")
            .contains("Setup's own files failed verification: extra file notes.txt"));
    }

    #[test]
    fn the_diagnostic_only_reads() {
        let (_, fake) = examine(FULL);
        assert_eq!(fake.inputs, 0);
        for command in &fake.commands {
            let words: Vec<_> = command
                .split(|c: char| c.is_whitespace() || ";|&()".contains(c))
                .collect();
            for writes in [
                "rm", "mv", "cp", "chmod", "mkdir", "touch", "kill", "killall", "reboot", "ln",
                "sync", "ifconfig", "tee", "mount", "sed",
            ] {
                assert!(!words.contains(&writes), "{writes:?} in {command}");
            }
            // every redirection only discards output
            let rest = command
                .replace("2>/dev/null", "")
                .replace(">/dev/null", "")
                .replace("2>&1", "");
            assert!(!rest.contains('>'), "{command}");
        }
    }

    #[test]
    fn the_copied_text_holds_no_identifier_path_or_raw_output() {
        let (report, _) = examine(
            "have=remote_ui\nhave=/Users/someone/key\ndf=a b c d 4096 9% /data\npauses=2\n",
        );
        let text = report.text("0.60.0");
        assert!(
            text.contains("Model: Ultimate")
                && text.contains("Free storage on the remote: 4096 KB")
        );
        assert!(text.contains("Result: partial"));
        let token = crate::remote::identity::sha256_hex(b"12345678901234-000000");
        for private in [
            "12345678901234",
            token.as_str(),
            "/Users",
            "secret",
            "192.168",
            "aaaa",
        ] {
            assert!(!text.contains(private), "{private} in {text}");
        }
    }

    #[test]
    fn a_link_problem_is_explained_without_a_connection() {
        for (link, code) in [
            (Err("conflict"), Some("conflict")),
            (Err("address"), Some("address")),
            (Err("driver"), Some("driver")),
            (Ok(UsbLinkState::Disconnected), Some("usb")),
            (Ok(UsbLinkState::Hid), None),
        ] {
            let mut report = Report::default();
            describe_link(&mut report, &link);
            assert_eq!(report.code, code);
            assert!(!report.rows.is_empty());
        }
    }
}
