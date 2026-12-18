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
    manifest: Vec<u8>,
    signature: Vec<u8>,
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
        Self::at(sha)
    }

    fn at(sha: &str) -> Result<Self, Failure> {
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
            manifest: bytes.to_vec(),
            signature: sig.to_vec(),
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

    /// Only the payloads requested by the signed Hub updater. No moving references
    /// and no partial payload is returned on failure.
    pub fn hub_files(&self, packages: bool) -> Result<HubFiles, Failure> {
        let mut files = std::collections::BTreeMap::from([
            ("manifest.json", self.manifest.clone()),
            ("manifest.json.sig", self.signature.clone()),
            ("VERSION", format!("{}\n", self.version).into_bytes()),
        ]);
        for name in [
            ROOT,
            KERNEL,
            OTA,
            "kernel6/kbuild-id",
            "kernel6/pkg/usb-storage.tar.gz",
            "kernel6/pkg/usb-wifi.tar.gz",
        ] {
            if !packages && name.starts_with("kernel6/pkg/") {
                continue;
            }
            let entry = self
                .files
                .get(name)
                .filter(|e| (1..=8 * 1024 * 1024).contains(&e.size))
                .ok_or(Failure::Invalid)?;
            let bytes = fetch(&format!("{}/{name}", self.url), entry.size)?;
            if bytes.len() as u64 != entry.size
                || crate::remote::identity::sha256_hex(&bytes) != entry.sha256
            {
                return Err(Failure::Invalid);
            }
            files.insert(name, bytes);
        }
        Ok(files)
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

pub type HubFiles = std::collections::BTreeMap<&'static str, Vec<u8>>;
const ROOT: &str = "kernel6/harmony-hub-rootfs.sqfs";
const KERNEL: &str = "kernel6/harmony-hub-flash.uImage";
const OTA: &str = "hub_ota.tar.gz";
pub const PRO_VERSION: &str = "4.1.2";
const PRO_COMMIT: &str = "955e70d3bbb22e9c91818ad5db1f03565b699257";

/// Stock Pro has only a 5 MiB overlay. Use the compact signed system and its
/// matching time64 programs together. Cache verified bytes, never a writable
/// folder, across review, switch, reboot and deploy. Failed fetches can retry.
pub fn pro_install(base: &std::path::Path) -> Result<tempfile::TempDir, String> {
    static PAYLOAD: std::sync::OnceLock<HubFiles> = std::sync::OnceLock::new();
    if PAYLOAD.get().is_none() {
        let release = Stable::at(PRO_COMMIT).map_err(|e| format!("Pro 2400 manifest: {e:?}"))?;
        if release.version() != PRO_VERSION || !release.hub_ready() {
            return Err("Unexpected Pro 2400 release".into());
        }
        let files = release
            .hub_files(false)
            .map_err(|e| format!("Pro 2400 download: {e:?}"))?;
        let _ = PAYLOAD.set(files);
    }
    let files = PAYLOAD.get().unwrap();
    let dir = prepare_pro(base, files).map_err(|e| e.to_string())?;
    crate::hub::preflight::validate_files(dir.path())?;
    let p = crate::hub::deploy::Payload::in_folder(dir.path());
    if p.version().as_deref() != Some(PRO_VERSION) || p.platform() != "v4-time64" {
        return Err("Wrong Pro 2400 program version or platform".into());
    }
    Ok(dir)
}

fn prepare_pro(base: &std::path::Path, files: &HubFiles) -> std::io::Result<tempfile::TempDir> {
    use std::{
        fs,
        io::{Error, Read},
    };
    let dir = tempfile::tempdir()?;
    let put = |name: &str, bytes: &[u8]| {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut f = fs::File::create_new(path)?;
        std::io::Write::write_all(&mut f, bytes)
    };
    for name in [ROOT, KERNEL, "kernel6/kbuild-id"] {
        put(name, &files[name])?;
    }
    // Keep the separately pinned stock-compatible static tools and rescue scripts.
    for name in [
        "kernel6/static/hub_util",
        "tools/bin/busybox",
        "tools/bin/dropbearmulti_mips",
        "kernel6/rc.sh",
        "kernel6/modprobe.sh",
        "kernel6/usb_gadget.sh",
        "kernel6/udhcpc.sh",
    ] {
        put(name, &fs::read(base.join(name))?)?;
    }
    let stream = flate2::read::GzDecoder::new(&files[OTA][..]).take(32 * 1024 * 1024);
    for entry in tar::Archive::new(stream).entries()? {
        let mut file = entry?;
        let path = file.path()?.into_owned();
        let name = path
            .to_str()
            .ok_or_else(|| Error::other("Invalid archive name"))?;
        if name == "bin/hub_sntp" && file.header().entry_type().is_symlink() {
            continue;
        }
        if !file.header().entry_type().is_file()
            || name.contains(['\\', ':'])
            || !path
                .components()
                .all(|v| matches!(v, std::path::Component::Normal(_)))
            || !(name == "VERSION"
                || ["bin/", "scripts/", "lib/", "config/", "www/"]
                    .iter()
                    .any(|p| name.starts_with(p)))
        {
            return Err(Error::other("Unexpected Pro 2400 archive entry"));
        }
        let dest = match name {
            "scripts/platform" => "bin/platform",
            "lib/libbearssl.so.0" => "bin/libbearssl.so.0",
            _ => name,
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        put(dest, &bytes)?;
    }
    Ok(dir)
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
        let usb = release.hub_files(true).unwrap();
        assert_eq!(usb.len(), 9);
        if let Some(folder) = std::env::var_os("HNG_PRO_TEST_BASE") {
            let compact = pro_install(std::path::Path::new(&folder)).unwrap();
            let images = crate::hub::system::Files::in_folder(compact.path())
                .load()
                .unwrap();
            assert_eq!(images.rootfs.len(), 2_781_184);
            println!("Verified compact Pro installer and USB package");
        }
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
