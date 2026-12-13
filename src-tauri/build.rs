fn main() {
    println!("cargo:rerun-if-changed=native/media.swift");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        use std::{path::PathBuf, process::Command};
        let output = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let sdk = Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
            .expect("macOS SDK required");
        assert!(sdk.status.success(), "macOS SDK unavailable");
        let sdk = String::from_utf8(sdk.stdout).unwrap().trim().to_string();
        let architecture = if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let object = output.join("media.o");
        let status = Command::new("xcrun")
            .arg("swiftc")
            .args([
                "-swift-version",
                "5",
                "-parse-as-library",
                "-emit-object",
                "-O",
                "-module-name",
                "CollegeCompanionMedia",
                "-target",
                &format!("{architecture}-apple-macosx12.0"),
                "-sdk",
                &sdk,
                "native/media.swift",
                "-o",
            ])
            .arg(&object)
            .status()
            .expect("Swift compiler required");
        assert!(status.success(), "Native media extractor failed to compile");
        assert!(Command::new("ar")
            .arg("crus")
            .arg(output.join("libCCMedia.a"))
            .arg(&object)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-search=native={}", output.display());
        println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
        let compiler = Command::new("xcrun")
            .args(["--find", "swiftc"])
            .output()
            .unwrap();
        let compiler = PathBuf::from(String::from_utf8(compiler.stdout).unwrap().trim());
        if let Some(usr) = compiler.parent().and_then(|p| p.parent()) {
            println!(
                "cargo:rustc-link-search=native={}",
                usr.join("lib/swift/macosx").display()
            );
        }
        println!("cargo:rustc-link-lib=static=CCMedia");
        println!("cargo:rustc-link-lib=dylib=swiftCore");
        for framework in [
            "Foundation",
            "AppKit",
            "PDFKit",
            "Vision",
            "Speech",
            "AVFoundation",
            "CoreMedia",
            "ImageIO",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    // Windows gives the main (UI) thread 1 MB by default; macOS gives it 8 MB.
    // Match macOS so a large async command future can never overflow it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
    tauri_build::build()
}
