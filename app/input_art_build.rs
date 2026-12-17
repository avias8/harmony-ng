/// The app carries the remote's photo, like the Harmony ones. Its name, buttons and layout come
/// from the plugin on the Hub, which names this photo by its SHA-256.
pub fn input_image() {
    use sha2::{Digest, Sha256};
    use std::{fs, path::PathBuf};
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
    assert_eq!(
        hash, "2c73f0ca9bb5bd5364d181706339d00a680a27867dd8a0b9cc3fb352f6539224",
        "Unregistered input image"
    );
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    let (w, h) = (side(16), side(20));
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("input_art.rs"),
        format!("/// The photo's size in pixels.\npub const SIZE: (u32, u32) = ({w}, {h});\npub const HASH: &str = {hash:?};\n"),
    )
    .unwrap();
    println!("cargo:rustc-env=PS3_INPUT_IMAGE={}", photo.display());
}
