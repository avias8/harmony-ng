// Ported and adapted from demrios-de/harmony-ng-theme-studio (src/lib/zip.ts @ edc3469bd, MIT).
// See LICENSES/harmony-ng-theme-studio-MIT.txt and Discussion #970.
//
// Zero-new-dependency USTAR tar + gzip packager/importer for v4.1+ Hub .tar.gz theme packages.

use super::model::{parse_theme_json, ThemeDocument};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use tar::{Archive, Builder, Header};

pub const MAX_COMPRESSED_BYTES: usize = 1024 * 1024;
pub const MAX_UNPACKED_BYTES: usize = 3 * 1024 * 1024;
pub const MAX_FILES: usize = 160;
pub const MAX_JSON_BYTES: usize = 64 * 1024;

pub const RESERVED_PLUGIN_IDS: &[&str] = &[
    "classic",
    "colourful",
    "dark",
    "light",
    "original",
    "icons",
    "custom",
    "aurora",
    "dusk",
    "tide",
    "original-aurora",
    "original-dusk",
    "original-tide",
];

#[derive(Debug, Clone)]
pub struct ThemeFile {
    pub path: String,
    pub data: Vec<u8>,
}

pub fn sanitize_plugin_id(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for ch in raw.chars() {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 16 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

pub fn validate_plugin_package(
    id: &str,
    name: &str,
    version: &str,
    files: &[ThemeFile],
) -> Vec<String> {
    let mut errors = Vec::new();
    let valid_id = !id.is_empty()
        && id.len() <= 16
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !valid_id {
        errors.push(
            "Package ID must be 1–16 characters (a–z, 0–9, '-', not starting or ending with '-')."
                .to_owned(),
        );
    }
    if RESERVED_PLUGIN_IDS.contains(&id) {
        errors.push(format!("Package ID \"{id}\" is reserved by the firmware."));
    }
    let name_bytes = name.trim().len();
    if name_bytes == 0 || name_bytes > 40 {
        errors.push("Theme name must be 1–40 UTF-8 bytes.".to_owned());
    }
    let parts: Vec<&str> = version.trim().split('.').collect();
    let valid_ver = parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.bytes().all(|b| b.is_ascii_digit())
                && !(p.len() > 1 && p.starts_with('0'))
                && p.parse::<u16>().is_ok_and(|n| n <= 255)
        });
    if !valid_ver {
        errors.push("Version must use x.y.z format (numbers 0–255).".to_owned());
    }
    if files.len() > MAX_FILES {
        errors.push(format!("Too many files ({} of max {MAX_FILES}).", files.len()));
    }
    let unpacked: usize = files.iter().map(|f| f.data.len()).sum();
    if unpacked > MAX_UNPACKED_BYTES {
        errors.push(format!(
            "Unpacked size exceeds 3 MB ({:.2} MB).",
            unpacked as f64 / (1024.0 * 1024.0)
        ));
    }
    for f in files {
        if f.path.split('/').count() > 4 {
            errors.push(format!("Path too deep (max 4 levels): {}", f.path));
        }
        if f.path.ends_with(".json") && f.data.len() > MAX_JSON_BYTES {
            errors.push(format!("JSON file exceeds 64 KB: {}", f.path));
        }
    }
    errors
}

pub struct PackageOptions<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub version: &'a str,
    pub description: &'a str,
    pub author: &'a str,
    pub files: &'a [ThemeFile],
}

pub fn build_hub_tar_gz(opts: PackageOptions<'_>) -> Result<Vec<u8>, String> {
    let mut manifest = json!({
        "target": "remote",
        "type": "theme",
        "api": 1,
        "id": opts.id,
        "name": opts.name.trim(),
        "version": opts.version.trim(),
        "theme_api": 1,
        "min_harmony_version": "4.1.0",
    });
    if let Some(obj) = manifest.as_object_mut() {
        if !opts.description.trim().is_empty() {
            obj.insert(
                "description".to_owned(),
                Value::String(opts.description.trim().to_owned()),
            );
        }
        if !opts.author.trim().is_empty() {
            obj.insert(
                "author".to_owned(),
                Value::String(opts.author.trim().to_owned()),
            );
        }
    }
    let mut manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| format!("Manifest JSON error: {e}"))?;
    manifest_bytes.push(b'\n');

    let mut all_files = Vec::with_capacity(opts.files.len() + 1);
    all_files.push(ThemeFile {
        path: "manifest.json".to_owned(),
        data: manifest_bytes,
    });
    for f in opts.files {
        if f.path != "manifest.json" {
            all_files.push(f.clone());
        }
    }

    let errors = validate_plugin_package(opts.id, opts.name, opts.version, &all_files);
    if !errors.is_empty() {
        return Err(errors.join(" "));
    }

    let mut tar_buf = Vec::new();
    {
        let mut builder = Builder::new(&mut tar_buf);
        // manifest.json must be the very first entry in the archive.
        for f in &all_files {
            let mut hdr = Header::new_ustar();
            hdr.set_size(f.data.len() as u64);
            hdr.set_mode(0o644);
            hdr.set_uid(0);
            hdr.set_gid(0);
            hdr.set_cksum();
            builder
                .append_data(&mut hdr, &f.path, Cursor::new(&f.data))
                .map_err(|e| format!("TAR append failed for {}: {e}", f.path))?;
        }
        builder
            .finish()
            .map_err(|e| format!("TAR finish failed: {e}"))?;
    }

    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    gz.write_all(&tar_buf)
        .map_err(|e| format!("Gzip compress failed: {e}"))?;
    let bytes = gz
        .finish()
        .map_err(|e| format!("Gzip finish failed: {e}"))?;
    if bytes.len() > MAX_COMPRESSED_BYTES {
        return Err(format!(
            "Compressed .tar.gz is {} KB — maximum is 1,024 KB (1 MB).",
            bytes.len() / 1024
        ));
    }
    Ok(bytes)
}

pub struct ImportedPackage {
    pub id: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub theme: ThemeDocument,
    pub files: BTreeMap<String, Vec<u8>>,
}

pub fn import_hub_tar_gz(gz_bytes: &[u8]) -> Result<ImportedPackage, String> {
    let mut decoder = GzDecoder::new(gz_bytes);
    let mut tar_bytes = Vec::new();
    decoder
        .read_to_end(&mut tar_bytes)
        .map_err(|e| format!("Invalid gzip archive: {e}"))?;
    let mut archive = Archive::new(Cursor::new(tar_bytes));
    let mut files = BTreeMap::new();
    for entry in archive
        .entries()
        .map_err(|e| format!("Invalid TAR archive: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("TAR entry error: {e}"))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let raw_path = entry
            .path()
            .map_err(|e| format!("TAR path error: {e}"))?
            .to_string_lossy()
            .into_owned();
        let clean = raw_path.strip_prefix("./").unwrap_or(&raw_path).to_owned();
        let mut data = Vec::new();
        entry
            .read_to_end(&mut data)
            .map_err(|e| format!("TAR read error for {clean}: {e}"))?;
        files.insert(clean, data);
    }

    let json_bytes = files
        .get("theme.json")
        .ok_or_else(|| "No theme.json found inside archive.".to_owned())?;
    let json_text =
        std::str::from_utf8(json_bytes).map_err(|e| format!("theme.json is not UTF-8: {e}"))?;
    let theme = parse_theme_json(json_text)?;

    let mut id = "imported-theme".to_owned();
    let mut version = None;
    let mut description = None;
    let mut author = None;
    if let Some(m_bytes) = files.get("manifest.json") {
        if let Ok(m) = serde_json::from_slice::<Value>(m_bytes) {
            if let Some(s) = m.get("id").and_then(Value::as_str) {
                if !s.is_empty() {
                    id = s.to_owned();
                }
            }
            version = m.get("version").and_then(Value::as_str).map(str::to_owned);
            description = m
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned);
            author = m.get("author").and_then(Value::as_str).map(str::to_owned);
        }
    }
    Ok(ImportedPackage {
        id,
        version,
        description,
        author,
        theme,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme_studio::model::{build_theme_json, GridLabel, GridStyle, HomeLayout};

    #[test]
    fn sanitizes_plugin_ids() {
        assert_eq!(sanitize_plugin_id("My Awesome Theme!!"), "my-awesome-theme");
        assert_eq!(sanitize_plugin_id("---Very Long Theme Identifier---"), "very-long-theme");
    }

    #[test]
    fn validates_reserved_and_semver() {
        let f = [ThemeFile {
            path: "theme.json".to_owned(),
            data: b"{}".to_vec(),
        }];
        assert_eq!(
            validate_plugin_package("aurora", "Aurora", "1.0.0", &f),
            vec!["Package ID \"aurora\" is reserved by the firmware."]
        );
        assert!(!validate_plugin_package("ok-id", "Name", "1.2", &f).is_empty());
        assert!(!validate_plugin_package("ok-id", "Name", "300.0.0", &f).is_empty());
    }

    #[test]
    fn round_trips_hub_tar_gz_with_manifest_first() {
        let mut doc = ThemeDocument {
            label: "Midnight Mint".to_owned(),
            layout: HomeLayout::Grid,
            grid_style: GridStyle::Textured,
            grid_uppercase: true,
            ..ThemeDocument::default()
        };
        doc.grid_labels.push(GridLabel {
            id: "watch_tv".to_owned(),
            label: "TV".to_owned(),
        });
        let files = vec![ThemeFile {
            path: "theme.json".to_owned(),
            data: build_theme_json(&doc).into_bytes(),
        }];
        let gz = build_hub_tar_gz(PackageOptions {
            id: "midnight-mint",
            name: "Midnight Mint",
            version: "1.2.3",
            description: "Test",
            author: "demrios-de",
            files: &files,
        })
        .unwrap();

        // Confirm manifest.json is literally entry 0.
        let mut tar_bytes = Vec::new();
        GzDecoder::new(gz.as_slice())
            .read_to_end(&mut tar_bytes)
            .unwrap();
        let mut ar = Archive::new(Cursor::new(tar_bytes));
        let first = ar.entries().unwrap().next().unwrap().unwrap();
        assert_eq!(first.path().unwrap().to_string_lossy(), "manifest.json");

        let imported = import_hub_tar_gz(&gz).unwrap();
        assert_eq!(imported.id, "midnight-mint");
        assert_eq!(imported.version.as_deref(), Some("1.2.3"));
        assert_eq!(imported.author.as_deref(), Some("demrios-de"));
        assert_eq!(imported.theme.label, "Midnight Mint");
        assert_eq!(imported.theme.grid_style, GridStyle::Textured);
    }
}
