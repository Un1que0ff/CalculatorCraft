//! Backup and restore: the whole profile (settings, themes, layouts, history,
//! saved numbers, currency rates, and optionally the font files) in one
//! .ccprofile file (JSON), to move to another computer.

use crate::history::Store;
use crate::rates::Rates;
use crate::settings::{FontChoice, Settings};
use crate::storage;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "ccprofile";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmbeddedFont {
    /// "ui" or "display"
    pub role: String,
    pub file_name: String,
    pub index: u32,
    pub family: String,
    /// base64
    pub data: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub app: String,
    pub format: u32,
    pub app_version: String,
    pub created: String,
    pub settings: Option<Settings>,
    pub history: Option<Store>,
    pub rates: Option<Rates>,
    pub fonts: Vec<EmbeddedFont>,
}

impl Default for Profile {
    fn default() -> Self {
        Self { app: "CalculatorCraft".into(), format: 1, app_version: crate::updater::VERSION.into(), created: String::new(), settings: None, history: None, rates: None, fonts: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ExportOptions {
    pub history: bool,
    pub rates: bool,
    pub fonts: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self { history: true, rates: true, fonts: true }
    }
}

pub fn build(s: &Settings, store: &Store, rates: &Rates, opt: ExportOptions) -> Profile {
    let mut p = Profile { created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), settings: Some(s.clone()), ..Default::default() };
    if opt.history {
        p.history = Some(store.clone());
    }
    if opt.rates {
        p.rates = Some(rates.clone());
    }
    if opt.fonts {
        for (role, f) in [("ui", &s.fonts.ui), ("display", &s.fonts.display)] {
            if f.is_builtin() {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&f.path) {
                let file_name = Path::new(&f.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| format!("{role}.ttf"));
                p.fonts.push(EmbeddedFont { role: role.into(), file_name, index: f.index, family: f.family.clone(), data: base64::engine::general_purpose::STANDARD.encode(bytes) });
            }
        }
    }
    p
}

pub fn write(path: &Path, p: &Profile) -> Result<(), String> {
    let text = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    storage::write_atomic(path, text.as_bytes())
}

pub fn read(path: &Path) -> Result<Profile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let p: Profile = serde_json::from_str(&text).map_err(|e| format!("Not a CalculatorCraft profile: {e}"))?;
    if p.app != "CalculatorCraft" {
        return Err("Not a CalculatorCraft profile".into());
    }
    Ok(p)
}

/// One-line description of what a profile holds.
pub fn summary(p: &Profile) -> String {
    let mut parts = Vec::new();
    if let Some(s) = &p.settings {
        parts.push(format!("settings, {} tabs, {} saved themes", s.tabs.len(), s.saved_themes.len()));
    }
    if let Some(h) = &p.history {
        parts.push(format!("{} history entries, {} saved numbers", h.history.len(), h.saved.len()));
    }
    if let Some(r) = &p.rates {
        if !r.is_empty() {
            parts.push("currency rates".into());
        }
    }
    if !p.fonts.is_empty() {
        parts.push(format!("{} font file(s)", p.fonts.len()));
    }
    format!("Made {} with CalculatorCraft {}: {}", p.created, p.app_version, parts.join(", "))
}

/// Write the embedded fonts into the data folder and point the settings at them.
pub fn unpack_fonts(p: &Profile, s: &mut Settings) {
    let dir = storage::data_dir().join("fonts");
    let _ = std::fs::create_dir_all(&dir);
    for f in &p.fonts {
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&f.data) else { continue };
        let safe: String = f.file_name.chars().filter(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ')).collect();
        let target = dir.join(if safe.is_empty() { format!("{}.ttf", f.role) } else { safe });
        if std::fs::write(&target, bytes).is_ok() {
            let choice = FontChoice { family: f.family.clone(), path: target.to_string_lossy().to_string(), index: f.index };
            match f.role.as_str() {
                "ui" => s.fonts.ui = choice,
                "display" => s.fonts.display = choice,
                _ => {}
            }
        }
    }
    // A font file that does not exist here (and was not embedded) falls back to the built-in one.
    for f in [&mut s.fonts.ui, &mut s.fonts.display] {
        if !f.is_builtin() && !Path::new(&f.path).exists() {
            *f = FontChoice::default();
        }
    }
}

pub fn backups_dir() -> PathBuf {
    storage::data_dir().join("backups")
}

/// Save the current profile before an import or reset; keeps the last 10.
pub fn auto_backup(s: &Settings, store: &Store, rates: &Rates, why: &str) -> Result<PathBuf, String> {
    let dir = backups_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("{}-{}.{EXTENSION}", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"), why);
    let path = dir.join(name);
    write(&path, &build(s, store, rates, ExportOptions { history: true, rates: true, fonts: false }))?;
    let mut all = list_backups();
    while all.len() > 10 {
        let _ = std::fs::remove_file(all.remove(all.len() - 1));
    }
    Ok(path)
}

/// Newest first.
pub fn list_backups() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(backups_dir())
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == EXTENSION)).collect())
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut store = Store::default();
        store.add_history("1+1", 2.0, 100);
        let p = build(&Settings::default(), &store, &Rates::default(), ExportOptions::default());
        let text = serde_json::to_string(&p).unwrap();
        let back: Profile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.history.unwrap().history.len(), 1);
        assert_eq!(back.settings.unwrap(), Settings::default());
    }
}
