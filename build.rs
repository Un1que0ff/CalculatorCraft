// Build script (Windows / MSVC only):
//  1. Embeds app.manifest (modern Windows controls, per-monitor DPI, UTF-8).
//  2. Draws the icon (src/icon_art.rs) into a multi-size Windows icon and links
//     it into CalculatorCraft.exe, so Explorer, shortcuts and the taskbar show it.
//  3. Adds the version information shown in the exe's Properties → Details.

#[path = "src/icon_art.rs"]
mod icon_art;

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon_art.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", root.join("app.manifest").display());

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out.join("icon.res");
    let mut data = icon_art::icon_res();
    version_info(&mut data);
    match std::fs::write(&res, data) {
        Ok(()) => println!("cargo:rustc-link-arg-bins={}", res.display()),
        Err(e) => println!("cargo:warning=icon not embedded: {e}"),
    }
}

/// Appends a VS_VERSIONINFO resource (RT_VERSION) to a .res file.
fn version_info(res: &mut Vec<u8>) {
    let version = env!("CARGO_PKG_VERSION");
    let nums: Vec<u16> = version.split('.').map(|p| p.parse().unwrap_or(0)).chain(std::iter::repeat(0)).take(4).collect();

    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16().chain(Some(0)).flat_map(|c| c.to_le_bytes()).collect()
    }
    fn pad(v: &mut Vec<u8>) {
        while v.len() % 4 != 0 {
            v.push(0);
        }
    }
    /// One block: wLength, wValueLength, wType, key, padding, value, padding, children.
    fn block(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0u8; 6];
        b.extend(wide(key));
        pad(&mut b);
        b.extend_from_slice(value);
        pad(&mut b);
        for c in children {
            b.extend_from_slice(c);
            pad(&mut b);
        }
        let len = b.len() as u16;
        b[0..2].copy_from_slice(&len.to_le_bytes());
        b[2..4].copy_from_slice(&value_len.to_le_bytes());
        b[4..6].copy_from_slice(&(text as u16).to_le_bytes());
        b
    }
    let string = |k: &str, v: &str| {
        let w = wide(v);
        block(k, &w, (w.len() / 2) as u16, true, &[])
    };
    let strings = [
        string("CompanyName", "Un1que0ff"),
        string("FileDescription", "CalculatorCraft"),
        string("FileVersion", version),
        string("InternalName", "CalculatorCraft"),
        string("LegalCopyright", "MIT License"),
        string("OriginalFilename", "CalculatorCraft.exe"),
        string("ProductName", "CalculatorCraft"),
        string("ProductVersion", version),
    ];
    let table = block("040904B0", &[], 0, true, &strings);
    let sfi = block("StringFileInfo", &[], 0, true, &[table]);
    let translation: Vec<u8> = [0x0409u16, 0x04B0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let var = block("Translation", &translation, 4, false, &[]);
    let vfi = block("VarFileInfo", &[], 0, true, &[var]);

    let ms = ((nums[0] as u32) << 16) | nums[1] as u32;
    let ls = ((nums[2] as u32) << 16) | nums[3] as u32;
    let mut fixed = Vec::new();
    for v in [0xFEEF04BDu32, 0x0001_0000, ms, ls, ms, ls, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0] {
        fixed.extend_from_slice(&v.to_le_bytes());
    }
    let info = block("VS_VERSION_INFO", &fixed, fixed.len() as u16, false, &[sfi, vfi]);

    // Resource entry: type 16 (RT_VERSION), name 1.
    let p32 = |o: &mut Vec<u8>, v: u32| o.extend_from_slice(&v.to_le_bytes());
    let p16 = |o: &mut Vec<u8>, v: u16| o.extend_from_slice(&v.to_le_bytes());
    p32(res, info.len() as u32);
    p32(res, 32);
    p16(res, 0xFFFF);
    p16(res, 16);
    p16(res, 0xFFFF);
    p16(res, 1);
    p32(res, 0);
    p16(res, 0x0030);
    p16(res, 0x0409);
    p32(res, 0);
    p32(res, 0);
    res.extend_from_slice(&info);
    pad(res);
}
