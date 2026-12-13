//! For the iOS simulator, links the app's entitlements into the binary (`__TEXT,__entitlements`),
//! as Xcode does: the simulator reads them from there, and without the Keychain access group the
//! app cannot keep its sign-in token. Device builds get theirs from `codesign` instead.

fn main() {
    println!("cargo:rerun-if-changed=ios/simulator.entitlements");
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("apple-ios") {
        device_library(&target);
        println!("cargo:rustc-link-arg-bins=-Wl,-weak_framework,Matter");
    }
    if target.ends_with("apple-darwin") {
        device_library(&target);
    }
    if target.ends_with("apple-ios-sim") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!(
            "cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__entitlements,{dir}/ios/simulator.entitlements"
        );
    }
}

// Cargo links the final executable, including the shared SwiftUI device picker.
fn device_library(target: &str) {
    use std::{path::PathBuf, process::Command};
    let sim = target.ends_with("-sim") || target.starts_with("x86_64");
    let mac = target.ends_with("apple-darwin");
    let platform = if mac {
        "macosx"
    } else if sim {
        "iphonesimulator"
    } else {
        "iphoneos"
    };
    let arch = if target.starts_with("x86_64") {
        "x86_64"
    } else {
        "arm64"
    };
    let suffix = if sim { "-simulator" } else { "" };
    let xcrun = |args: &[&str]| {
        let out = Command::new("xcrun").args(args).output().unwrap();
        assert!(out.status.success());
        PathBuf::from(String::from_utf8(out.stdout).unwrap().trim())
    };
    let sdk = xcrun(&["--sdk", platform, "--show-sdk-path"]);
    let swift = xcrun(&["--find", "swiftc"]);
    let object = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("library.o");
    let sources = "../device-library/Sources";
    println!("cargo:rerun-if-changed={sources}");
    println!("cargo:rerun-if-changed=LibraryBridge.swift");
    let mut compiler = Command::new(&swift);
    compiler
        .args([
            "-parse-as-library",
            "-whole-module-optimization",
            "-emit-object",
            "-module-name",
            "DeviceLibrary",
            "-target",
        ])
        .arg(if mac {
            format!("{arch}-apple-macosx12.0")
        } else {
            format!("{arch}-apple-ios15.0{suffix}")
        })
        .arg("-sdk")
        .arg(&sdk)
        .arg("-o")
        .arg(&object)
        .arg("LibraryBridge.swift");
    if std::env::var("PROFILE").unwrap() == "release" {
        compiler.arg("-O");
    } else if sim && !mac {
        compiler.arg("-DLIBRARY_SIMULATOR");
    }
    for file in std::fs::read_dir(sources).unwrap().flatten() {
        if file.path().extension().is_some_and(|ext| ext == "swift") {
            compiler.arg(file.path());
        }
    }
    assert!(
        compiler.status().unwrap().success(),
        "Swift device library failed"
    );
    let libs = swift
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("lib/swift")
        .join(platform);
    println!("cargo:rustc-link-search=native={}", libs.display());
    println!(
        "cargo:rustc-link-search=native={}/usr/lib/swift",
        sdk.display()
    );
    println!("cargo:rustc-link-arg-bins={}", object.display());
    // Rust omits Clang's default libraries. Optimized Swift availability checks
    // use __isPlatformVersionAtLeast from compiler-rt on physical devices.
    let runtime = if mac {
        "osx"
    } else if sim {
        "iossim"
    } else {
        "ios"
    };
    let clang = xcrun(&["clang", "-print-resource-dir"])
        .join("lib/darwin")
        .join(format!("libclang_rt.{runtime}.a"));
    println!("cargo:rustc-link-arg-bins={}", clang.display());
    println!("cargo:rustc-link-arg-bins=-Wl,-rpath,/usr/lib/swift");
}
