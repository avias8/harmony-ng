//! Desktop firmware selection. Resolve the moving stable branch once, then
//! use the immutable commit for the signed index, USB image and Hub updater.
use super::{download, manifest, Channel, Keys, Platform};
use crate::error::Error;
use std::time::Duration;

const REF: &str = "https://api.github.com/repos/avias8/harmony-ng/git/ref/heads/ota4-time64";
const RAW: &str = "https://raw.githubusercontent.com/avias8/harmony-ng";
const UI: &str = "bin/arm/remote_ui";

#[derive(Debug, Clone)]
pub struct Stable {
    url: String,
    version: String,
    files: std::collections::BTreeMap<String, manifest::Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Offline,
    Invalid,
}

fn fetch(url: &str, limit: u64) -> Result<Vec<u8>, Failure> {
    let agent = download::agent_with_limit(Some(Duration::from_secs(12)));
    download::fetch_small(&agent, url, limit).map_err(|e| match e {
        Error::Io(_) => Failure::Offline,
        _ => Failure::Invalid,
    })
}

impl Stable {
    pub fn latest() -> Result<Self, Failure> {
        let reference: serde_json::Value =
            serde_json::from_slice(&fetch(REF, 16384)?).map_err(|_| Failure::Invalid)?;
        let sha = reference["object"]["sha"]
            .as_str()
            .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or(Failure::Invalid)?;
        let url = format!("{RAW}/{sha}");
        let bytes = fetch(&format!("{url}/manifest.json"), manifest::MANIFEST_MAX)?;
        let sig = fetch(&format!("{url}/manifest.json.sig"), manifest::SIGNATURE_MAX)?;
        Self::verified(url, &bytes, &sig)
    }

    fn verified(url: String, bytes: &[u8], sig: &[u8]) -> Result<Self, Failure> {
        let index = manifest::Manifest::verify(bytes, sig, &Keys::project(), &Channel::Stable)
            .map_err(|_| Failure::Invalid)?;
        let json: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| Failure::Invalid)?;
        if index.platform != Platform::V4Time64
            || json["ota_installable"] != true
            || !index.version.starts_with("4.")
            || index.version.split('.').count() != 3
            || !index.version.split('.').all(|s| s.parse::<u32>().is_ok())
        {
            return Err(Failure::Invalid);
        }
        Ok(Self {
            url,
            version: index.version,
            files: index.files,
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn source(&self) -> &str {
        &self.url
    }
    pub fn digest(&self, name: &str) -> Option<&str> {
        self.files
            .get(name)
            .filter(|f| f.size > 0)
            .map(|f| f.sha256.as_str())
    }
    pub fn hub_ready(&self) -> bool {
        [
            "bin/mips/hub_daemon",
            "bin/mips/hub_rf",
            "hub_ota.tar.gz",
            "kernel6/harmony-hub-rootfs.sqfs",
            "kernel6/harmony-hub-flash.uImage",
        ]
        .iter()
        .all(|n| self.digest(n).is_some())
    }

    pub fn touchscreen(&self) -> Result<Touchscreen, Failure> {
        let entry = self
            .files
            .get(UI)
            .filter(|v| (64..=8 * 1024 * 1024).contains(&v.size))
            .ok_or(Failure::Invalid)?;
        let data = fetch(&format!("{}/{UI}", self.url), entry.size)?;
        if data.len() as u64 != entry.size
            || crate::remote::identity::sha256_hex(&data) != entry.sha256
        {
            return Err(Failure::Invalid);
        }
        let version = crate::remote::image_version(&data)
            .map_err(|_| Failure::Invalid)?
            .to_owned();
        if !version.starts_with("4.") {
            return Err(Failure::Invalid);
        }
        let dir = tempfile::tempdir().map_err(|_| Failure::Invalid)?;
        std::fs::write(dir.path().join("remote_ui"), data).map_err(|_| Failure::Invalid)?;
        Ok(Touchscreen {
            dir,
            version,
            digest: entry.sha256.clone(),
        })
    }
}

#[derive(Debug)]
pub struct Touchscreen {
    dir: tempfile::TempDir,
    version: String,
    digest: String,
}
impl Touchscreen {
    pub fn version(&self) -> &str {
        &self.version
    }
    pub(crate) fn checked_path(&self) -> Result<std::path::PathBuf, &'static str> {
        let path = self.dir.path().join("remote_ui");
        let data = std::fs::read(&path).map_err(|_| "bundle")?;
        if crate::remote::identity::sha256_hex(&data) != self.digest {
            return Err("bundle");
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_unsigned_index_is_never_an_offline_result() {
        assert_eq!(
            Stable::verified(String::new(), b"{}", b"bad").unwrap_err(),
            Failure::Invalid
        );
    }
    #[test]
    #[ignore = "live avias8 stable feed, no device access"]
    fn live_stable() {
        let release = Stable::latest().unwrap();
        assert!(release.hub_ready());
        let image = release.touchscreen().unwrap();
        println!("touchscreen {}", image.version());
        let work = tempfile::tempdir().unwrap();
        let source = super::super::Source::Folder {
            url: release.source().to_owned(),
            platform: Platform::V4Time64,
        };
        super::super::Verifier::new(Keys::project(), Channel::Stable)
            .download(&source, work.path())
            .unwrap();
        println!("verified {} entries", release.files.len());
        println!("verified {} at {}", release.version(), release.source());
        let path = image.checked_path().unwrap();
        std::fs::write(path, b"wrong").unwrap();
        assert!(image.checked_path().is_err());
    }
}
