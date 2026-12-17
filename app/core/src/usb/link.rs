//! Commands and file reads over a report transport.
//!
//! Ported from `HarmonyHid.command`, `open_file_read`, `read_file_chunks`,
//! `close_file`, `read_file` and `get_sysinfo` in `tools/harmony_hid.py`. The
//! transport is a trait, so the same code runs over the operating system's HID
//! device and over the fake Hub of the tests.
//!
//! It differs from the Python client in one way: a read that ends early is an
//! error here, where Python returns the bytes it got.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::frame::{self, cmd, Param, ReadReport, Report, Sequence};
use super::UsbError;

/// Sends and receives 64-byte reports.
pub trait Transport {
    /// Writes one report.
    fn write_report(&mut self, report: &Report) -> Result<(), UsbError>;

    /// Waits up to `timeout` for one report; `None` when none came. A device
    /// that left the bus is [`UsbError::Gone`], so every wait stops at once.
    fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError>;
}

/// How a file is read.
#[derive(Debug, Clone, Copy)]
pub struct ReadOpts {
    /// The wait for the open, and for the data of each read command.
    pub timeout: Duration,
    /// The wait for the close.
    pub close_timeout: Duration,
    /// The largest file to accept. The size comes from the device.
    pub max_size: u32,
}

impl Default for ReadOpts {
    /// The waits of the Python client (15 s and 10 s), and 1 MiB.
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(15),
            close_timeout: Duration::from_secs(10),
            max_size: 1024 * 1024,
        }
    }
}

/// Data reports asked for per read command, as the Python client does.
const REPORTS_PER_READ: u8 = 50;

/// How long to wait for each stale report before a command.
const DRAIN_WAIT: Duration = Duration::from_millis(10);

/// At most this many stale reports are discarded before a command, so a device
/// that never stops sending cannot hold the client.
const MAX_DRAIN: usize = 64;

/// The files that describe the device, in the order to try them.
const SYSINFO_PATHS: [&str; 2] = ["/sys/sysinfo", "/rf/deviceinfo"];

/// The model number a device reports (`docs/APP_TOOLS_CONTRACTS.md`, 7.2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skin(pub u16);

impl Skin {
    /// Parses `0x6A` or `106`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let value = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            Some(hex) => u16::from_str_radix(hex, 16),
            None => text.parse(),
        };
        value.ok().map(Self)
    }
}

/// What `/sys/sysinfo` (or `/rf/deviceinfo`) says about the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysInfo {
    /// The model, when the device reports one this client can read.
    pub skin: Option<Skin>,
    /// The firmware version, such as `4.15.600`.
    pub fw_version: Option<String>,
    /// Every field as the device sent it.
    pub raw: BTreeMap<String, String>,
}

impl SysInfo {
    /// Parses the file: fields separated by line ends or NUL bytes, each a
    /// key and a value separated by a comma, else `=`, else a space. `None`
    /// when it has no field.
    pub fn parse(content: &[u8]) -> Option<Self> {
        let text = String::from_utf8_lossy(content);
        let raw: BTreeMap<String, String> = text
            .split(['\0', '\n', '\r'])
            .map(str::trim)
            .filter_map(|field| {
                [',', '=', ' ']
                    .iter()
                    .find_map(|&separator| field.split_once(separator))
            })
            .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
            .collect();
        if raw.is_empty() {
            return None;
        }
        Some(Self {
            skin: raw.get("skin").and_then(|value| Skin::parse(value)),
            fw_version: ["fw_ver", "sw_version"]
                .iter()
                .filter_map(|&key| raw.get(key))
                .find(|value| !value.is_empty())
                .cloned(),
            raw,
        })
    }
}

/// An open link to a device that speaks the stock HID protocol.
pub struct HidLink<T> {
    transport: T,
    sequence: Sequence,
}

impl<T: Transport> HidLink<T> {
    /// A link over an opened transport.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            sequence: Sequence::default(),
        }
    }

    /// Sends one command and returns its answer, from `FF <cmd>` on. A refusal
    /// is [`UsbError::Refused`]. `request` names the command in errors.
    pub fn command(
        &mut self,
        id: u8,
        params: &[Param],
        timeout: Duration,
        request: &str,
    ) -> Result<Vec<u8>, UsbError> {
        self.drain()?;
        let seq = self.sequence.next_seq();
        for report in frame::command(id, seq, params) {
            self.transport.write_report(&report)?;
        }

        let deadline = Instant::now() + timeout;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            let Some(report) = self.transport.read_report(left)? else {
                continue;
            };
            let Some(answer) = frame::find_answer(&report, id) else {
                continue;
            };
            return match frame::refusal_code(answer) {
                Some(code) => Err(UsbError::Refused {
                    request: request.to_owned(),
                    cmd: id,
                    code,
                }),
                None => Ok(answer.to_vec()),
            };
        }
        Err(UsbError::NoAnswer {
            request: request.to_owned(),
            waited: timeout,
        })
    }

    /// Reads a whole file of the device. The file is closed again whatever
    /// happens; a failed close does not change the result.
    pub fn read_file(&mut self, path: &str, opts: ReadOpts) -> Result<Vec<u8>, UsbError> {
        let request = format!("open {path} for reading");
        let answer = self.command(
            cmd::OPEN,
            &[Param::Str(path.to_owned()), Param::Str("R".to_owned())],
            opts.timeout,
            &request,
        )?;
        let opened = frame::parse_open_read(&answer).ok_or(UsbError::Unexpected { request })?;

        let data = self.read_data(path, opened, opts);
        // A device that left fails this at once, with nothing sent.
        let _ = self.command(
            cmd::CLOSE,
            &[Param::Byte(opened.handle)],
            opts.close_timeout,
            "close",
        );
        data
    }

    /// Reads what the device says about itself. The second file is tried only
    /// when the device refuses the first or it has no field; silence and a
    /// device that left are returned at once.
    pub fn sysinfo(&mut self, opts: ReadOpts) -> Result<SysInfo, UsbError> {
        let mut refused = None;
        for path in SYSINFO_PATHS {
            match self.read_file(path, opts) {
                Ok(content) => {
                    if let Some(info) = SysInfo::parse(&content) {
                        return Ok(info);
                    }
                }
                Err(error @ UsbError::Refused { .. }) => refused = Some(error),
                Err(error) => return Err(error),
            }
        }
        Err(refused.unwrap_or_else(|| UsbError::Unexpected {
            request: "read the device information".to_owned(),
        }))
    }

    fn read_data(
        &mut self,
        path: &str,
        opened: frame::OpenedForRead,
        opts: ReadOpts,
    ) -> Result<Vec<u8>, UsbError> {
        let request = format!("read {path}");
        if opened.size > opts.max_size {
            return Err(UsbError::TooLarge {
                request,
                size: opened.size,
                limit: opts.max_size,
            });
        }
        let size = opened.size as usize;
        let mut data = Vec::with_capacity(size);
        while data.len() < size {
            let seq = self.sequence.next_seq();
            let params = [Param::Byte(opened.handle), Param::Byte(REPORTS_PER_READ)];
            for report in frame::command(cmd::READ, seq, &params) {
                self.transport.write_report(&report)?;
            }
            let burst = usize::from(REPORTS_PER_READ) * frame::DATA_PER_REPORT;
            let wanted = (size - data.len()).min(burst);
            if self.receive_data(wanted, opts.timeout, &mut data)? == 0 {
                return Err(UsbError::Incomplete {
                    request,
                    got: data.len(),
                    size: opened.size,
                });
            }
        }
        Ok(data)
    }

    /// Collects the data reports of one read command; returns how many bytes
    /// came.
    fn receive_data(
        &mut self,
        wanted: usize,
        timeout: Duration,
        data: &mut Vec<u8>,
    ) -> Result<usize, UsbError> {
        let deadline = Instant::now() + timeout;
        let mut got = 0;
        while got < wanted {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let Some(report) = self.transport.read_report(left)? else {
                continue;
            };
            match frame::read_report(&report, wanted - got) {
                ReadReport::Data(bytes) => {
                    data.extend_from_slice(bytes);
                    got += bytes.len();
                }
                ReadReport::End => break,
                ReadReport::Answer => {}
            }
        }
        Ok(got)
    }

    /// Discards reports left from an earlier exchange.
    fn drain(&mut self) -> Result<(), UsbError> {
        for _ in 0..MAX_DRAIN {
            if self.transport.read_report(DRAIN_WAIT)?.is_none() {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// A fake Hub that answers as the stock service does (contract 7.2.2).
    #[derive(Default)]
    struct FakeHub {
        files: BTreeMap<String, Vec<u8>>,
        /// The size reported at an open, when it is not the real one.
        reported_size: Option<u32>,
        /// Data reports sent in all before the fake ends each read early.
        data_reports: Option<usize>,
        /// Commands that get no answer.
        silent: Vec<u8>,
        /// Commands at which the device leaves the bus.
        gone_at: Option<u8>,
        gone: bool,
        open: Option<(Vec<u8>, usize)>,
        replies: VecDeque<Report>,
        /// Command ids received, in order.
        seen: Vec<u8>,
        /// Paths opened, in order.
        opened: Vec<String>,
    }

    const HANDLE: u8 = 5;

    impl FakeHub {
        fn with(files: &[(&str, &[u8])]) -> Self {
            Self {
                files: files
                    .iter()
                    .map(|(path, content)| ((*path).to_owned(), content.to_vec()))
                    .collect(),
                ..Self::default()
            }
        }

        fn reply(&mut self, bytes: &[u8]) {
            let mut report = [0u8; frame::REPORT_LEN];
            report[..bytes.len()].copy_from_slice(bytes);
            self.replies.push_back(report);
        }
    }

    impl Transport for FakeHub {
        fn write_report(&mut self, report: &Report) -> Result<(), UsbError> {
            let (id, seq) = (report[1], report[2] | 0x80);
            assert_eq!(report[0], 0xFF, "only commands are sent by a reader");
            self.seen.push(id);
            if self.gone_at == Some(id) {
                self.gone = true;
            }
            if self.silent.contains(&id) {
                return Ok(());
            }
            match id {
                cmd::OPEN => {
                    let end = report[5..].iter().position(|&b| b == 0).unwrap() + 5;
                    let path = String::from_utf8(report[5..end].to_vec()).unwrap();
                    assert_eq!(&report[end + 1..end + 4], &[0x80, b'R', 0]);
                    self.opened.push(path.clone());
                    match self.files.get(&path).cloned() {
                        Some(content) => {
                            let size = self.reported_size.unwrap_or(content.len() as u32);
                            let mut answer = vec![0xFF, id, seq, 2, 1, HANDLE, 4];
                            answer.extend_from_slice(&size.to_be_bytes());
                            self.open = Some((content, 0));
                            self.reply(&answer);
                        }
                        None => self.reply(&[0xFF, id, 0xFF, 1, 1, 0x0B]),
                    }
                }
                cmd::READ => {
                    assert_eq!(report[5], HANDLE);
                    let (content, mut at) = self.open.take().expect("a read needs an open file");
                    for _ in 0..report[7] {
                        if at >= content.len() || self.data_reports == Some(0) {
                            // only a read that comes up short gets the end
                            // marker: the Python client has no place for one
                            // after a full burst
                            self.reply(&[frame::END_OF_DATA]);
                            break;
                        }
                        self.data_reports = self.data_reports.map(|left| left - 1);
                        let end = (at + frame::DATA_PER_REPORT).min(content.len());
                        let mut data = vec![0, (end - at) as u8];
                        data.extend_from_slice(&content[at..end]);
                        self.reply(&data);
                        at = end;
                    }
                    self.open = Some((content, at));
                }
                cmd::CLOSE => {
                    self.open = None;
                    self.reply(&[0xFF, id, seq, 1, 1, HANDLE]);
                }
                _ => self.reply(&[0xFF, id, 0xFF, 1, 1, 0x0C]),
            }
            Ok(())
        }

        fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError> {
            if self.gone {
                return Err(UsbError::Gone);
            }
            let report = self.replies.pop_front();
            if report.is_none() {
                std::thread::sleep(timeout.min(Duration::from_millis(1)));
            }
            Ok(report)
        }
    }

    const QUICK: ReadOpts = ReadOpts {
        timeout: Duration::from_millis(200),
        close_timeout: Duration::from_millis(50),
        max_size: 100_000,
    };

    /// For what must not wait until the time is up.
    const SLOW: ReadOpts = ReadOpts {
        timeout: Duration::from_secs(20),
        ..QUICK
    };

    #[test]
    fn a_file_longer_than_one_burst_is_read_whole_and_closed() {
        // two full bursts and a part of a third
        let content: Vec<u8> = (0..7000u32).map(|i| (i % 251) as u8).collect();
        let mut link = HidLink::new(FakeHub::with(&[("/f", &content)]));
        assert_eq!(link.read_file("/f", QUICK).unwrap(), content);
        let reads = link.transport.seen.iter().filter(|&&id| id == cmd::READ);
        assert_eq!(reads.count(), 3);
        assert_eq!(link.transport.seen.last(), Some(&cmd::CLOSE));
    }

    #[test]
    fn an_empty_file_needs_no_read() {
        let mut link = HidLink::new(FakeHub::with(&[("/f", b"")]));
        assert_eq!(link.read_file("/f", QUICK).unwrap(), b"");
        assert_eq!(link.transport.seen, [cmd::OPEN, cmd::CLOSE]);
    }

    #[test]
    fn a_refused_open_names_the_request_and_the_code() {
        let mut link = HidLink::new(FakeHub::default());
        let error = link.read_file("/none", QUICK).unwrap_err();
        assert!(matches!(
            error,
            UsbError::Refused {
                cmd: cmd::OPEN,
                code: 0x0B,
                ..
            }
        ));
        assert_eq!(
            error.to_string(),
            "open /none for reading: the device refused it (not offered by this device, code 0x0B)"
        );
        assert_eq!(link.transport.seen, [cmd::OPEN], "nothing to close");
    }

    #[test]
    fn a_read_that_ends_early_is_an_error_and_the_file_is_closed() {
        let mut hub = FakeHub::with(&[("/f", &[7; 500])]);
        hub.data_reports = Some(2);
        let mut link = HidLink::new(hub);
        let started = Instant::now();
        assert!(matches!(
            link.read_file("/f", SLOW).unwrap_err(),
            UsbError::Incomplete {
                got: 124,
                size: 500,
                ..
            }
        ));
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the end marker ends the wait"
        );
        assert_eq!(link.transport.seen.last(), Some(&cmd::CLOSE));
    }

    #[test]
    fn a_size_over_the_limit_is_refused_before_any_read() {
        let mut hub = FakeHub::with(&[("/f", b"abc")]);
        hub.reported_size = Some(u32::MAX);
        let mut link = HidLink::new(hub);
        assert!(matches!(
            link.read_file("/f", QUICK).unwrap_err(),
            UsbError::TooLarge { size: u32::MAX, .. }
        ));
        assert_eq!(link.transport.seen, [cmd::OPEN, cmd::CLOSE]);
    }

    #[test]
    fn silence_is_no_answer() {
        let mut hub = FakeHub::with(&[("/f", b"abc")]);
        hub.silent = vec![cmd::OPEN];
        let mut link = HidLink::new(hub);
        assert!(matches!(
            link.read_file("/f", QUICK).unwrap_err(),
            UsbError::NoAnswer { waited, .. } if waited == QUICK.timeout
        ));
    }

    #[test]
    fn a_device_that_leaves_stops_the_wait_and_gets_no_close() {
        let mut hub = FakeHub::with(&[("/f", b"abc")]);
        hub.gone_at = Some(cmd::READ);
        let mut link = HidLink::new(hub);
        let started = Instant::now();
        assert!(matches!(
            link.read_file("/f", SLOW).unwrap_err(),
            UsbError::Gone
        ));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(link.transport.seen, [cmd::OPEN, cmd::READ]);
    }

    #[test]
    fn a_failed_close_does_not_lose_the_data() {
        let mut hub = FakeHub::with(&[("/f", b"abc")]);
        hub.silent = vec![cmd::CLOSE];
        let mut link = HidLink::new(hub);
        assert_eq!(link.read_file("/f", QUICK).unwrap(), b"abc");
    }

    #[test]
    fn stale_reports_are_discarded_before_a_command() {
        let mut hub = FakeHub::with(&[("/f", b"abc")]);
        // a late answer to an earlier open, with another handle and size
        hub.reply(&[0xFF, cmd::OPEN, 0x81, 2, 1, 9, 4, 0, 0, 0, 99]);
        let mut link = HidLink::new(hub);
        assert_eq!(link.read_file("/f", QUICK).unwrap(), b"abc");
    }

    #[test]
    fn sysinfo_reads_the_first_file_that_has_fields() {
        let info = b"fw_ver,4.15.600\nskin,0x6A\n";
        let mut link = HidLink::new(FakeHub::with(&[("/sys/sysinfo", info)]));
        let read = link.sysinfo(QUICK).unwrap();
        assert_eq!(read.skin, Some(Skin(106)));
        assert_eq!(read.fw_version.as_deref(), Some("4.15.600"));
        assert_eq!(link.transport.opened, ["/sys/sysinfo"]);

        for first in [None, Some(&b"\n"[..])] {
            let mut hub = FakeHub::with(&[("/rf/deviceinfo", info)]);
            if let Some(content) = first {
                hub.files.insert("/sys/sysinfo".into(), content.to_vec());
            }
            let mut link = HidLink::new(hub);
            assert_eq!(link.sysinfo(QUICK).unwrap(), read);
            assert_eq!(link.transport.opened, SYSINFO_PATHS);
        }
    }

    #[test]
    fn sysinfo_does_not_hide_why_it_failed() {
        let mut link = HidLink::new(FakeHub::default());
        assert!(matches!(
            link.sysinfo(QUICK).unwrap_err(),
            UsbError::Refused { code: 0x0B, .. }
        ));

        let hub = FakeHub {
            silent: vec![cmd::OPEN],
            ..FakeHub::default()
        };
        let mut link = HidLink::new(hub);
        assert!(matches!(
            link.sysinfo(QUICK).unwrap_err(),
            UsbError::NoAnswer { .. }
        ));
        assert_eq!(link.transport.opened.len(), 0);
        assert_eq!(link.transport.seen, [cmd::OPEN], "silence is not retried");
    }

    #[test]
    fn sysinfo_fields_are_parsed_in_every_form_the_devices_use() {
        let parsed =
            SysInfo::parse(b"sw_version=4.15.330\0skin 111\r\nname,a=b, c\0junk\0").unwrap();
        assert_eq!(parsed.skin, Some(Skin(111)));
        assert_eq!(parsed.fw_version.as_deref(), Some("4.15.330"));
        assert_eq!(parsed.raw["name"], "a=b, c");
        assert_eq!(parsed.raw.len(), 3);
        assert_eq!(SysInfo::parse(b"\0\n junk \n"), None);
    }

    #[test]
    fn an_unreadable_skin_is_none() {
        assert_eq!(Skin::parse(" 0x6a "), Some(Skin(106)));
        assert_eq!(Skin::parse("97"), Some(Skin(97)));
        for text in ["", "0x", "six", "-1", "70000"] {
            assert_eq!(Skin::parse(text), None, "{text:?}");
        }
    }
}
