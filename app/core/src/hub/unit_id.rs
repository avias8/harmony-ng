//! Match the stock USB serial to the factory unitid (payload/source/mfg_id.h).
//! Only the fingerprint survives the read. Neither serial nor fingerprint is logged.
use crate::hub_ssh::{Remote, SshError};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct UnitId([u8; 32]);

impl std::fmt::Debug for UnitId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UnitId(<private>)")
    }
}

// The first record only. Never request the following factory key or certificate.
const HEADER: &[u8] = b"harmony!\0\0\0\x06unitid\0\0\0\x15";
const RECORD_LEN: usize = 43;
// The stock Hub may already have an owner SSH session but no dd applet.
// Its Lua interpreter can read exactly the same 43 bytes before any tools
// are staged. Both paths require a valid factory header and serial.
const READ_ID: &str = r#"part=$(grep '"mfg"' /proc/mtd | cut -d: -f1)
case "$part" in mtd[0-9]|mtd[0-9][0-9]) ;; *) exit 1 ;; esac
if command -v dd >/dev/null 2>&1; then
    dd if="/dev/$part" bs=4096 skip=9 count=1 2>/dev/null | dd bs=1 count=43 2>/dev/null
elif [ -x /usr/bin/lua ]; then
    MFG="/dev/$part" /usr/bin/lua -e 'local f=assert(io.open(os.getenv("MFG"),"rb")); assert(f:seek("set",36864)==36864); local r=assert(f:read(43)); f:close(); assert(#r==43); io.write(r)'
else
    exit 1
fi"#;

// Some factory images have neither dd nor a usable Lua reader. Filter on
// the Hub so the manufacturing partition never travels over SSH.
const LAN_SERIAL: &str = r#"part=$(grep '"mfg"' /proc/mtd | cut -d: -f1)
case "$part" in mtd[0-9]|mtd[0-9][0-9]) ;; *) exit 1 ;; esac
cat "/dev/$part" | grep -ao '[0-9]\{14\}-[0-9]\{6\}'"#;

impl UnitId {
    /// Network login after installation must use the same physical unit.
    pub fn matches_account(self, selected: &super::account::Target) -> bool {
        selected.matches_factory_digest(&self.0)
    }

    pub fn from_serial(serial: &str) -> Option<Self> {
        let bytes = serial.as_bytes();
        if bytes.len() != 21
            || bytes[14] != b'-'
            || !bytes[..14]
                .iter()
                .chain(&bytes[15..])
                .all(u8::is_ascii_digit)
        {
            return None;
        }
        Some(Self(Sha256::digest(bytes).into()))
    }

    fn from_record(bytes: &[u8]) -> Option<Self> {
        Self::from_serial(std::str::from_utf8(bytes.strip_prefix(HEADER)?).ok()?)
    }

    pub fn from_session(remote: &mut dyn Remote) -> Result<Option<Self>, SshError> {
        if let Some(expected) = remote.stock_lan_unit() {
            return Ok(Self::from_lan_session(remote)?.filter(|unit| *unit == expected));
        }
        let out = remote.exec(READ_ID, b"", Duration::from_secs(10))?;
        Ok(out
            .success()
            .then(|| Self::from_record(&out.stdout))
            .flatten())
    }

    /// Only use this with trusted owner access and independent stock serial/skin checks.
    pub fn from_lan_session(remote: &mut dyn Remote) -> Result<Option<Self>, SshError> {
        let out = remote.exec(READ_ID, b"", Duration::from_secs(10))?;
        if !out.stdout.is_empty() {
            // Never replace a malformed or contradictory factory record with a scan.
            return Ok(out
                .success()
                .then(|| Self::from_record(&out.stdout))
                .flatten());
        }
        let out = remote.exec(LAN_SERIAL, b"", Duration::from_secs(10))?;
        if !out.success() || !out.stderr.is_empty() {
            return Ok(None);
        }
        Ok(Self::unique_serial(&out.stdout))
    }

    fn unique_serial(bytes: &[u8]) -> Option<Self> {
        let mut lines = std::str::from_utf8(bytes).ok()?.lines();
        let unit = Self::from_serial(lines.next()?)?;
        lines
            .all(|line| Self::from_serial(line) == Some(unit))
            .then_some(unit)
    }

    pub fn from_backup(dir: &Path) -> Option<Self> {
        let mut file = std::fs::File::open(dir.join("mfg.bin")).ok()?;
        file.seek(SeekFrom::Start(0x9000)).ok()?;
        let mut bytes = [0; RECORD_LEN];
        file.read_exact(&mut bytes).ok()?;
        Self::from_record(&bytes)
    }

    /// Local enrollment and backup key. Do not include this in agent responses.
    pub fn fingerprint(self) -> String {
        format!(
            "{:032x}",
            u128::from_be_bytes(self.0[..16].try_into().unwrap())
        )
    }

    pub fn backup_dir(self, backups: &Path) -> PathBuf {
        backups.join(format!("hub-{}", self.fingerprint()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lan_scan_only_accepts_one_distinct_factory_identity() {
        let serial = "20190715073405-000001";
        let unit = UnitId::from_serial(serial).unwrap();
        for text in [
            serial.to_owned(),
            format!("{serial}\n"),
            format!("{serial}\n{serial}\n"),
        ] {
            assert_eq!(UnitId::unique_serial(text.as_bytes()), Some(unit));
        }
        for text in [
            "",
            "invalid",
            "20190715073405-000001\n20190715073405-000002\n",
            "20190715073405-000001\nextra",
        ] {
            assert!(UnitId::unique_serial(text.as_bytes()).is_none());
        }
    }

    #[test]
    fn fallback_is_lan_only_and_rechecks_the_bound_unit() {
        struct Stock {
            expected: Option<UnitId>,
            record: Vec<u8>,
            scans: usize,
        }
        impl Remote for Stock {
            fn exec(
                &mut self,
                cmd: &str,
                _: &[u8],
                _: Duration,
            ) -> Result<crate::hub_ssh::Output, SshError> {
                let stdout = if cmd == READ_ID {
                    self.record.clone()
                } else {
                    assert_eq!(cmd, LAN_SERIAL);
                    self.scans += 1;
                    b"20190715073405-000001\n".to_vec()
                };
                Ok(crate::hub_ssh::Output {
                    status: Some(if stdout.is_empty() { 1 } else { 0 }),
                    stdout,
                    stderr: vec![],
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
                "192.168.1.51"
            }
            fn stock_lan_unit(&self) -> Option<UnitId> {
                self.expected
            }
        }
        let mut hub = Stock {
            expected: None,
            record: vec![],
            scans: 0,
        };
        assert_eq!(UnitId::from_session(&mut hub).unwrap(), None);
        assert_eq!(hub.scans, 0);
        let id = UnitId::from_serial("20190715073405-000001");
        assert_eq!(UnitId::from_lan_session(&mut hub).unwrap(), id);
        hub.expected = id;
        assert_eq!(UnitId::from_session(&mut hub).unwrap(), id);
        hub.expected = UnitId::from_serial("20190715073405-000002");
        assert_eq!(UnitId::from_session(&mut hub).unwrap(), None);
        hub.record = b"bad header".to_vec();
        assert_eq!(UnitId::from_lan_session(&mut hub).unwrap(), None);
        assert_eq!(hub.scans, 3);
    }

    #[test]
    fn factory_record_must_match_usb_and_stay_private() {
        let serial = "12345678901234-123456";
        let unit = UnitId::from_serial(serial).unwrap();
        let record = [HEADER, serial.as_bytes()].concat();
        assert_eq!(UnitId::from_record(&record), Some(unit));
        assert_eq!(UnitId::from_record(&record[..42]), None);
        assert_eq!(UnitId::from_serial("12345678901234-12345/"), None);
        let other = UnitId::from_serial("12345678901234-123457").unwrap();
        let dir = Path::new("backups");
        assert_ne!(unit.backup_dir(dir), other.backup_dir(dir));
        assert!(!format!("{unit:?} {:?}", unit.backup_dir(dir)).contains(serial));
    }
}
