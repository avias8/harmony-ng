//! Commands and file reads over a report transport.
//!
//! Ported from `HarmonyHid.command`, `open_file_read`, `read_file_chunks`,
//! `close_file` and `read_file` in `tools/harmony_hid.py`. The transport is a
//! trait, so the same client runs over the operating system's HID device and
//! over the fake Hub of the tests.

use std::time::{Duration, Instant};

use super::frame::{self, cmd, Param, ReadReport, Report, Sequence};
use super::UsbError;

/// Sends and receives 64-byte reports. Implemented per operating system in
/// [`super::device`], and by the fake Hub of the tests.
pub trait Transport {
    /// Writes one report.
    fn write_report(&mut self, report: &Report) -> Result<(), UsbError>;

    /// Waits up to `timeout` for one report; `None` when none came.
    fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError>;
}

/// A boxed transport is a transport: [`super::device::open_hub`] returns one
/// whose type depends on the operating system.
impl<T: Transport + ?Sized> Transport for Box<T> {
    fn write_report(&mut self, report: &Report) -> Result<(), UsbError> {
        (**self).write_report(report)
    }

    fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError> {
        (**self).read_report(timeout)
    }
}

/// How long the client waits for the device.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    /// For the answer to an open, and for each burst of a read.
    pub open_and_read: Duration,
    /// For the answer to a close.
    pub close: Duration,
    /// For each stale report discarded before a command.
    pub drain: Duration,
}

impl Default for Timeouts {
    /// The values of the Python client: 15 s, 10 s, 10 ms.
    fn default() -> Self {
        Self {
            open_and_read: Duration::from_secs(15),
            close: Duration::from_secs(10),
            drain: Duration::from_millis(10),
        }
    }
}

/// The data reports asked for per read command, as the Python client does.
const REPORTS_PER_READ: u8 = 50;

/// At most this many stale reports are discarded before a command, so a
/// device that never stops sending cannot hold the client.
const MAX_DRAIN: usize = 64;

/// A client of the stock HID protocol over a [`Transport`].
pub struct Client<T> {
    transport: T,
    sequence: Sequence,
    timeouts: Timeouts,
}

impl<T: Transport> Client<T> {
    /// A client with the default timeouts.
    pub fn new(transport: T) -> Self {
        Self::with_timeouts(transport, Timeouts::default())
    }

    /// A client with the given timeouts (shorter ones in tests).
    pub fn with_timeouts(transport: T, timeouts: Timeouts) -> Self {
        Self {
            transport,
            sequence: Sequence::default(),
            timeouts,
        }
    }

    /// The transport, for tests that look at what the device saw.
    #[cfg(test)]
    pub(crate) fn transport_ref(&self) -> &T {
        &self.transport
    }

    /// Reads a whole file of the device, such as `/sys/sysinfo`.
    ///
    /// The file is closed again whatever happens; a failed close after a
    /// complete read does not fail the read.
    pub fn read_file(&mut self, path: &str) -> Result<Vec<u8>, UsbError> {
        let opened = self.open_for_read(path)?;
        let data = self.read_data(path, opened);
        let _ = self.close(opened.handle);
        data
    }

    fn open_for_read(&mut self, path: &str) -> Result<frame::OpenedForRead, UsbError> {
        let what = format!("open {path} for reading");
        let answer = self.command(
            cmd::OPEN,
            &[Param::Str(path.to_owned()), Param::Str("R".to_owned())],
            self.timeouts.open_and_read,
            &what,
        )?;
        frame::parse_open_read(&answer).ok_or(UsbError::Unexpected { what })
    }

    fn read_data(&mut self, path: &str, opened: frame::OpenedForRead) -> Result<Vec<u8>, UsbError> {
        let size = opened.size as usize;
        let mut data = Vec::with_capacity(size);
        while data.len() < size {
            let wanted =
                (size - data.len()).min(usize::from(REPORTS_PER_READ) * frame::DATA_PER_REPORT);
            let seq = self.sequence.next_seq();
            let request = frame::command(
                cmd::READ,
                seq,
                &[Param::Byte(opened.handle), Param::Byte(REPORTS_PER_READ)],
            );
            self.transport.write_report(&request[0])?;

            let got = self.receive_data(wanted, &mut data)?;
            if got == 0 {
                return Err(UsbError::Incomplete {
                    what: format!("read {path}"),
                    got: data.len(),
                    size,
                });
            }
        }
        Ok(data)
    }

    /// Collects the data reports of one read command; returns how many bytes
    /// came.
    fn receive_data(&mut self, wanted: usize, data: &mut Vec<u8>) -> Result<usize, UsbError> {
        let deadline = Instant::now() + self.timeouts.open_and_read;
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

    fn close(&mut self, handle: u8) -> Result<(), UsbError> {
        let what = format!("close handle {handle}");
        self.command(
            cmd::CLOSE,
            &[Param::Byte(handle)],
            self.timeouts.close,
            &what,
        )
        .map(|_| ())
    }

    /// Sends one command and waits for its answer. A refusal is an error.
    fn command(
        &mut self,
        id: u8,
        params: &[Param],
        timeout: Duration,
        what: &str,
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
            if let Some(answer) = frame::find_answer(&report, id) {
                if let Some(code) = frame::refusal_code(answer) {
                    return Err(UsbError::Refused {
                        what: what.to_owned(),
                        code,
                    });
                }
                return Ok(answer.to_vec());
            }
        }
        Err(UsbError::NoAnswer {
            what: what.to_owned(),
        })
    }

    /// Discards reports left from an earlier exchange.
    fn drain(&mut self) -> Result<(), UsbError> {
        for _ in 0..MAX_DRAIN {
            if self.transport.read_report(self.timeouts.drain)?.is_none() {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! A fake Hub that answers like the stock hal (the `FakeDevice` of
    //! `tests/test_hid_error_marker.py`, with files to read).

    use std::collections::{BTreeMap, VecDeque};
    use std::time::Duration;

    use super::super::frame::{Report, REPORT_LEN};
    use super::super::UsbError;
    use super::Transport;

    #[derive(Default)]
    pub struct FakeHub {
        /// Readable files.
        pub files: BTreeMap<String, Vec<u8>>,
        /// Commands refused with this code.
        pub refuse: BTreeMap<u8, u8>,
        /// Data reports per read command before the fake stops answering.
        pub stall_after: Option<usize>,
        /// Every sequence number seen.
        pub seqs: Vec<u8>,
        /// Handles closed.
        pub closed: Vec<u8>,
        open: Option<(u8, Vec<u8>, usize)>,
        replies: VecDeque<Report>,
    }

    impl FakeHub {
        pub fn with_file(path: &str, content: &[u8]) -> Self {
            let mut hub = Self::default();
            hub.files.insert(path.to_owned(), content.to_vec());
            hub
        }

        fn reply(&mut self, bytes: &[u8]) {
            let mut report = [0u8; REPORT_LEN];
            report[..bytes.len()].copy_from_slice(bytes);
            self.replies.push_back(report);
        }

        fn strings(params: &[u8]) -> Vec<String> {
            params
                .split(|&b| b == 0)
                .filter_map(|s| s.strip_prefix(&[0x80]))
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect()
        }

        fn handle(&mut self, request: Vec<u8>) {
            let (id, seq) = (request[1], request[2]);
            self.seqs.push(seq);
            if let Some(&code) = self.refuse.get(&id) {
                return self.reply(&[0xFF, id, 0xFF, 0x01, 0x01, code]);
            }
            let s = seq | 0x80;
            match id {
                0x01 => {
                    let strings = Self::strings(&request[4..]);
                    let Some(content) = self.files.get(&strings[0]).cloned() else {
                        return self.reply(&[0xFF, id, 0xFF, 0x01, 0x01, 0x0B]);
                    };
                    let size = (content.len() as u32).to_be_bytes();
                    self.open = Some((5, content, 0));
                    self.reply(&[
                        0xFF, 0x01, s, 0x02, 0x01, 0x05, 0x04, size[0], size[1], size[2], size[3],
                    ]);
                }
                0x04 => {
                    let reports = usize::from(request[7]);
                    let limit = self.stall_after.unwrap_or(reports).min(reports);
                    if let Some((_, content, at)) = self.open.as_mut() {
                        let mut chunks = Vec::new();
                        for _ in 0..limit {
                            if *at >= content.len() {
                                break;
                            }
                            let end = (*at + 62).min(content.len());
                            chunks.push(content[*at..end].to_vec());
                            *at = end;
                        }
                        for chunk in chunks {
                            let mut bytes = vec![0x00, chunk.len() as u8];
                            bytes.extend_from_slice(&chunk);
                            self.reply(&bytes);
                        }
                    }
                }
                0x07 => {
                    self.closed.push(request[5]);
                    self.open = None;
                    self.reply(&[0xFF, 0x07, s, 0x01, 0x01, 0x05]);
                }
                _ => self.reply(&[0xFF, id, s, 0x00]),
            }
        }
    }

    impl Transport for FakeHub {
        /// Every command of the tests fits one report.
        fn write_report(&mut self, report: &Report) -> Result<(), UsbError> {
            if report[0] == 0xFF {
                self.handle(report.to_vec());
            }
            Ok(())
        }

        fn read_report(&mut self, _timeout: Duration) -> Result<Option<Report>, UsbError> {
            Ok(self.replies.pop_front())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeHub;
    use super::*;

    fn quick() -> Timeouts {
        Timeouts {
            open_and_read: Duration::from_millis(20),
            close: Duration::from_millis(20),
            drain: Duration::from_millis(1),
        }
    }

    #[test]
    fn a_file_is_read_whole_and_closed() {
        let content: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let mut client =
            Client::with_timeouts(FakeHub::with_file("/sys/sysinfo", &content), quick());
        assert_eq!(client.read_file("/sys/sysinfo").unwrap(), content);
        assert_eq!(client.transport.closed, vec![5]);
    }

    #[test]
    fn an_empty_file_reads_as_empty() {
        let mut client = Client::with_timeouts(FakeHub::with_file("/sys/sysinfo", b""), quick());
        assert_eq!(client.read_file("/sys/sysinfo").unwrap(), b"");
    }

    #[test]
    fn a_refused_open_is_an_error_with_its_code() {
        let mut hub = FakeHub::with_file("/sys/sysinfo", b"x");
        hub.refuse.insert(0x01, 0x0B);
        let mut client = Client::with_timeouts(hub, quick());
        match client.read_file("/sys/sysinfo") {
            Err(UsbError::Refused { code, .. }) => assert_eq!(code, 0x0B),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_missing_file_is_refused() {
        let mut client = Client::with_timeouts(FakeHub::default(), quick());
        assert!(matches!(
            client.read_file("/sys/nothing"),
            Err(UsbError::Refused { code: 0x0B, .. })
        ));
    }

    #[test]
    fn a_read_that_stops_short_is_incomplete_and_still_closes() {
        let mut hub = FakeHub::with_file("/sys/sysinfo", &[b'a'; 200]);
        hub.stall_after = Some(1);
        let mut client = Client::with_timeouts(hub, quick());
        // one report per read command: 200 bytes still arrive, in 4 commands
        assert_eq!(client.read_file("/sys/sysinfo").unwrap().len(), 200);

        let mut hub = FakeHub::with_file("/sys/sysinfo", &[b'a'; 200]);
        hub.stall_after = Some(0);
        let mut client = Client::with_timeouts(hub, quick());
        match client.read_file("/sys/sysinfo") {
            Err(UsbError::Incomplete { got, size, .. }) => assert_eq!((got, size), (0, 200)),
            other => panic!("expected an incomplete read, got {other:?}"),
        }
        assert_eq!(client.transport.closed, vec![5]);
    }

    #[test]
    fn a_silent_device_gives_no_answer() {
        struct Silent;
        impl Transport for Silent {
            fn write_report(&mut self, _: &Report) -> Result<(), UsbError> {
                Ok(())
            }
            fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError> {
                std::thread::sleep(timeout.min(Duration::from_millis(5)));
                Ok(None)
            }
        }
        let mut client = Client::with_timeouts(Silent, quick());
        assert!(matches!(
            client.read_file("/sys/sysinfo"),
            Err(UsbError::NoAnswer { .. })
        ));
    }

    #[test]
    fn sequence_127_is_never_sent() {
        let mut client = Client::with_timeouts(FakeHub::with_file("/f", b"1"), quick());
        for _ in 0..100 {
            client.read_file("/f").unwrap();
        }
        let seqs = &client.transport.seqs;
        assert!(!seqs.contains(&127) && !seqs.contains(&0));
        assert_eq!(seqs.iter().max(), Some(&126));
    }
}
