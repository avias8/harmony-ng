//! The OTA updater can park plugin programs in RAM. The verified rolling
//! backup survives a reboot even if flash was too full to put one back.
use crate::hub_ssh::Remote;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug)]
pub struct Saved {
    path: PathBuf,
    hash: [u8; 32],
}

fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        && !s.starts_with(['.', '-'])
}

fn invalid() -> io::Error {
    io::Error::other("Cannot verify the saved plugin program")
}

fn program(bytes: &[u8], id: &str) -> io::Result<Vec<u8>> {
    if !valid_id(id) {
        return Err(invalid());
    }
    let prefix = format!("data/harmony/plugins/{id}/");
    let mut out = tar::Builder::new(Vec::new());
    let mut manifest = false;
    for entry in tar::Archive::new(bytes).entries()? {
        let mut entry = entry?;
        let path = std::str::from_utf8(&entry.path_bytes())
            .map_err(|_| invalid())?
            .to_owned();
        let Some(name) = path.trim_start_matches('/').strip_prefix(&prefix) else {
            continue;
        };
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            continue;
        }
        if !kind.is_file()
            || name.contains('\\')
            || name.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return Err(invalid());
        }
        manifest |= name == "manifest.json";
        let mut header = tar::Header::new_gnu();
        header.set_mode(entry.header().mode()? & 0o777);
        header.set_size(entry.size());
        out.append_data(&mut header, name, &mut entry)?;
    }
    if !manifest {
        return Err(invalid());
    }
    out.into_inner()
}

impl Saved {
    pub fn new(path: &Path) -> io::Result<Self> {
        Ok(Self {
            path: path.into(),
            hash: Sha256::digest(fs::read(path)?).into(),
        })
    }

    /// Called on the same, identity-checked Hub after version and file verification.
    pub fn finish(&self, session: &mut dyn Remote) -> io::Result<()> {
        let run = |session: &mut dyn Remote, cmd: &str, input: &[u8]| {
            session
                .exec(cmd, input, Duration::from_secs(90))
                .ok()
                .filter(|o| o.success())
                .map(|o| o.stdout_text())
                .ok_or_else(invalid)
        };
        let mark = run(
            session,
            "f=/data/harmony/ota_plugins_moved; [ ! -e \"$f\" ] || cat \"$f\"",
            &[],
        )?;
        if mark.is_empty() {
            return Ok(());
        }
        let bytes = fs::read(&self.path)?;
        if self.hash != <[u8; 32]>::from(Sha256::digest(&bytes)) {
            return Err(invalid());
        }
        for line in mark.lines() {
            let (id, running) = line.split_once(' ').ok_or_else(invalid)?;
            if !matches!(running, "0" | "1") {
                return Err(invalid());
            }
            let archive = program(&bytes, id)?;
            let hash = crate::remote::identity::sha256_hex(&archive);
            let cmd = format!(
                r#"set -e
cd /data/harmony
[ ! -e /tmp/ota_update.lock ] && [ ! -L plugins ] && [ -d plugins ] || exit 1
grep -Fxq '{id} {running}' ota_plugins_moved || exit 1
[ ! -L plugins/{id} ] || exit 1
if [ ! -e plugins/{id} ]; then
umask 077
f=$(mktemp /tmp/setup-plugin.XXXXXX)
trap 'rm -f "$f"' EXIT
cat > "$f"
[ "$(sha256sum "$f" | cut -d' ' -f1)" = "{hash}" ] || exit 1
d=$(mktemp -d plugins/.restore.XXXXXX)
trap 'rm -f "$f"; [ -z "$d" ] || rm -rf "$d"' EXIT
tar -xf "$f" -C "$d"
[ -f "$d/manifest.json" ] && [ ! -e plugins/{id} ] && [ ! -L plugins/{id} ] || exit 1
mv "$d" plugins/{id}
d=""
else
    cat >/dev/null
    [ -f plugins/{id}/manifest.json ] || exit 1
fi
if [ "{running}" = 1 ]; then
    wget -q -T 10 -O /dev/null --header "Content-Type: application/json" --post-data '{{"id":"{id}","action":"start"}}' http://127.0.0.1:8089/api/plugins/action
fi"#
            );
            run(session, &cmd, &archive)?;
        }
        let hash = crate::remote::identity::sha256_hex(mark.as_bytes());
        run(
            session,
            &format!(
                r#"cd /data/harmony && [ ! -e /tmp/ota_update.lock ] && [ "$(sha256sum ota_plugins_moved | cut -d' ' -f1)" = "{hash}" ] && rm ota_plugins_moved"#
            ),
            &[],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_only_rebuilds_the_named_program() {
        let mut t = tar::Builder::new(Vec::new());
        for path in [
            "plugins/big/manifest.json",
            "plugins/big/bin/run",
            "plugins/other/manifest.json",
            "plugin-data/big/pairing",
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(1);
            h.set_mode(0o755);
            t.append_data(&mut h, format!("data/harmony/{path}"), &b"x"[..])
                .unwrap();
        }
        let bytes = t.into_inner().unwrap();
        let saved = program(&bytes, "big").unwrap();
        let paths = tar::Archive::new(saved.as_slice())
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(paths, [Path::new("manifest.json"), Path::new("bin/run")]);
        for id in ["", "../big", "other;exit", "missing", "-a", "a b"] {
            assert!(program(&bytes, id).is_err());
        }
    }
}
