//! Compiles the library that `once` links to every program.

use std::env;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = "program-runtime/lib.rs";

fn main() {
    println!("cargo::rerun-if-changed={SOURCE}");

    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("program-runtime.a");
    let status = Command::new(env::var_os("RUSTC").unwrap())
        .args(["--crate-name", "once_program", "--crate-type", "staticlib", "--edition", "2021"])
        .args(["-C", "opt-level=s", "-C", "panic=abort", "-C", "lto=fat", "-C", "codegen-units=1"])
        .arg("--target")
        .arg(env::var_os("TARGET").unwrap())
        .arg("-o")
        .arg(output)
        .arg(SOURCE)
        .status()
        .expect("start rustc");
    assert!(status.success(), "could not compile {SOURCE}");
}
