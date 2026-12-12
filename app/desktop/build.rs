// Only local builds with an explicit source folder embed product photos.
// Keep release builds independent of the iOS checkout and image licenses.
fn main() {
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
