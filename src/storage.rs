//! Where CalculatorCraft keeps its files, and safe JSON reading/writing.
//!
//! Normally %LOCALAPPDATA%\CalculatorCraft. Portable mode: when a file named
//! `portable` (or `portable.txt`) sits next to CalculatorCraft.exe, everything is kept
//! in a `data` folder next to the exe instead (handy on a USB stick).

use serde::{Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const SETTINGS_FILE: &str = "settings.json";
pub const HISTORY_FILE: &str = "history.json";
pub const RATES_FILE: &str = "rates.json";

pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

pub fn is_portable() -> bool {
    let d = exe_dir();
    d.join("portable").exists() || d.join("portable.txt").exists()
}

pub fn data_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = if is_portable() {
            exe_dir().join("data")
        } else if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            PathBuf::from(local).join("CalculatorCraft")
        } else if let Some(home) = std::env::var_os("HOME") {
            PathBuf::from(home).join(".config").join("calculatorcraft")
        } else {
            exe_dir().join("data")
        };
        let _ = std::fs::create_dir_all(&dir);
        dir
    })
}

pub fn path(name: &str) -> PathBuf {
    data_dir().join(name)
}

pub fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    let text = std::fs::read_to_string(path(name)).ok()?;
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            // Keep the unreadable file so nothing is lost.
            let _ = std::fs::copy(path(name), path(&format!("{name}.broken")));
            eprintln!("{name}: {e}");
            None
        }
    }
}

/// Write via a temporary file, so a crash never leaves half a file.
pub fn save<T: Serialize>(name: &str, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    write_atomic(&path(name), text.as_bytes())
}

pub fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = target.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = target.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, target).map_err(|e| e.to_string())
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
