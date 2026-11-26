use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/mellowray.rc");
    println!("cargo:rerun-if-changed=assets/mellowray.manifest");
    println!("cargo:rerun-if-changed=assets/mellowray.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let windres = find_windres().expect("llvm-windres not found in PATH");

    let windres_target = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "--target=pe-x86-64",
        Ok("aarch64") => "--target=aarch64-w64-mingw32",
        Ok("x86") => "--target=pe-i386",
        other => panic!("Unsupported target arch for windres: {other:?}"),
    };

    compile_rc(
        &windres,
        windres_target,
        "assets/mellowray.rc",
        &out_dir.join("mellowray_res.o"),
        "mellowray",
    );
}

fn find_windres() -> Option<String> {
    for candidate in ["llvm-windres", "x86_64-w64-mingw32-windres", "windres"] {
        if Command::new(candidate).arg("--version").output().is_ok() {
            return Some(candidate.to_string());
        }
    }
    None
}

fn compile_rc(windres: &str, windres_target: &str, rc_path: &str, out_obj: &Path, bin_name: &str) {
    let status = Command::new(windres)
        .args([
            windres_target,
            "-O",
            "coff",
            "-i",
            rc_path,
            "-o",
            &out_obj.to_string_lossy(),
        ])
        .status()
        .unwrap_or_else(|e| panic!("Failed launching {windres} for {rc_path}: {e}"));

    assert!(
        status.success(),
        "{windres} failed compiling {rc_path} (exit {status})"
    );
    println!("cargo:rustc-link-arg-bin={bin_name}={}", out_obj.display());
}
