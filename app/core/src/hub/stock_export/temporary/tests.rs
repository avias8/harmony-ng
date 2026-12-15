use super::*;
use crate::hub_ssh::Output;
use fixture::{session, unit, Case};

const RAM: &[u8] = b"/var/volatile/tmp\ntmpfs /var/volatile tmpfs rw,nosuid,nodev 0 0\n";
const SAMPLE: &[u8] = b"offline tool fixture";

#[test]
fn only_verified_executable_ram_is_allowed() {
    assert_eq!(ram_dir(RAM), Ok("/var/volatile/tmp"));
    assert_eq!(ram_dir(b"/tmp\ntmpfs /tmp tmpfs rw 0 0\n"), Ok("/tmp"));
    for report in [
        "/tmp\nroot / jffs2 rw 0 0\n",
        "/tmp\nflash /tmp jffs2 rw 0 0\n",
        "/tmp\ntmpfs /tmp tmpfs rw,noexec 0 0\n",
        "/tmp\ntmpfs /tmp tmpfs ro 0 0\n",
        "/tmp;echo bad\ntmpfs /tmp tmpfs rw 0 0\n",
        "/var/volatile/tmp\ntmpfs /var/volatile tmpfs rw 0 0\nflash /var/volatile/tmp jffs2 rw 0 0\n",
        "/tmp\ntmpfs /tmp tmpfs rw 0 0\ntmpfs /tmp tmpfs rw 0 0\n",
    ] {
        assert_eq!(ram_dir(report.as_bytes()), Err(Problem::Storage));
    }
}

struct Hub {
    inner: Box<dyn Remote>,
    path: String,
    fail: &'static str,
    cleanup_fails: bool,
    uploaded: Vec<u8>,
    log: Vec<&'static str>,
}
impl Hub {
    fn new(case: Case) -> Self {
        Self {
            inner: Box::new(session(case)),
            path: String::new(),
            fail: "",
            cleanup_fails: false,
            uploaded: Vec::new(),
            log: vec![],
        }
    }
    fn backup(&mut self, dir: &Path) -> Result<Receipt, Failure> {
        run(self, unit(), dir, SAMPLE, &mut |_| {})
    }
}
impl Remote for Hub {
    fn host(&self) -> &str {
        "fixture.invalid"
    }
    fn exec(&mut self, cmd: &str, input: &[u8], wait: Duration) -> Result<Output, SshError> {
        if cmd == CHECK_RAM {
            return Ok(Output {
                status: Some(0),
                stdout: RAM.to_vec(),
                ..Default::default()
            });
        }
        if !cmd.contains("busybox-hng-") {
            return self.inner.exec(cmd, input, wait);
        }
        assert!(!cmd.contains("rmdir") && !cmd.contains("/tmp/busybox "));
        let step = if cmd.contains("set -C") {
            self.path = cmd.split_whitespace().last().unwrap().to_owned();
            let suffix = self
                .path
                .strip_prefix("/var/volatile/tmp/busybox-hng-")
                .unwrap();
            assert_eq!(suffix.len(), 32);
            assert!(suffix.bytes().all(|b| b.is_ascii_hexdigit()));
            "reserve"
        } else if cmd.contains("cat >>") {
            self.uploaded = input.to_vec();
            "upload"
        } else if cmd.contains("chmod 700") {
            "chmod"
        } else if cmd.contains(" tar -cf - etc/passwd >/dev/null") {
            "probe"
        } else {
            assert!(cmd.contains(&format!(
                "/bin/rm -f {} && test ! -e {}",
                self.path, self.path
            )));
            "cleanup"
        };
        assert!(!self.path.is_empty() && cmd.contains(&self.path));
        self.log.push(step);
        if step == "upload" && self.fail == "disconnect" {
            return Ok(Output {
                status: None,
                ..Default::default()
            });
        }
        let fail = step == self.fail || (step == "cleanup" && self.cleanup_fails);
        Ok(Output {
            status: Some(u32::from(fail)),
            ..Default::default()
        })
    }
    fn exec_to(
        &mut self,
        cmd: &str,
        out: &mut dyn Write,
        wait: Duration,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(Option<u32>, Vec<u8>), SshError> {
        assert!(!self.path.is_empty());
        if cmd.ends_with(&format!(" && cat {}", self.path)) {
            self.log.push("readback");
            let bytes: &[u8] = match self.fail {
                "short" => b"short",
                "corrupt" => b"Offline tool fixture",
                "extra" => b"offline tool fixture!",
                _ => &self.uploaded,
            };
            out.write_all(bytes).map_err(SshError::Local)?;
            return Ok((Some(0), vec![]));
        }
        assert_eq!(cmd, format!("cd / && {} tar -cf - cache data", self.path));
        self.log.push("copy");
        self.inner
            .exec_to("cd / && /bin/tar -cf - cache data", out, wait, progress)
    }
}

#[test]
fn bad_local_pin_or_wrong_unit_never_reserves_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("busybox");
    fs::write(&path, vec![0; SIZE as usize]).unwrap();
    let mut hub = Hub::new(Case::Good);
    assert!(matches!(
        export_with_consent(&mut hub, unit(), tmp.path(), &path, &mut |_| {}),
        Err(Failure::Failed(Problem::Bundle))
    ));
    let other = UnitId::from_serial("00000000000000-000002").unwrap();
    assert!(matches!(
        run(&mut hub, other, tmp.path(), SAMPLE, &mut |_| {}),
        Err(Failure::Failed(Problem::Backup(Error::Identity)))
    ));
    assert!(hub.log.is_empty());
}

#[test]
fn limited_hub_uses_one_verified_file_and_normal_archive_checks() {
    let tmp = tempfile::tempdir().unwrap();
    let mut hub = Hub::new(Case::NoMetadata);
    let mut history = Vec::new();
    let r = run(&mut hub, unit(), tmp.path(), SAMPLE, &mut |s| {
        history.push(s)
    })
    .unwrap();
    assert!(history.starts_with(&[
        Progress::Checking,
        Progress::Temporary(Step::Storage),
        Progress::Temporary(Step::Reservation),
        Progress::Temporary(Step::Transfer),
        Progress::Temporary(Step::Readback),
        Progress::Temporary(Step::Permissions),
        Progress::Temporary(Step::Probe),
    ]));
    assert!(history.ends_with(&[
        Progress::Verifying,
        Progress::Checksum,
        Progress::Temporary(Step::Cleanup),
    ]));
    r.verify(unit()).unwrap();
    assert_eq!(r.entries(), 4);
    assert_eq!(
        hub.log,
        ["reserve", "upload", "readback", "chmod", "probe", "copy", "cleanup"]
    );
}

#[test]
fn failed_reservation_is_never_removed_and_bad_bytes_never_execute() {
    let tmp = tempfile::tempdir().unwrap();
    for step in [
        "reserve",
        "upload",
        "disconnect",
        "short",
        "corrupt",
        "extra",
        "chmod",
        "probe",
    ] {
        let mut hub = Hub::new(Case::Good);
        hub.fail = step;
        let error = hub.backup(tmp.path()).unwrap_err();
        match step {
            "reserve" => assert!(matches!(
                error,
                Failure::CleanupUnconfirmed(Problem::Reservation)
            )),
            "upload" => assert!(matches!(error, Failure::Failed(Problem::Transfer))),
            "disconnect" => assert!(matches!(
                error,
                Failure::Failed(Problem::Backup(Error::Connection))
            )),
            "chmod" => assert!(matches!(error, Failure::Failed(Problem::Permissions))),
            "probe" => assert!(matches!(error, Failure::Failed(Problem::Probe))),
            _ => assert!(matches!(error, Failure::Failed(Problem::Readback))),
        }
        assert_eq!(hub.log.contains(&"cleanup"), step != "reserve");
        if matches!(step, "short" | "corrupt" | "extra") {
            assert!(!hub.log.contains(&"chmod"));
        }
        assert!(!hub.log.contains(&"copy"));
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
}

#[test]
fn cleanup_never_hides_capture_failure_or_returns_approval() {
    let tmp = tempfile::tempdir().unwrap();
    for (case, expected) in [
        (Case::Truncated, Error::Archive),
        (Case::Interrupted, Error::Connection),
        (Case::LateSwitch, Error::Identity),
        (Case::Stderr, Error::ArchiveRead),
    ] {
        let mut hub = Hub::new(case);
        hub.cleanup_fails = true;
        assert!(
            matches!(hub.backup(tmp.path()),Err(Failure::CleanupUnconfirmed(Problem::Backup(e))) if e==expected)
        );
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
    let mut hub = Hub::new(Case::Good);
    hub.cleanup_fails = true;
    let Err(Failure::SavedWithoutCleanup { path }) = hub.backup(tmp.path()) else {
        panic!("must stop without a receipt")
    };
    verify_export(&path, unit()).unwrap();
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
}

// Exercise a locally extracted release offline. The fake Hub only stores bytes.
#[test]
#[ignore = "requires the stock BusyBox from a local Setup package"]
fn packaged_helper_round_trip() {
    let tool = PathBuf::from(std::env::var_os("HNG_TEST_STOCK_HELPER").unwrap());
    let tmp = tempfile::tempdir().unwrap();
    let mut hub = Hub::new(Case::NoMetadata);
    let receipt = export_with_consent(&mut hub, unit(), tmp.path(), &tool, &mut |_| {}).unwrap();
    assert_eq!(hub.uploaded.len() as u64, SIZE);
    assert_eq!(hex(&Sha256::digest(&hub.uploaded)), PIN);
    receipt.verify(unit()).unwrap();
    assert_eq!(hub.log.last(), Some(&"cleanup"));
}
