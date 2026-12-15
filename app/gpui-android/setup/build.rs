fn main() {
    println!("cargo:rustc-check-cfg=cfg(remote_photos)");
    println!("cargo:rustc-cfg=remote_photos");
    println!("cargo:rustc-env=HNG_SETUP_DISPLAY_VERSION=0.60");
}
