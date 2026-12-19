// Packs the freshly built CalculatorCraft.exe into CalculatorCraftSetup.exe
// (build CalculatorCraft first: build.bat does both in the right order).
// Also takes CalculatorCraft's version, manifest and icon.

#[path = "../src/icon_art.rs"]
mod icon_art;

use std::path::PathBuf;

fn main() {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = here.parent().unwrap().to_path_buf();
    let target = std::env::var_os("CALCULATORCRAFT_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| root.join("target"));
    let exe = target.join("release").join("CalculatorCraft.exe");
    if !exe.exists() {
        panic!("Build CalculatorCraft first ({} is missing): run build.bat", exe.display());
    }
    println!("cargo:rerun-if-changed={}", exe.display());
    println!("cargo:rerun-if-changed={}", root.join("Cargo.toml").display());
    println!("cargo:rerun-if-changed=../src/icon_art.rs");
    println!("cargo:rerun-if-env-changed=CALCULATORCRAFT_TARGET_DIR");

    // CalculatorCraft's version, from its Cargo.toml.
    let toml = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let version = toml.lines().find_map(|l| l.trim().strip_prefix("version = \"").and_then(|v| v.strip_suffix('"'))).unwrap_or("0.0.0");
    println!("cargo:rustc-env=CALCULATORCRAFT_VERSION={version}");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("payload.rs"), format!("pub static APP_EXE: &[u8] = include_bytes!(r\"{}\");\n", exe.display())).unwrap();

    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", root.join("app.manifest").display());
        let res = out.join("icon.res");
        std::fs::write(&res, icon_art::icon_res()).unwrap();
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}
