// Only local builds with an explicit source folder embed product photos.
// Keep release builds independent of the iOS checkout and image licenses.
fn main() {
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
    let rc = include_str!("windows/version.rc")
        .replace("@NUMERIC@", &version.join(","))
        .replace("@VERSION@", &version.join("."));
    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("setup.rc");
    std::fs::write(&path, rc).expect("write Setup version resource");
    embed_resource::compile_for(path, ["harmony-ng-setup"], embed_resource::NONE)
        .manifest_required()
        .expect("compile Setup version resource");
}
