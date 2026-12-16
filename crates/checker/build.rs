//! On macOS the bundled ONNX Runtime asks which system it runs on through
//! clang's own runtime (`___isPlatformVersionAtLeast`), which Rust does not
//! link by itself.  Link it from wherever this machine's clang keeps it.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") { return }
    let out = std::process::Command::new("clang").arg("--print-runtime-dir").output().expect("clang is needed to build on macOS");
    let dir = String::from_utf8(out.stdout).expect("clang names a folder");
    println!("cargo:rustc-link-search=native={}", dir.trim());
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
}
