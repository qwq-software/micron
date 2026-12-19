fn main() {
    println!("cargo:rerun-if-changed=src/platform/video.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_icon();
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/platform/native_input.m");
        for framework in [
            "AppKit",
            "Foundation",
            "CoreGraphics",
            "AVFoundation",
            "CoreMedia",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        cc::Build::new()
            .file("src/platform/native_input.m")
            .file("src/platform/video.m")
            .flag("-fblocks")
            .flag("-fobjc-arc")
            .compile("micron_input");
    }
}

// Native Shell loads Windows icon resource 1 for both the window and tray.
fn windows_icon() {
    use std::{env, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=icons/Micron.ico");
    println!("cargo:rerun-if-changed=icons/Micron.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (mut cmd, resource) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let file = out.join("micron.res");
        let mut rc = Command::new("rc.exe");
        // Include the SDK tools even outside a Developer Command Prompt.
        rc.envs(cc::Build::new().get_compiler().get_envs());
        rc.args(["/nologo", "/fo"])
            .arg(&file)
            .arg("icons/Micron.rc");
        (rc, file)
    } else {
        let file = out.join("micron-icon.o");
        let mut rc = Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()));
        rc.args(["-i", "icons/Micron.rc", "-O", "coff", "-o"])
            .arg(&file);
        (rc, file)
    };
    assert!(
        cmd.status().expect("Windows resource compiler").success(),
        "failed to compile Micron icon"
    );
    println!("cargo:rustc-link-arg-bin=micron={}", resource.display());
}
