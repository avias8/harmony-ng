// The Windows release builder stages only the eight pinned handset images.
// Local builds without a product directory use the shared drawings.
fn main() {
    input_image();
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_version();
    }
    println!("cargo:rustc-check-cfg=cfg(remote_photos)");
    println!("cargo:rerun-if-env-changed=HNG_REMOTE_PHOTOS");
    if let Some(folder) = std::env::var_os("HNG_REMOTE_PHOTOS") {
        let folder = std::path::PathBuf::from(folder);
        assert!(
            folder.is_absolute(),
            "HNG_REMOTE_PHOTOS needs an absolute directory"
        );
        println!("cargo:rustc-env=REMOTE_PHOTO_DIR={}", folder.display());
        println!("cargo:rustc-cfg=remote_photos");
    }
}

// The two Windows executables identify the Setup release, independent of the Hub payload.
#[cfg(windows)]
fn windows_version() {
    println!("cargo:rerun-if-changed=windows/version.rc");
    let version = [
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
        "0",
    ];
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let icon = out.join("harmony-ng.ico");
    std::fs::write(&icon, windows_icon()).expect("write Windows icon");
    let rc = include_str!("windows/version.rc")
        .replace("@ICON@", &icon.to_string_lossy().replace('\\', "/"))
        .replace("@NUMERIC@", &version.join(","))
        .replace("@VERSION@", &version.join("."));
    let path = out.join("setup.rc");
    std::fs::write(&path, rc).expect("write Setup version resource");
    embed_resource::compile_for(path, ["harmony-ng-setup"], embed_resource::NONE)
        .manifest_required()
        .expect("compile Setup version resource");
}

// ICO accepts PNG frames directly. Reuse the project's existing launcher artwork,
// keeping Windows Explorer and the taskbar crisp without adding an image encoder.
#[cfg(windows)]
fn windows_icon() -> Vec<u8> {
    let dir = "../../android-app/android/app/src/main/res";
    let frames = ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"];
    let mut ico = vec![0, 0, 1, 0, frames.len() as u8, 0];
    let mut images = Vec::new();
    let first = 6 + frames.len() * 16;
    for density in frames {
        let path = format!("{dir}/mipmap-{density}/ic_launcher.png");
        println!("cargo:rerun-if-changed={path}");
        let png = std::fs::read(path).expect("read launcher PNG");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let size = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert!((1..=256).contains(&size) && png[16..20] == png[20..24]);
        ico.extend_from_slice(&[size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&((first + images.len()) as u32).to_le_bytes());
        images.extend_from_slice(&png);
    }
    ico.extend_from_slice(&images);
    ico
}
fn input_image() {
    use sha2::{Digest, Sha256};
    use std::{fs, path::PathBuf};
    let dir = PathBuf::from("../../plugins/ps3-bd-remote");
    let load = |name: &str| -> serde_json::Value {
        let path = dir.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        serde_json::from_slice(&fs::read(path).expect("input plugin metadata")).unwrap()
    };
    let manifest = load("manifest.json");
    let art = load("artwork.json");
    let def = &manifest["remote_definition"];
    let photo = std::env::var_os("HNG_REMOTE_PHOTOS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../gpui-ios/assets/products"))
        .join("ps3-bd.png");
    println!("cargo:rerun-if-changed={}", photo.display());
    let photo = photo
        .canonicalize()
        .expect("supply the PS3 remote PNG via HNG_REMOTE_PHOTOS");
    let png = fs::read(&photo).unwrap();
    let hash = format!("{:x}", Sha256::digest(&png));
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.len() <= 512 * 1024);
    assert_eq!(art["sha256"], hash);
    assert_eq!(def["mapper"]["image"], hash);
    let w = art["width"].as_u64().unwrap();
    let h = art["height"].as_u64().unwrap();
    assert!((1..=4096).contains(&w) && (1..=4096).contains(&h));
    assert_eq!(
        u32::from_be_bytes(png[16..20].try_into().unwrap()) as u64 * h,
        u32::from_be_bytes(png[20..24].try_into().unwrap()) as u64 * w
    );
    let spots = art["hotspots"].as_object().unwrap();
    let buttons = def["buttons"].as_object().unwrap();
    assert_eq!(spots.len(), buttons.len());
    let mut seen = std::collections::BTreeSet::new();
    let mut code=format!("pub const WIDTH:u16={w};pub const HEIGHT:u16={h};pub const HASH:&str={hash:?};pub const PS3:&[(&str,u16,u16)]=&[");
    for button in buttons.values() {
        let key = button.as_str().unwrap();
        let pos = &spots[key];
        let x = pos[0].as_u64().unwrap();
        let y = pos[1].as_u64().unwrap();
        assert!(x > 0 && x < w && y > 0 && y < h && seen.insert((x, y)));
        code.push_str(&format!("({key:?},{x},{y}),"));
    }
    code.push_str("];");
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("input_art.rs"),
        code,
    )
    .unwrap();
    println!("cargo:rustc-env=PS3_INPUT_IMAGE={}", photo.display());
}
