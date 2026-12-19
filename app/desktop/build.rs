// The Windows release builder stages only the eight pinned handset images.
// Local builds without a product directory use the shared drawings.
include!("../apple_library_build.rs");
fn main() {
    let version = env!("CARGO_PKG_VERSION");
    let label = version.strip_suffix(".0").unwrap_or(version);
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let has_owner_setup = std::env::var_os("CARGO_FEATURE_OWNER_SETUP").is_some();
    let has_unified_setup = std::env::var_os("CARGO_FEATURE_UNIFIED_SETUP").is_some();
    let display = if matches!(os.as_str(), "windows" | "macos" | "linux")
        && (has_owner_setup || has_unified_setup)
    {
        // The packaging script uses the same build counter for all desktop platforms.
        let number = include_str!("macos/Info.plist")
            .split_once("<key>CFBundleVersion</key>")
            .and_then(|(_, s)| s.trim_start().strip_prefix("<string>"))
            .and_then(|s| s.split_once("</string>"))
            .and_then(|(n, _)| n.parse::<u32>().ok())
            .expect("Setup build number");
        format!("{label}  /  Build {number}")
    } else {
        label.to_owned()
    };
    println!("cargo:rustc-env=HNG_SETUP_DISPLAY_VERSION={display}");
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("apple-darwin") {
        device_library(&target);
    }
    // Use the checked-in handset artwork for Linux development. Distribution
    // builds retain explicit photo staging until redistribution is cleared.
    // Full builds with platform support for selecting and tracking both SSH files.
    println!("cargo:rustc-check-cfg=cfg(desktop_owner)");
    if matches!(os.as_str(), "windows" | "macos" | "linux")
        && (has_owner_setup || has_unified_setup)
        && std::env::var_os("CARGO_FEATURE_UPGRADE_ONLY").is_none()
    {
        println!("cargo:rustc-cfg=desktop_owner");
    }
    // Factory first-install provisioning inside the shared desktop foundation.
    println!("cargo:rustc-check-cfg=cfg(factory_install)");
    if matches!(os.as_str(), "windows" | "macos" | "linux")
        && has_unified_setup
        && !has_owner_setup
        && std::env::var_os("CARGO_FEATURE_UPGRADE_ONLY").is_none()
    {
        println!("cargo:rustc-cfg=factory_install");
    }
    // Full builds: an owner key can be chosen per Hub or remote (owner_pick.rs).
    println!("cargo:rustc-check-cfg=cfg(desktop_pick)");
    if matches!(os.as_str(), "windows" | "macos" | "linux")
        && !has_owner_setup
        && !has_unified_setup
    {
        println!("cargo:rustc-cfg=desktop_pick");
    }
    let local_linux = os == "linux" && std::env::var("PROFILE").as_deref() == Ok("debug");
    if (os == "macos" || local_linux) && std::env::var_os("HNG_REMOTE_PHOTOS").is_none() {
        std::env::set_var("HNG_REMOTE_PHOTOS", std::fs::canonicalize("../gpui-ios/assets/products").unwrap());
    }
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
    std::fs::write(&path, &rc).expect("write Setup version resource");
    embed_resource::compile_for(path, ["harmony-ng-setup"], embed_resource::NONE)
        .manifest_required()
        .expect("compile Setup version resource");
    if std::env::var_os("CARGO_FEATURE_COMPANION").is_some() {
        let companion_rc = rc
            .replace("\"Harmony-NG Setup\"", "\"Harmony-NG Companion\"")
            .replace("\"harmony-ng-setup\"", "\"harmony-ng-companion\"")
            .replace("\"Harmony-NG Setup.exe\"", "\"Harmony-NG Companion.exe\"");
        let companion_path = out.join("companion.rc");
        std::fs::write(&companion_path, companion_rc).expect("write Companion version resource");
        embed_resource::compile_for(
            companion_path,
            ["harmony-ng-companion"],
            embed_resource::NONE,
        )
        .manifest_required()
        .expect("compile Companion version resource");
    }
}

// ICO accepts PNG frames directly. Reuse the project's existing launcher artwork,
// keeping Windows Explorer and the taskbar crisp without adding an image encoder.
#[cfg(windows)]
fn windows_icon() -> Vec<u8> {
    let dir = "assets/launcher";
    let frames = ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"];
    let mut ico = vec![0, 0, 1, 0, frames.len() as u8, 0];
    let mut images = Vec::new();
    let first = 6 + frames.len() * 16;
    for density in frames {
        let path = format!("{dir}/mipmap-{density}.png");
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
include!("../input_art_build.rs");
