//! Local-only rehearsal for Setup. The interface has no transport, address or
//! account parameter. Every exchange is checked against synthetic read requests.
use super::*;
use crate::hub_ssh::Output;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Case {
    #[default]
    Good,
    #[cfg(test)]
    SystemBusyBox,
    #[cfg(test)]
    ReadDenied,
    #[cfg(test)]
    ShortList,
    #[cfg(test)]
    CutAtRecord,
    #[cfg(test)]
    FindDenied,
    #[cfg(test)]
    NoPrint0,
    #[cfg(test)]
    StatDenied,
    #[cfg(test)]
    LostMetadata,
    #[cfg(test)]
    EmptyArchive,
    #[cfg(test)]
    CorruptHeader,
    NoTar,
    NoFind,
    NoMetadata,
    NoTools,
    EmptyCache,
    MissingRoot,
    Truncated,
    Interrupted,
    #[cfg(test)]
    EmptyUnproven,
    #[cfg(test)]
    NoExit,
    #[cfg(test)]
    ProbeWarning,
    #[cfg(test)]
    EmptyProbe,
    #[cfg(test)]
    LateSwitch,
    #[cfg(test)]
    Changed,
    #[cfg(test)]
    Stderr,
    #[cfg(test)]
    BadList,
    #[cfg(test)]
    ShortFile,
    #[cfg(test)]
    NestedLink,
}
pub fn unit() -> UnitId {
    UnitId::from_serial("00000000000000-000001").unwrap()
}
pub fn capture(case: Case, dir: &Path, notify: &mut dyn FnMut(Progress)) -> Result<Receipt, Error> {
    export(&mut session(case), unit(), dir, notify)
}
pub(super) fn session(case: Case) -> impl Remote {
    Synthetic {
        case,
        identified: false,
        reads: 0,
    }
}
struct Synthetic {
    case: Case,
    identified: bool,
    reads: usize,
}
fn reply(s: &[u8]) -> Output {
    Output {
        status: Some(0),
        stdout: s.into(),
        stderr: vec![],
    }
}
fn archive(case: Case) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, body) in [
        ("cache/", None),
        ("data/", None),
        ("cache/icon", Some("offline")),
        ("data/preferences", Some("demo")),
    ] {
        if name.starts_with("cache")
            && (case == Case::MissingRoot || (body.is_some() && case == Case::EmptyCache))
        {
            continue;
        }
        #[cfg(test)]
        if case == Case::EmptyUnproven && name == "cache/icon" {
            continue;
        }
        let mut header = tar::Header::new_ustar();
        header.set_entry_type(if body.is_some() {
            tar::EntryType::Regular
        } else {
            tar::EntryType::Directory
        });
        let bytes = body.unwrap_or("").as_bytes();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o700);
        header.set_cksum();
        builder.append_data(&mut header, name, bytes).unwrap();
    }
    let mut stream = builder.into_inner().unwrap();
    #[cfg(test)]
    match case {
        Case::EmptyArchive => stream.clear(),
        Case::CorruptHeader => stream[0] ^= 1,
        _ => {}
    }
    if case == Case::Truncated {
        stream.truncate(stream.len() - 512);
    }
    stream
}
impl Remote for Synthetic {
    fn host(&self) -> &str {
        "demo.invalid"
    }
    fn exec(&mut self, cmd: &str, input: &[u8], _: Duration) -> Result<Output, SshError> {
        assert!(input.is_empty());
        if cmd.starts_with("part=") {
            #[cfg(test)]
            if self.case == Case::LateSwitch && self.identified {
                return Ok(reply(&[]));
            }
            self.identified = true;
            return Ok(reply(
                b"harmony!\0\0\0\x06unitid\0\0\0\x1500000000000000-000001",
            ));
        }
        assert!(self.identified);
        if cmd == STOCK {
            return Ok(reply(b"2.6.31\n"));
        }
        if cmd == CACHE {
            #[cfg(test)]
            if self.case == Case::EmptyUnproven {
                return Ok(Output {
                    status: Some(1),
                    ..Default::default()
                });
            }
            return Ok(reply(if self.case == Case::EmptyCache {
                b""
            } else {
                b"icon\n"
            }));
        }
        if cmd.contains(" && stat -c ") {
            #[cfg(test)]
            if self.case == Case::LostMetadata && self.reads > 0 {
                return Ok(Output {
                    status: Some(127),
                    ..Default::default()
                });
            }
            #[cfg(test)]
            if self.case == Case::StatDenied {
                return Ok(Output {
                    status: Some(126),
                    ..Default::default()
                });
            }
            #[cfg(test)]
            assert!(!matches!(self.case, Case::CutAtRecord | Case::FindDenied));
            if self.case == Case::NoMetadata {
                return Ok(Output {
                    status: Some(127),
                    ..Default::default()
                });
            }
            let mut info = "41ed 0 0 0 1 1 1 2 0";
            if cmd.ends_with(" 'cache/icon'") {
                info = "81a4 0 0 7 1 2 1 1 1";
            }
            if cmd.ends_with(" 'data/preferences'") {
                info = "81a4 0 0 4 1 3 2 1 1";
            }
            if cmd.ends_with(" 'data'") {
                info = "41ed 0 0 0 1 1 2 2 0";
            }
            #[cfg(test)]
            if self.case == Case::NestedLink && cmd.ends_with(" 'cache/icon'") {
                info = "a1ff 0 0 7 1 2 1 1 1";
            }
            #[cfg(test)]
            if self.case == Case::Changed && self.reads == 2 && cmd.ends_with(" 'cache/icon'") {
                info = "81a4 0 0 7 2 2 1 1 2";
            }
            return Ok(reply(info.as_bytes()));
        }
        panic!("unexpected backup operation");
    }
    fn exec_to(
        &mut self,
        cmd: &str,
        out: &mut dyn Write,
        _: Duration,
        notify: &mut dyn FnMut(u64),
    ) -> Result<(Option<u32>, Vec<u8>), SshError> {
        assert!(self.identified);
        let mut bytes = vec![];
        if TAR.iter().any(|tool| cmd == tar_probe(tool)) {
            #[cfg(test)]
            if self.case == Case::SystemBusyBox && !cmd.contains("/bin/busybox tar") {
                return Ok((Some(127), vec![]));
            }
            #[cfg(test)]
            if matches!(self.case, Case::ProbeWarning | Case::EmptyProbe) {
                if self.case == Case::ProbeWarning {
                    out.write_all(&[0; 1536]).map_err(SshError::Local)?;
                    return Ok((Some(0), b"skipped member".to_vec()));
                }
                out.write_all(&[0; 1024]).map_err(SshError::Local)?;
                return Ok((Some(0), vec![]));
            }
            #[cfg(test)]
            if self.case == Case::NoExit {
                return Ok((None, vec![]));
            }
            if matches!(
                self.case,
                Case::NoTar | Case::NoFind | Case::NoTools | Case::NoMetadata
            ) {
                return Ok((Some(127), vec![]));
            }
            #[cfg(test)]
            if matches!(
                self.case,
                Case::ReadDenied
                    | Case::ShortList
                    | Case::CutAtRecord
                    | Case::FindDenied
                    | Case::NoPrint0
                    | Case::StatDenied
                    | Case::LostMetadata
                    | Case::BadList
                    | Case::ShortFile
                    | Case::Changed
                    | Case::NestedLink
            ) {
                return Ok((Some(127), vec![]));
            }
            bytes.resize(1536, 0);
        } else if cmd == "cd / && /bin/tar -cf - cache data"
            || cmd == "cd / && /bin/busybox tar -cf - cache data"
        {
            bytes = archive(self.case);
            if self.case == Case::Interrupted {
                out.write_all(&bytes[..512]).map_err(SshError::Local)?;
                return Ok((None, vec![]));
            }
            #[cfg(test)]
            if self.case == Case::Stderr {
                out.write_all(&bytes).map_err(SshError::Local)?;
                return Ok((Some(0), b"could not read".to_vec()));
            }
        } else if cmd == local_tar::LIST {
            #[cfg(test)]
            match self.case {
                Case::CutAtRecord => {
                    out.write_all(b"cache\0cache/icon\0data\0")
                        .map_err(SshError::Local)?;
                    return Ok((Some(0), vec![]));
                }
                Case::FindDenied => {
                    return Ok((Some(1), b"find: data/-print0: Permission denied".to_vec()))
                }
                Case::NoPrint0 => return Ok((Some(1), b"find: unrecognized: -print0".to_vec())),
                _ => {}
            }
            #[cfg(test)]
            if self.case == Case::ReadDenied {
                return Ok((Some(127), vec![]));
            }
            #[cfg(test)]
            if self.case == Case::ShortList {
                out.write_all(b"cache").map_err(SshError::Local)?;
                return Ok((Some(0), vec![]));
            }
            if matches!(self.case, Case::NoTools | Case::NoFind) {
                return Ok((Some(127), vec![]));
            }
            bytes.extend_from_slice(b"cache\0cache/icon\0data\0data/preferences\0");
            #[cfg(test)]
            if self.case == Case::BadList {
                bytes.extend_from_slice(b"data/../elsewhere\0");
            }
            bytes.extend_from_slice(b"HNG-END\n");
        } else if cmd.contains(" && for f in * .[!.]* ..?*;") {
            #[cfg(test)]
            if self.case == Case::ReadDenied {
                return Ok((Some(1), b"permission denied".to_vec()));
            }
            if self.case == Case::NoTools {
                return Ok((Some(127), vec![]));
            }
            if cmd.contains(" && cd 'cache' &&") {
                bytes.extend_from_slice(b"icon\0\0");
            } else if cmd.contains(" && cd 'data' &&") {
                bytes.extend_from_slice(b"preferences\0\0");
            } else {
                panic!("unexpected listing");
            }
        } else if cmd.ends_with(" && cat 'cache/icon'") {
            self.reads += 1;
            bytes.extend_from_slice(b"offline");
            #[cfg(test)]
            if self.case == Case::ShortFile {
                bytes.pop();
            }
        } else if cmd.ends_with(" && cat 'data/preferences'") {
            self.reads += 1;
            bytes.extend_from_slice(b"demo");
        } else {
            panic!("unexpected backup operation");
        }
        out.write_all(&bytes).map_err(SshError::Local)?;
        notify(bytes.len() as u64);
        Ok((Some(0), vec![]))
    }
}
