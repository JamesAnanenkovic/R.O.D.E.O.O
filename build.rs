//! Build script for the optional NASM helpers.
//!
//! With the default feature set this script does nothing, so the crate builds
//! with a pure Rust toolchain. With `--features asm` it assembles
//! `asm/popcnt.asm` with NASM and links the resulting static library.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=asm/popcnt.asm");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var_os("CARGO_FEATURE_ASM").is_none() {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let obj = out_dir.join("popcnt.o");
    let lib = out_dir.join("librodeoasm.a");

    let status = Command::new("nasm")
        .args(["-f", "elf64", "-o"])
        .arg(&obj)
        .arg("asm/popcnt.asm")
        .status()
        .expect("the `asm` feature requires NASM in PATH");
    assert!(status.success(), "NASM failed to assemble asm/popcnt.asm");

    let _ = std::fs::remove_file(&lib);
    let status = Command::new("ar")
        .arg("crs")
        .arg(&lib)
        .arg(&obj)
        .status()
        .expect("the `asm` feature requires `ar` in PATH");
    assert!(status.success(), "failed to archive asm object");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=rodeoasm");
}
