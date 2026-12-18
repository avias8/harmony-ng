//! Last resort when no tar program works. Make the TAR locally from two equal
//! inventories and length-checked streams. Never parse ls output for paths,
//! follow symlinks, read device nodes or interpolate unchecked names.
use super::*;
use std::collections::BTreeMap;

// A clean exit alone cannot distinguish a complete list from a stream cut
// between names. The shell emits this marker only after find succeeds.
pub(super) const LIST: &str = "cd / && find cache data -print0 && echo HNG-END";
const LIST_END: &[u8] = b"\0HNG-END\n";
const MAX_LIST: u64 = 1024 * 1024;
const MAX_ENTRIES: usize = 4096;

#[derive(PartialEq, Eq, Debug)]
struct Metadata {
    mode: u32,
    uid: u64,
    gid: u64,
    size: u64,
    modified: u64,
    inode: u64,
    device: u64,
    links: u64,
    changed: u64,
}

impl Metadata {
    fn directory(&self) -> bool {
        self.mode & 0o170000 == 0o040000
    }
    fn parse(data: &[u8]) -> Option<Self> {
        let s = std::str::from_utf8(data).ok()?;
        let mut f = s.split_ascii_whitespace();
        let meta = Self {
            mode: u32::from_str_radix(f.next()?, 16).ok()?,
            uid: f.next()?.parse().ok()?,
            gid: f.next()?.parse().ok()?,
            size: f.next()?.parse().ok()?,
            modified: f.next()?.parse().ok()?,
            inode: f.next()?.parse().ok()?,
            device: f.next()?.parse().ok()?,
            links: f.next()?.parse().ok()?,
            changed: f.next()?.parse().ok()?,
        };
        if f.next().is_some() {
            return None;
        }
        Some(meta)
    }
}

/// A relative POSIX path, starting at one of the two fixed roots. Restrict
/// names to a single representable ustar path and one shell literal. In
/// particular, no quotes, slashes from alternate platforms, or dot segments.
#[derive(PartialOrd, Ord, PartialEq, Eq)]
struct Member(String);
impl Member {
    fn checked(name: &[u8]) -> Result<Self, Error> {
        let s = std::str::from_utf8(name).map_err(|_| Error::Unsupported)?;
        if s.len() > 100
            || !matches!(s.split('/').next(), Some("cache" | "data"))
            || s.split('/').any(|part| matches!(part, "" | "." | ".."))
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/ _-+.@=%,()".contains(&b))
        {
            return Err(Error::Unsupported);
        }
        Ok(Self(s.to_owned()))
    }
    fn guarded(&self) -> String {
        let mut cmd = "cd /".to_owned();
        for n in self.0.match_indices('/').map(|p| p.0).chain([self.0.len()]) {
            cmd.push_str(" && test ! -L '");
            cmd.push_str(&self.0[..n]);
            cmd.push('\'');
        }
        cmd
    }
    fn metadata(&self, remote: &mut dyn Remote) -> Result<Metadata, Error> {
        let cmd = format!(
            "{} && stat -c '%f %u %g %s %Y %i %d %h %Z' '{}'",
            self.guarded(),
            self.0
        );
        let out = remote.exec(&cmd, b"", WAIT)?;
        if !status(out.status)? || !out.stderr.is_empty() {
            return Err(if out.status == Some(127) && out.stdout.is_empty() {
                Error::Metadata
            } else {
                Error::FileMetadata
            });
        }
        // Some stock stat versions echo unsupported format directives.
        // Empty or partial replies cannot establish a capability gap.
        let m = Metadata::parse(&out.stdout).ok_or_else(|| {
            if out.stdout.contains(&b'%') || out.stdout.contains(&b'?') {
                Error::Metadata
            } else {
                Error::FileMetadata
            }
        })?;
        if !m.directory() && (m.mode & 0o170000 != 0o100000 || m.links != 1 || m.size > MAX_BYTES) {
            return Err(Error::Unsupported);
        }
        Ok(m)
    }
}

type Inventory = BTreeMap<Member, Metadata>;
// Some small BusyBox builds omit find or -print0. Ask the existing shell to
// enumerate one directory at a time. Include dotfiles, never descend through a
// link and require an explicit end marker even for an empty folder.
fn children(remote: &mut dyn Remote, dir: &Member) -> Result<Vec<Member>, Error> {
    let cmd = format!(
        "{} && cd '{}' && test -r . && test -x . && \
         for f in * .[!.]* ..?*; do \
         if test -e \"$f\" || test -L \"$f\"; then printf '%s\\000' \"$f\" || exit 1; fi; \
         done && printf '\\000'",
        dir.guarded(),
        dir.0
    );
    let mut sink = Limited::new(Vec::<u8>::new(), MAX_LIST);
    let result = remote.exec_to(&cmd, &mut sink, WAIT, &mut |_| {});
    if sink.overflow {
        return Err(Error::Unsupported);
    }
    let (code, err) = result?;
    if !status(code)? || !err.is_empty() {
        return Err(if code == Some(127) && sink.inner.is_empty() {
            Error::Tools
        } else {
            Error::Enumeration
        });
    }
    // An incomplete response is not proof of a missing tool.
    let listing = sink.inner.strip_suffix(&[0]).ok_or(Error::Enumeration)?;
    if listing.is_empty() {
        return Ok(vec![]);
    }
    let names = listing.strip_suffix(&[0]).ok_or(Error::Enumeration)?;
    let mut children = Vec::new();
    for name in names.split(|b| *b == 0) {
        if name.contains(&b'/') || children.len() >= MAX_ENTRIES {
            return Err(Error::Unsupported);
        }
        let name = std::str::from_utf8(name).map_err(|_| Error::Unsupported)?;
        children.push(Member::checked(format!("{}/{name}", dir.0).as_bytes())?);
    }
    Ok(children)
}

fn enumerate(remote: &mut dyn Remote) -> Result<Inventory, Error> {
    use std::collections::VecDeque;
    let mut queue = VecDeque::from([Member("cache".into()), Member("data".into())]);
    let mut items = Inventory::new();
    while let Some(name) = queue.pop_front() {
        let info = checked_metadata(&items, &name, remote)?;
        if info.directory() {
            let names = children(remote, &name)?;
            if names.len() + items.len() + queue.len() + 1 > MAX_ENTRIES {
                return Err(Error::Unsupported);
            }
            queue.extend(names);
        }
        items.insert(name, info);
    }
    Ok(items)
}

fn checked_metadata(
    inventory: &Inventory,
    name: &Member,
    remote: &mut dyn Remote,
) -> Result<Metadata, Error> {
    if inventory.len() >= MAX_ENTRIES || inventory.contains_key(name) {
        return Err(Error::Unsupported);
    }
    // Missing, substituted or cross-filesystem parents cannot lead to a read.
    let parent = if let Some((p, _)) = name.0.rsplit_once('/') {
        Some(
            inventory
                .get(&Member(p.into()))
                .filter(|m| m.directory())
                .ok_or(Error::FileMetadata)?,
        )
    } else {
        None
    };
    let info = name.metadata(remote).map_err(|error| {
        if error == Error::Metadata && !inventory.is_empty() {
            Error::FileMetadata
        } else {
            error
        }
    })?;
    if parent.map_or(!info.directory(), |p| p.device != info.device) {
        return Err(Error::Unsupported);
    }
    Ok(info)
}

fn inventory(remote: &mut dyn Remote) -> Result<Inventory, Error> {
    let mut sink = Limited::new(Vec::<u8>::new(), MAX_LIST);
    let stream = remote.exec_to(LIST, &mut sink, WAIT, &mut |_| {});
    if sink.overflow {
        return Err(Error::Unsupported);
    }
    let (code, err) = stream?;
    if !status(code)? {
        // Only a missing find or unsupported -print0 justifies switching
        // to shell enumeration. A failed directory read is a hard stop.
        let unsupported = matches!(code, Some(1 | 2))
            && err.split(|b| *b == b'\n').next().is_some_and(|line| {
                line.starts_with(b"find: unrecognized: -print0")
                    || line.starts_with(b"find: unknown predicate '-print0'")
                    || line.starts_with(b"find: invalid predicate '-print0'")
            });
        if (code == Some(127) || unsupported) && sink.inner.is_empty() {
            return enumerate(remote);
        }
        return Err(Error::Enumeration);
    }
    if !err.is_empty() {
        return Err(Error::Enumeration);
    }
    let names = sink
        .inner
        .strip_suffix(LIST_END)
        .ok_or(Error::Enumeration)?;
    // Confirm both roots before querying stat. Missing metadata must never
    // hide a missing root or a truncated enumeration.
    for root in [b"cache".as_slice(), b"data"] {
        if !names.split(|b| *b == 0).any(|name| name == root) {
            return Err(Error::Folders);
        }
    }
    let mut inventory = Inventory::new();
    for name in names.split(|b| *b == 0) {
        let name = Member::checked(name)?;
        let info = checked_metadata(&inventory, &name, remote)?;
        inventory.insert(name, info);
    }
    Ok(inventory)
}

/// A Python TAR has no factory identity. Compare every regular file with
/// the live inventory. Only names from the checked Hub inventory reach SSH.
pub(super) fn matches_live(remote: &mut dyn Remote, path: &Path) -> Result<bool, Error> {
    let before = inventory(remote)?;
    let mut remaining: BTreeMap<_, _> = before
        .iter()
        .map(|(k, v)| (k.0.as_bytes(), (k, v)))
        .collect();
    let mut tar = tar::Archive::new(File::open(path)?);
    for item in tar.entries()?.raw(true) {
        let mut item = item?;
        let raw = item.path_bytes();
        let key = raw.strip_suffix(b"/").unwrap_or(&raw);
        let Some((name, meta)) = remaining.remove(key) else {
            return Ok(false);
        };
        if meta.directory() != item.header().entry_type().is_dir() {
            return Ok(false);
        }
        if meta.directory() {
            continue;
        }
        if meta.size != item.size() {
            return Ok(false);
        }
        let mut archived = Sha256::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = item.read(&mut buf)?;
            if n == 0 {
                break;
            }
            archived.update(&buf[..n]);
        }
        let mut sink = io::sink();
        let mut live = Capture {
            writer: Limited::new(&mut sink, meta.size),
            hash: Sha256::new(),
        };
        let cmd = format!(
            "{} && test -f '{}' && cat '{}'",
            name.guarded(),
            name.0,
            name.0
        );
        let (code, err) = remote.exec_to(&cmd, &mut live, STREAM_IDLE, &mut |_| {})?;
        if !status(code)?
            || !err.is_empty()
            || live.writer.left != 0
            || live.hash.finalize() != archived.finalize()
        {
            return Ok(false);
        }
    }
    Ok(remaining.is_empty() && inventory(remote)? == before)
}

pub(super) fn build(
    remote: &mut dyn Remote,
    out: &mut dyn Write,
    notify: &mut dyn FnMut(Progress),
) -> Result<readback::Contents, Error> {
    let inventory_before = inventory(remote)?;
    // Once inventory succeeded the tools are known to work. A subsequent
    // disappearance or broken response must stop the backup without an offer.
    let recheck = |error: Error| {
        if error.can_offer_temporary() {
            Error::Changed
        } else {
            error
        }
    };
    let mut copied = 0;
    let method = Method::ComputerArchive;
    notify(Progress::Copying(method, 0));
    for (name, entry) in &inventory_before {
        let mut h = tar::Header::new_ustar();
        h.set_path(&name.0).map_err(|_| Error::Unsupported)?;
        h.set_mode(entry.mode & 0o7777);
        h.set_uid(entry.uid);
        h.set_gid(entry.gid);
        h.set_mtime(entry.modified);
        h.set_entry_type(if entry.directory() {
            tar::EntryType::Directory
        } else {
            tar::EntryType::Regular
        });
        h.set_size(if entry.directory() { 0 } else { entry.size });
        h.set_cksum();
        out.write_all(h.as_bytes())?;
        if entry.directory() {
            continue;
        }
        if name.metadata(remote).map_err(recheck)? != *entry {
            return Err(Error::Changed);
        }
        let cmd = format!(
            "{} && test -f '{}' && cat '{}'",
            name.guarded(),
            name.0,
            name.0
        );
        let mut sink = Limited::new(&mut *out, entry.size);
        let stream = remote.exec_to(&cmd, &mut sink, STREAM_IDLE, &mut |n| {
            notify(Progress::Copying(method, copied + n))
        });
        if sink.overflow {
            return Err(Error::Changed);
        }
        let (code, err) = stream?;
        if !status(code)? || !err.is_empty() || sink.left != 0 {
            return Err(Error::Read);
        }
        let pad = (512 - entry.size % 512) % 512;
        out.write_all(&[0u8; 512][..pad as usize])?;
        copied += entry.size;
    }
    notify(Progress::CheckingFiles);
    if inventory(remote).map_err(recheck)? != inventory_before {
        return Err(Error::Changed);
    }
    out.write_all(&[0; 1024])?;
    Ok(inventory_before
        .into_iter()
        .map(|(name, meta)| {
            (
                name.0.into_bytes(),
                (!meta.directory()).then_some(meta.size),
            )
        })
        .collect())
}
