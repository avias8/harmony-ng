//! Logitech stock firmware query, `.hfw2` bundle parser, and USB HID flasher.
//!
//! Pure-Rust port of `tools/harmony_firmware.py`:
//! - Known latest official firmware versions per hardware skin (`KNOWN_LATEST_FIRMWARE`).
//! - Logitech Software Update Service (SUS) queries and verified HTTPS `.hfw2` downloads.
//! - `.hfw2` ZIP + `Description.xml` parsing and intended-skin safety checks.
//! - USB HID flashing (`reset_filesystem` -> `open/write/verify_checksum/close` -> `finalize_reset`).

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::read::DeflateDecoder;
use md5::{Digest as _, Md5};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::hub::status::{self, System};
use crate::output::Output;
use crate::usb::client::{ChecksumRequest, Client, Transport, WriteOptions};
use crate::usb::device::{self, Model};
use crate::usb::UsbError;

/// Logitech Software Update Service (SUS) base URL.
pub const SUS_BASE_URL: &str =
    "https://sus.dhg.myharmony.com/softwareupdatesplatform/softwareupdates/";

/// Public Logitech SUS client key (same key used by MyHarmony and `tools/harmony_firmware.py`).
pub const SUS_API_KEY: &str = "UV6nr6k8ZqlLYksPWMOlv5qwNU2lo1j8Q57WgwE5";

pub const DEFAULT_HUB_SKIN: u32 = 97;
pub const DEFAULT_PRO_HUB_SKIN: u32 = 115;
pub const DEFAULT_ELITE_SKIN: u32 = 111;

/// Skins of touchscreen remotes that share the 4.15.330 remote bundle.
pub const REMOTE_SKINS: &[u32] = &[99, 100, 102, 105, 108, 111, 112, 116];

/// Fallback order when querying SUS for touchscreen remote firmware.
pub const REMOTE_FALLBACK_SKINS: &[u32] = &[111, 112, 102, 105, 99];

/// Known hardware skin name, matching `SKIN_NAMES` in `tools/harmony_firmware.py`.
pub fn skin_name(skin_id: u32) -> Option<&'static str> {
    match skin_id {
        97 => Some("Harmony Hub"),
        99 | 111 => Some("Harmony Elite / Touch / Ultimate Remote"),
        100 => Some("Harmony Ultimate Remote (2013)"),
        102 => Some("Harmony Ultimate Remote"),
        105 => Some("Harmony Ultimate Home Remote"),
        106 => Some("Harmony Hub (Creemore)"),
        108 => Some("Harmony Smart Keyboard Remote"),
        112 => Some("Harmony 950 Remote"),
        115 => Some("Harmony Pro Hub (2400)"),
        116 => Some("Harmony Pro Remote (2400)"),
        _ => None,
    }
}

/// Newest official firmware Logitech published for `skin_id`, when known.
pub fn known_newest_firmware(skin_id: u32) -> Option<&'static str> {
    match skin_id {
        97 | 106 => Some("4.15.600"),
        115 => Some("10.0.230"),
        116 => Some("10.0.215"),
        99 | 100 | 102 | 105 | 108 | 111 | 112 => Some("4.15.330"),
        _ => None,
    }
}

/// Returns the known latest version if `version` already matches it for `skin_id`.
pub fn known_latest_firmware(skin_id: Option<u32>, version: Option<&str>) -> Option<&'static str> {
    let latest = known_newest_firmware(skin_id?)?;
    if version.is_some_and(|v| v.trim() == latest) {
        Some(latest)
    } else {
        None
    }
}

/// Parses a skin ID reported in `/sys/sysinfo` (`"0x6A"` or `"106"`).
pub fn parse_skin_id(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u32>().ok()
    }
}

/// Default SUS skin ID for a USB Hub model.
pub fn default_hub_skin(model: Model) -> u32 {
    match model {
        Model::HubPro => DEFAULT_PRO_HUB_SKIN,
        Model::Hub => DEFAULT_HUB_SKIN,
    }
}

#[derive(Debug, Error)]
pub enum StockFwError {
    #[error("HTTPS request failed: {0}")]
    Http(String),
    #[error("Logitech update service answered HTTP {status}")]
    HttpStatus { status: u16 },
    #[error("invalid response from Logitech update service: {0}")]
    BadSusJson(String),
    #[error("invalid .hfw2 firmware bundle: {0}")]
    InvalidBundle(String),
    #[error("refusing to flash {}: {reason}", bundle.display())]
    SkinMismatch { bundle: PathBuf, reason: String },
    #[error("checksum verification failed for {image}: {detail}; device was not reset")]
    ChecksumFailed { image: String, detail: String },
    #[error(transparent)]
    Usb(#[from] UsbError),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Response from an HTTP GET call.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub content_length: Option<u64>,
    pub body: Vec<u8>,
}

/// Minimal HTTPS client interface so SUS queries and downloads are testable offline.
pub trait HttpClient {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<HttpResponse, StockFwError>;

    fn download_to(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
        writer: &mut dyn Write,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<u64, StockFwError>;
}

/// Default verified HTTPS client backed by `ureq` + `rustls` (`ring` + `webpki-roots`).
pub struct DefaultHttpClient {
    agent: ureq::Agent,
}

impl DefaultHttpClient {
    pub fn new() -> Self {
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ureq::config::Config::builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::Rustls)
                    .unversioned_rustls_crypto_provider(provider)
                    .root_certs(ureq::tls::RootCerts::WebPki)
                    .build(),
            )
            .http_status_as_error(false)
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
        }
    }
}

impl Default for DefaultHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for DefaultHttpClient {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<HttpResponse, StockFwError> {
        let mut req = self.agent.get(url);
        for &(k, v) in headers {
            req = req.header(k, v);
        }
        let mut resp = req
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()
            .map_err(|e| StockFwError::Http(e.to_string()))?;
        let status = resp.status().as_u16();
        let content_length = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let body = resp
            .body_mut()
            .read_to_vec()
            .map_err(|e| StockFwError::Http(e.to_string()))?;
        Ok(HttpResponse {
            status,
            content_length,
            body,
        })
    }

    fn download_to(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
        writer: &mut dyn Write,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<u64, StockFwError> {
        let mut req = self.agent.get(url);
        for &(k, v) in headers {
            req = req.header(k, v);
        }
        let mut resp = req
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()
            .map_err(|e| StockFwError::Http(e.to_string()))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(StockFwError::HttpStatus { status });
        }
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let mut reader = resp.body_mut().as_reader();
        let mut buf = [0u8; 65536];
        let mut downloaded = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| StockFwError::Http(e.to_string()))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| StockFwError::Http(e.to_string()))?;
            downloaded += n as u64;
            progress(downloaded, total);
        }
        Ok(downloaded)
    }
}

/// Official firmware metadata returned by Logitech SUS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmwareRelease {
    pub skin: u32,
    pub id: String,
    pub uri: String,
}

impl Output for FirmwareRelease {
    fn render_text(&self) -> String {
        let label = skin_name(self.skin).unwrap_or("Harmony device");
        format!(
            "Skin {} ({label}): firmware {} ({})",
            self.skin, self.id, self.uri
        )
    }
}

#[derive(Deserialize)]
struct SusEnvelope {
    #[serde(rename = "GetLatestImageUpdateResult")]
    result: Option<SusResult>,
}

#[derive(Deserialize)]
struct SusResult {
    #[serde(rename = "Id")]
    id: Option<String>,
    #[serde(rename = "URI")]
    uri: Option<String>,
}

/// Queries Logitech SUS for the latest official firmware for `skin_id`.
/// Returns `Ok(None)` on HTTP 204/404 or an empty reply.
pub fn query_latest_firmware(
    http: &dyn HttpClient,
    skin_id: u32,
) -> Result<Option<FirmwareRelease>, StockFwError> {
    let url = format!(
        "{SUS_BASE_URL}product/{skin_id}/unit/0/image/latest?trigger=usb&channel=production"
    );
    let headers = [
        ("User-Agent", "Mozilla/5.0 (Windows NT 10.0; WOW64)"),
        ("Logitech-SUS-Key", SUS_API_KEY),
    ];
    let resp = http.get(&url, &headers, Duration::from_secs(10))?;
    if resp.status == 404 || resp.status == 204 {
        return Ok(None);
    }
    if !(200..300).contains(&resp.status) {
        return Err(StockFwError::HttpStatus {
            status: resp.status,
        });
    }
    if resp.body.iter().all(u8::is_ascii_whitespace) {
        return Ok(None);
    }
    let env: SusEnvelope =
        serde_json::from_slice(&resp.body).map_err(|e| StockFwError::BadSusJson(e.to_string()))?;
    let Some(res) = env.result else {
        return Ok(None);
    };
    let (Some(id), Some(uri)) = (res.id, res.uri) else {
        return Ok(None);
    };
    if id.trim().is_empty() || uri.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(FirmwareRelease {
        skin: skin_id,
        id: id.trim().to_owned(),
        uri: uri.trim().to_owned(),
    }))
}

/// Queries SUS for a Hub skin, falling back to `default_skin` when the specific skin returns none.
pub fn latest_firmware_for_hub(
    http: &dyn HttpClient,
    skin_id: u32,
    default_skin: u32,
) -> Result<Option<FirmwareRelease>, StockFwError> {
    if let Some(found) = query_latest_firmware(http, skin_id)? {
        return Ok(Some(found));
    }
    if skin_id == default_skin {
        return Ok(None);
    }
    query_latest_firmware(http, default_skin)
}

/// Queries SUS for the latest touchscreen remote firmware across `REMOTE_FALLBACK_SKINS`.
pub fn query_latest_remote_firmware(
    http: &dyn HttpClient,
) -> Result<Option<FirmwareRelease>, StockFwError> {
    let mut last_err = None;
    for &skin in REMOTE_FALLBACK_SKINS {
        match query_latest_firmware(http, skin) {
            Ok(Some(found)) => return Ok(Some(found)),
            Ok(None) => {}
            Err(err) => last_err = Some(err),
        }
    }
    if let Some(err) = last_err {
        Err(err)
    } else {
        Ok(None)
    }
}

/// Downloads a firmware bundle atomically via `<dest>.part` -> `<dest>`.
pub fn download_bundle(
    http: &dyn HttpClient,
    url: &str,
    dest: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<u64, StockFwError> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|source| StockFwError::Io {
            path: parent.to_owned(),
            source,
        })?;
    }
    let mut part_name = dest.as_os_str().to_os_string();
    part_name.push(".part");
    let part = PathBuf::from(part_name);
    let result = (|| {
        let mut file = fs::File::create(&part).map_err(|source| StockFwError::Io {
            path: part.clone(),
            source,
        })?;
        let bytes = http.download_to(
            url,
            &[("User-Agent", "Mozilla/5.0")],
            Duration::from_secs(120),
            &mut file,
            progress,
        )?;
        file.flush().map_err(|source| StockFwError::Io {
            path: part.clone(),
            source,
        })?;
        Ok(bytes)
    })();
    match result {
        Ok(bytes) => {
            if dest.is_file() {
                let _ = fs::remove_file(dest);
            }
            fs::rename(&part, dest).map_err(|source| StockFwError::Io {
                path: dest.to_owned(),
                source,
            })?;
            Ok(bytes)
        }
        Err(err) => {
            let _ = fs::remove_file(&part);
            Err(err)
        }
    }
}

/// One staged firmware image inside a `.hfw2` bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareImage {
    pub name: String,
    pub remote_path: String,
    pub operation_type: String,
    pub size: usize,
    pub checksum_type: String,
    pub checksum_expected: String,
    pub checksum_length: u32,
    pub checksum_offset: u32,
    pub checksum_seed: u16,
    pub data: Vec<u8>,
}

/// One entry in `<ORDER>` of `Description.xml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OrderElement {
    pub name: String,
    pub reset: bool,
}

/// Parsed `.hfw2` firmware bundle.
#[derive(Debug, Clone)]
pub struct FirmwareBundle {
    pub path: PathBuf,
    pub intended_skins: Vec<u32>,
    pub images: Vec<FirmwareImage>,
    pub order_elements: Vec<OrderElement>,
}

impl FirmwareBundle {
    pub fn needs_reset(&self) -> bool {
        self.order_elements.iter().any(|e| e.reset)
    }
}

/// Parses a `.hfw2` file from disk.
pub fn parse_hfw2_file(path: &Path) -> Result<FirmwareBundle, StockFwError> {
    let bytes = fs::read(path).map_err(|source| StockFwError::Io {
        path: path.to_owned(),
        source,
    })?;
    parse_hfw2_bytes(path, &bytes)
}

/// Parses a `.hfw2` ZIP archive from memory.
pub fn parse_hfw2_bytes(path: &Path, bytes: &[u8]) -> Result<FirmwareBundle, StockFwError> {
    let entries = read_zip_entries(bytes)?;
    let desc_bytes = entries.get("Description.xml").ok_or_else(|| {
        StockFwError::InvalidBundle(format!(
            "Description.xml missing in {}",
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string())
        ))
    })?;
    let xml = std::str::from_utf8(desc_bytes)
        .map_err(|e| StockFwError::InvalidBundle(format!("Description.xml is not UTF-8: {e}")))?;

    let intended_skins = parse_intended_skins(xml);
    let file_nodes = parse_file_nodes(xml);
    let order_elements = parse_order_elements(xml);

    let mut images = Vec::new();
    for elem in &order_elements {
        let Some(node) = file_nodes.get(&elem.name) else {
            continue;
        };
        let data = entries.get(&elem.name).ok_or_else(|| {
            StockFwError::InvalidBundle(format!(
                "image {} listed in Description.xml is missing from archive",
                elem.name
            ))
        })?;
        let (cs_type, cs_expected, cs_len, cs_off, cs_seed) = match &node.checksum {
            Some(cs) => (
                cs.cs_type.clone(),
                cs.expected.clone(),
                cs.length.unwrap_or(data.len() as u32),
                cs.offset.unwrap_or(0),
                cs.seed.unwrap_or(0),
            ),
            None => ("MD5".to_owned(), md5_hex(data), data.len() as u32, 0, 0),
        };
        images.push(FirmwareImage {
            name: elem.name.clone(),
            remote_path: node.remote_path.clone(),
            operation_type: node.operation_type.clone(),
            size: data.len(),
            checksum_type: cs_type,
            checksum_expected: cs_expected,
            checksum_length: cs_len,
            checksum_offset: cs_off,
            checksum_seed: cs_seed,
            data: data.clone(),
        });
    }

    Ok(FirmwareBundle {
        path: path.to_owned(),
        intended_skins,
        images,
        order_elements,
    })
}

/// Returns a reason why `bundle` does not match `device_skin`, or `None` when it matches.
pub fn bundle_skin_mismatch(bundle: &FirmwareBundle, device_skin: Option<u32>) -> Option<String> {
    let Some(skin) = device_skin else {
        return Some("the device did not report its skin".to_owned());
    };
    if bundle.intended_skins.is_empty() {
        return Some("the bundle lists no intended skins".to_owned());
    }
    if !bundle.intended_skins.contains(&skin) {
        let name = skin_name(skin).unwrap_or("unknown model");
        return Some(format!(
            "device skin {skin} ({name}) is not in the bundle's intended skins {:?}",
            bundle.intended_skins
        ));
    }
    None
}

/// True when `fallback_skin` is an explicitly allowed remote fallback bundle.
pub fn fallback_bundle_allowed(
    bundle: &FirmwareBundle,
    device_skin: Option<u32>,
    fallback_skin: Option<u32>,
) -> bool {
    match (device_skin, fallback_skin) {
        (Some(dev), Some(fb)) => {
            REMOTE_SKINS.contains(&dev)
                && REMOTE_SKINS.contains(&fb)
                && bundle.intended_skins.contains(&fb)
        }
        _ => false,
    }
}

/// Options for USB HID firmware flashing.
#[derive(Debug, Clone, Default)]
pub struct FlashOptions {
    pub dry_run: bool,
    pub force: bool,
    pub fallback_skin: Option<u32>,
}

/// Progress updates during USB HID firmware flashing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashStage {
    ResettingFs,
    Writing {
        image: String,
        sent: usize,
        total: usize,
    },
    VerifyingChecksum {
        image: String,
    },
    FinalizingReset,
}

/// Result of a firmware flash operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flashed {
    pub model: Model,
    pub device_skin: Option<u32>,
    pub images_written: Vec<String>,
    pub dry_run: bool,
    pub reset_triggered: bool,
}

impl Output for Flashed {
    fn render_text(&self) -> String {
        if self.dry_run {
            format!(
                "Dry-run validated {} ({} image(s) for {}). Nothing was written.",
                self.model.name(),
                self.images_written.len(),
                self.device_skin
                    .map(|s| format!("skin {s}"))
                    .unwrap_or_else(|| "unknown skin".to_owned())
            )
        } else if self.reset_triggered {
            format!(
                "Flashed {} image(s) to {} and triggered bootloader update. Keep USB connected until it restarts.",
                self.images_written.len(),
                self.model.name()
            )
        } else {
            format!(
                "Flashed {} image(s) to {}.",
                self.images_written.len(),
                self.model.name()
            )
        }
    }
}

/// Opens the first Hub on USB and flashes `bundle` to it.
pub fn flash_hub_over_usb(
    bundle: &FirmwareBundle,
    options: &FlashOptions,
    progress: &mut dyn FnMut(FlashStage),
) -> Result<Flashed, StockFwError> {
    let opened = device::open_hub()?;
    flash_client(
        opened.model,
        &mut Client::new(opened.transport),
        bundle,
        options,
        progress,
    )
}

/// Flashes `bundle` through an open HID [`Client`].
pub fn flash_client<T: Transport>(
    model: Model,
    client: &mut Client<T>,
    bundle: &FirmwareBundle,
    options: &FlashOptions,
    progress: &mut dyn FnMut(FlashStage),
) -> Result<Flashed, StockFwError> {
    let before = status::read(model, client)?;
    let device_skin = match before.system {
        System::Stock { skin, .. } => skin,
        _ => None,
    };
    let mut mismatch = bundle_skin_mismatch(bundle, device_skin);
    if mismatch.is_some() && fallback_bundle_allowed(bundle, device_skin, options.fallback_skin) {
        mismatch = None;
    }
    if let Some(reason) = mismatch {
        if !options.force {
            return Err(StockFwError::SkinMismatch {
                bundle: bundle.path.clone(),
                reason,
            });
        }
    }

    if options.dry_run {
        return Ok(Flashed {
            model,
            device_skin,
            images_written: bundle.images.iter().map(|i| i.name.clone()).collect(),
            dry_run: true,
            reset_triggered: false,
        });
    }

    progress(FlashStage::ResettingFs);
    let _ = client.reset_filesystem();

    let mut written = Vec::with_capacity(bundle.images.len());
    for img in &bundle.images {
        let name = img.name.clone();
        let req = ChecksumRequest {
            checksum_type: &img.checksum_type,
            expected: &img.checksum_expected,
            length: img.checksum_length,
            offset: img.checksum_offset,
            seed: img.checksum_seed,
        };
        let status = client.write_and_verify_firmware(
            &img.remote_path,
            &img.data,
            WriteOptions::default(),
            &req,
            &mut |sent, total| {
                progress(FlashStage::Writing {
                    image: name.clone(),
                    sent,
                    total,
                });
            },
        )?;
        progress(FlashStage::VerifyingChecksum {
            image: img.name.clone(),
        });
        if !status.accepted() {
            return Err(StockFwError::ChecksumFailed {
                image: img.name.clone(),
                detail: format!("{status:?}"),
            });
        }
        written.push(img.name.clone());
    }

    let reset_triggered = bundle.needs_reset();
    if reset_triggered {
        progress(FlashStage::FinalizingReset);
        client.finalize_reset()?;
    }

    Ok(Flashed {
        model,
        device_skin,
        images_written: written,
        dry_run: false,
        reset_triggered,
    })
}

/// Waits for a Hub to re-enumerate on USB after a firmware flash reboot.
pub fn wait_for_hub_reenumeration(
    initial_delay: Duration,
    timeout: Duration,
) -> Result<device::Opened, UsbError> {
    if !initial_delay.is_zero() {
        std::thread::sleep(initial_delay);
    }
    let deadline = Instant::now() + timeout;
    loop {
        match device::open_hub() {
            Ok(opened) => return Ok(opened),
            Err(err) if Instant::now() >= deadline => return Err(err),
            Err(_) => std::thread::sleep(Duration::from_secs(2)),
        }
    }
}

fn md5_hex(data: &[u8]) -> String {
    Md5::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ============================================================================
// Minimal pure-Rust ZIP reader (Stored + Deflate)
// ============================================================================

fn read_zip_entries(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, StockFwError> {
    const EOCD_SIG: [u8; 4] = [0x50, 0x4B, 0x05, 0x06];
    const CD_SIG: [u8; 4] = [0x50, 0x4B, 0x01, 0x02];
    const LFH_SIG: [u8; 4] = [0x50, 0x4B, 0x03, 0x04];

    if bytes.len() < 22 {
        return Err(StockFwError::InvalidBundle(
            "file is too small to be a ZIP".into(),
        ));
    }
    let search_start = bytes.len().saturating_sub(22 + 65535);
    let eocd_pos = bytes[search_start..]
        .windows(4)
        .rposition(|w| w == EOCD_SIG)
        .map(|i| search_start + i)
        .ok_or_else(|| {
            StockFwError::InvalidBundle("ZIP end-of-central-directory not found".into())
        })?;

    let entry_count = u16::from_le_bytes([bytes[eocd_pos + 10], bytes[eocd_pos + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        bytes[eocd_pos + 12],
        bytes[eocd_pos + 13],
        bytes[eocd_pos + 14],
        bytes[eocd_pos + 15],
    ]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd_pos + 16],
        bytes[eocd_pos + 17],
        bytes[eocd_pos + 18],
        bytes[eocd_pos + 19],
    ]) as usize;

    if cd_offset.saturating_add(cd_size) > bytes.len() {
        return Err(StockFwError::InvalidBundle(
            "ZIP central directory out of bounds".into(),
        ));
    }

    let mut entries = HashMap::with_capacity(entry_count);
    let mut pos = cd_offset;
    for _ in 0..entry_count {
        if pos + 46 > bytes.len() || bytes[pos..pos + 4] != CD_SIG {
            return Err(StockFwError::InvalidBundle(
                "corrupt ZIP central directory header".into(),
            ));
        }
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let comp_size = u32::from_le_bytes([
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let local_offset = u32::from_le_bytes([
            bytes[pos + 42],
            bytes[pos + 43],
            bytes[pos + 44],
            bytes[pos + 45],
        ]) as usize;

        let name_end = pos + 46 + name_len;
        if name_end + extra_len + comment_len > bytes.len() {
            return Err(StockFwError::InvalidBundle(
                "truncated ZIP central directory entry".into(),
            ));
        }
        let name = String::from_utf8_lossy(&bytes[pos + 46..name_end]).into_owned();
        pos = name_end + extra_len + comment_len;

        if local_offset + 30 > bytes.len() || bytes[local_offset..local_offset + 4] != LFH_SIG {
            return Err(StockFwError::InvalidBundle(format!(
                "corrupt ZIP local header for {name}"
            )));
        }
        let lfh_name_len =
            u16::from_le_bytes([bytes[local_offset + 26], bytes[local_offset + 27]]) as usize;
        let lfh_extra_len =
            u16::from_le_bytes([bytes[local_offset + 28], bytes[local_offset + 29]]) as usize;
        let data_start = local_offset + 30 + lfh_name_len + lfh_extra_len;
        let data_end = data_start.saturating_add(comp_size);
        if data_end > bytes.len() {
            return Err(StockFwError::InvalidBundle(format!(
                "truncated ZIP entry data for {name}"
            )));
        }
        let raw = &bytes[data_start..data_end];
        let unpacked = match method {
            0 => raw.to_vec(),
            8 => {
                let mut decoder = DeflateDecoder::new(raw);
                let mut out = Vec::new();
                decoder.read_to_end(&mut out).map_err(|e| {
                    StockFwError::InvalidBundle(format!("failed to inflate {name}: {e}"))
                })?;
                out
            }
            other => {
                return Err(StockFwError::InvalidBundle(format!(
                    "unsupported ZIP compression method {other} for {name}"
                )));
            }
        };
        entries.insert(name, unpacked);
    }
    Ok(entries)
}

// ============================================================================
// Description.xml parser
// ============================================================================

struct ParsedChecksum {
    cs_type: String,
    expected: String,
    length: Option<u32>,
    offset: Option<u32>,
    seed: Option<u16>,
}

struct ParsedFileNode {
    remote_path: String,
    operation_type: String,
    checksum: Option<ParsedChecksum>,
}

fn parse_intended_skins(xml: &str) -> Vec<u32> {
    let Some(section) = extract_tag_body(xml, "INTENDED") else {
        return Vec::new();
    };
    let mut skins = Vec::new();
    let mut rest = section;
    while let Some(open) = rest.find("<SKIN") {
        let after_open = &rest[open + 5..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let body_start = &after_open[gt + 1..];
        let Some(close) = body_start.find("</SKIN>") else {
            break;
        };
        if let Ok(skin) = body_start[..close].trim().parse::<u32>() {
            skins.push(skin);
        }
        rest = &body_start[close + 7..];
    }
    skins
}

fn parse_file_nodes(xml: &str) -> HashMap<String, ParsedFileNode> {
    let mut out = HashMap::new();
    let Some(section) = extract_tag_body(xml, "FILES") else {
        return out;
    };
    let mut rest = section;
    while let Some(open) = rest.find("<FILE") {
        let after = &rest[open + 5..];
        if !after.starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/') {
            rest = after;
            continue;
        }
        let Some(gt) = after.find('>') else {
            break;
        };
        let tag_inner = &after[..gt];
        let self_closing = tag_inner.trim_end().ends_with('/');
        let attrs = parse_xml_attrs(tag_inner.trim_end_matches('/'));
        let (body, next_rest) = if self_closing {
            ("", &after[gt + 1..])
        } else if let Some(close) = after[gt + 1..].find("</FILE>") {
            let body = &after[gt + 1..gt + 1 + close];
            (body, &after[gt + 1 + close + 7..])
        } else {
            ("", &after[gt + 1..])
        };
        if let Some(name) = attrs
            .get("NAME")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            let remote_path = attrs
                .get("PATH")
                .map(|s| s.trim().to_owned())
                .unwrap_or_default();
            let operation_type = attrs
                .get("OPERATIONTYPE")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "firmwareupgrade".to_owned());
            let checksum = parse_checksum_tag(body);
            out.insert(
                name.to_owned(),
                ParsedFileNode {
                    remote_path,
                    operation_type,
                    checksum,
                },
            );
        }
        rest = next_rest;
    }
    out
}

fn parse_checksum_tag(body: &str) -> Option<ParsedChecksum> {
    let open = body.find("<CHECKSUM")?;
    let after = &body[open + 9..];
    let gt = after.find('>')?;
    let attrs = parse_xml_attrs(after[..gt].trim_end_matches('/'));
    Some(ParsedChecksum {
        cs_type: attrs
            .get("TYPE")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "MD5".to_owned()),
        expected: attrs
            .get("EXPECTEDVALUE")
            .map(|s| s.trim().to_owned())
            .unwrap_or_default(),
        length: attrs.get("LENGTH").and_then(|s| s.trim().parse().ok()),
        offset: attrs.get("OFFSET").and_then(|s| s.trim().parse().ok()),
        seed: attrs.get("SEED").and_then(|s| s.trim().parse().ok()),
    })
}

fn parse_order_elements(xml: &str) -> Vec<OrderElement> {
    let mut out = Vec::new();
    let Some(section) = extract_tag_body(xml, "ORDER") else {
        return out;
    };
    let mut rest = section;
    while let Some(open) = rest.find("<ORDER_ELEMENT") {
        let after = &rest[open + 14..];
        let Some(gt) = after.find('>') else {
            break;
        };
        let attrs = parse_xml_attrs(after[..gt].trim_end_matches('/'));
        let name = attrs
            .get("NAME")
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        let reset = attrs
            .get("RESET")
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("true"));
        out.push(OrderElement { name, reset });
        rest = &after[gt + 1..];
    }
    out
}

fn extract_tag_body<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let open = xml.find(&open_pat)?;
    let after = &xml[open + open_pat.len()..];
    let gt = after.find('>')?;
    let body = &after[gt + 1..];
    let close = body.find(&close_pat)?;
    Some(&body[..close])
}

fn parse_xml_attrs(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = &text[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        let val = &text[val_start..i];
        if i < bytes.len() {
            i += 1;
        }
        if !key.is_empty() {
            map.insert(key.to_owned(), val.to_owned());
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usb::client::fake::FakeHub;
    use crate::usb::client::Timeouts;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;

    /// Builds a valid ZIP archive in memory (method 0 stored or method 8 deflate).
    fn build_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, data, deflate) in entries {
            let local_offset = out.len() as u32;
            let (method, payload) = if deflate {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).unwrap();
                (8u16, enc.finish().unwrap())
            } else {
                (0u16, data.to_vec())
            };
            let name_bytes = name.as_bytes();
            // Local file header
            out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes()); // crc unused by our reader
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&payload);

            // Central directory entry
            cd.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&method.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u32.to_le_bytes());
            cd.extend_from_slice(&local_offset.to_le_bytes());
            cd.extend_from_slice(name_bytes);
        }
        let cd_offset = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);
        // EOCD
        out.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    struct FakeHttp(HashMap<String, HttpResponse>);

    impl HttpClient for FakeHttp {
        fn get(
            &self,
            url: &str,
            _headers: &[(&str, &str)],
            _timeout: Duration,
        ) -> Result<HttpResponse, StockFwError> {
            self.0
                .get(url)
                .cloned()
                .ok_or_else(|| StockFwError::Http(format!("no mock for {url}")))
        }

        fn download_to(
            &self,
            url: &str,
            headers: &[(&str, &str)],
            timeout: Duration,
            writer: &mut dyn Write,
            progress: &mut dyn FnMut(u64, Option<u64>),
        ) -> Result<u64, StockFwError> {
            let resp = self.get(url, headers, timeout)?;
            writer.write_all(&resp.body).unwrap();
            let len = resp.body.len() as u64;
            progress(len, Some(len));
            Ok(len)
        }
    }

    fn sample_hfw2() -> Vec<u8> {
        let image_data = b"harmony-firmware-payload-bytes-0123456789";
        let expected_md5 = md5_hex(image_data);
        let desc = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<FIRMWARE>
  <INTENDED>
    <SKIN>97</SKIN>
    <SKIN>106</SKIN>
  </INTENDED>
  <FILES>
    <FILE NAME="hub.bin" PATH="/firmware/hub.bin" OPERATIONTYPE="firmwareupgrade">
      <CHECKSUM TYPE="MD5" EXPECTEDVALUE="{expected_md5}" LENGTH="{}" OFFSET="0" SEED="0"/>
    </FILE>
  </FILES>
  <ORDER>
    <ORDER_ELEMENT NAME="hub.bin" RESET="true"/>
  </ORDER>
</FIRMWARE>"#,
            image_data.len()
        );
        build_zip(&[
            ("Description.xml", desc.as_bytes(), true),
            ("hub.bin", image_data, true),
        ])
    }

    fn quick() -> Timeouts {
        Timeouts {
            open_and_read: Duration::from_millis(50),
            close: Duration::from_millis(50),
            drain: Duration::from_millis(5),
        }
    }

    fn stock_hub(skin: &str) -> FakeHub {
        let mut hub = FakeHub::with_file(
            "/sys/wifi/connect",
            b"ssid,Home\nconnect_status,connected\nip_address,192.168.1.21\n",
        );
        hub.files.insert(
            "/sys/sysinfo".into(),
            format!("fw_ver,4.15.330\0skin,{skin}\0\0").into_bytes(),
        );
        hub
    }

    #[test]
    fn parses_known_firmware_and_hex_skin_ids() {
        assert_eq!(parse_skin_id("0x6A"), Some(106));
        assert_eq!(parse_skin_id("97"), Some(97));
        assert_eq!(
            known_latest_firmware(Some(97), Some("4.15.600")),
            Some("4.15.600")
        );
        assert_eq!(known_latest_firmware(Some(97), Some("4.15.330")), None);
        assert_eq!(known_newest_firmware(115), Some("10.0.230"));
    }

    #[test]
    fn queries_sus_and_falls_back_to_default_skin() {
        let mut map = HashMap::new();
        map.insert(
            format!("{SUS_BASE_URL}product/106/unit/0/image/latest?trigger=usb&channel=production"),
            HttpResponse {
                status: 204,
                content_length: Some(0),
                body: Vec::new(),
            },
        );
        map.insert(
            format!("{SUS_BASE_URL}product/97/unit/0/image/latest?trigger=usb&channel=production"),
            HttpResponse {
                status: 200,
                content_length: None,
                body: br#"{"GetLatestImageUpdateResult":{"Id":"4.15.600","URI":"https://example.invalid/hub.hfw2"}}"#.to_vec(),
            },
        );
        let http = FakeHttp(map);
        let found = latest_firmware_for_hub(&http, 106, DEFAULT_HUB_SKIN)
            .unwrap()
            .unwrap();
        assert_eq!(found.skin, 97);
        assert_eq!(found.id, "4.15.600");
        assert_eq!(found.uri, "https://example.invalid/hub.hfw2");
    }

    #[test]
    fn parses_deflated_hfw2_bundle() {
        let raw = sample_hfw2();
        let bundle = parse_hfw2_bytes(Path::new("hub_97_4.15.600.hfw2"), &raw).unwrap();
        assert_eq!(bundle.intended_skins, vec![97, 106]);
        assert_eq!(bundle.images.len(), 1);
        assert_eq!(bundle.images[0].remote_path, "/firmware/hub.bin");
        assert!(bundle.needs_reset());
    }

    #[test]
    fn flashes_matching_hub_and_rejects_mismatched_skin() {
        let bundle = parse_hfw2_bytes(Path::new("hub.hfw2"), &sample_hfw2()).unwrap();

        // Matching skin (0x6A = 106) succeeds and sends reset_fs + write + checksum + finalize_reset
        let mut client = Client::with_timeouts(stock_hub("0x6A"), quick());
        let flashed = flash_client(
            Model::Hub,
            &mut client,
            &bundle,
            &FlashOptions::default(),
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(flashed.device_skin, Some(106));
        assert!(flashed.reset_triggered);
        assert_eq!(client.transport_ref().controls, vec![0x66, 0x00]);
        assert!(client
            .transport_ref()
            .written
            .contains_key("/firmware/hub.bin"));

        // Mismatched skin (115 = Pro 2400) is refused without writing anything
        let mut wrong = Client::with_timeouts(stock_hub("115"), quick());
        let err = flash_client(
            Model::HubPro,
            &mut wrong,
            &bundle,
            &FlashOptions::default(),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, StockFwError::SkinMismatch { .. }));
        assert!(wrong.transport_ref().written.is_empty());
        assert!(wrong.transport_ref().controls.is_empty());
    }

    #[test]
    fn failed_checksum_never_triggers_bootloader_reset() {
        let bundle = parse_hfw2_bytes(Path::new("hub.hfw2"), &sample_hfw2()).unwrap();
        let mut hub = stock_hub("97");
        hub.checksum_reply = Some(b'e');
        let mut client = Client::with_timeouts(hub, quick());
        let err = flash_client(
            Model::Hub,
            &mut client,
            &bundle,
            &FlashOptions::default(),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, StockFwError::ChecksumFailed { .. }));
        assert_eq!(client.transport_ref().controls, vec![0x66]);
    }
}
