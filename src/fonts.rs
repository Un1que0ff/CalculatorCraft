//! Fonts: the installed system fonts (listed on a background thread), the font of
//! the whole app, a separate font for the display and buttons, and the icon fonts.

use crate::settings::{FontChoice, FontSettings};
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::sync::{Arc, Mutex};

pub const DISPLAY_FAMILY: &str = "display";

#[derive(Clone, Debug)]
pub struct FamilyInfo {
    pub name: String,
    pub path: String,
    pub index: u32,
    pub monospace: bool,
}

/// The list of installed fonts, filled in by a background thread.
#[derive(Clone, Default)]
pub struct FontList {
    inner: Arc<Mutex<Option<Vec<FamilyInfo>>>>,
    started: Arc<Mutex<bool>>,
}

impl FontList {
    /// Start scanning (once). Calls `done` when finished (to repaint).
    pub fn start(&self, done: impl FnOnce() + Send + 'static) {
        let mut started = self.started.lock().unwrap();
        if *started {
            return;
        }
        *started = true;
        let inner = self.inner.clone();
        std::thread::spawn(move || {
            let list = scan();
            *inner.lock().unwrap() = Some(list);
            done();
        });
    }
    pub fn get(&self) -> Option<Vec<FamilyInfo>> {
        self.inner.lock().unwrap().clone()
    }
}

/// One regular face per family, sorted by name.
pub fn scan() -> Vec<FamilyInfo> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut best: std::collections::BTreeMap<String, (i32, FamilyInfo)> = std::collections::BTreeMap::new();
    for face in db.faces() {
        let Some((name, _)) = face.families.first() else { continue };
        let path = match &face.source {
            fontdb::Source::File(p) => p.to_string_lossy().to_string(),
            fontdb::Source::SharedFile(p, _) => p.to_string_lossy().to_string(),
            _ => continue,
        };
        let lower = path.to_ascii_lowercase();
        if !(lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc") || lower.ends_with(".otc")) {
            continue;
        }
        // Prefer the regular upright face of a family.
        let score = (face.weight.0 as i32 - 400).abs() + if face.style == fontdb::Style::Normal { 0 } else { 1000 } + if face.stretch == fontdb::Stretch::Normal { 0 } else { 500 };
        let info = FamilyInfo { name: name.clone(), path, index: face.index, monospace: face.monospaced };
        match best.get(name) {
            Some((s, _)) if *s <= score => {}
            _ => {
                best.insert(name.clone(), (score, info));
            }
        }
    }
    let mut out: Vec<FamilyInfo> = best.into_values().map(|(_, i)| i).collect();
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

fn load(choice: &FontChoice) -> Option<FontData> {
    if choice.is_builtin() {
        return None;
    }
    let bytes = std::fs::read(&choice.path).ok()?;
    let mut fd = FontData::from_owned(bytes);
    fd.index = choice.index;
    Some(fd)
}

/// Build the font set: chosen fonts first, egui's fonts as fallback, then the icons.
/// Returns an error text for a font file that could not be read.
pub fn definitions(f: &FontSettings) -> (FontDefinitions, Option<String>) {
    let mut defs = FontDefinitions::default();
    let mut error = None;
    if let Some(fd) = load(&f.ui) {
        defs.font_data.insert("ui-font".into(), Arc::new(fd));
        if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "ui-font".into());
        }
    } else if !f.ui.is_builtin() {
        error = Some(format!("Could not read the font {}", f.ui.path));
    }
    let mut display = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(fd) = load(&f.display) {
        defs.font_data.insert("display-font".into(), Arc::new(fd));
        display.insert(0, "display-font".into());
    } else if !f.display.is_builtin() {
        error = Some(format!("Could not read the font {}", f.display.path));
    }
    defs.families.insert(FontFamily::Name(DISPLAY_FAMILY.into()), display);

    // Icons: the regular style also works inside ordinary text.
    egui_phosphor::add_to_fonts(&mut defs, egui_phosphor::Variant::Regular);
    for (name, v) in [
        ("ph-regular", egui_phosphor::Variant::Regular),
        ("ph-bold", egui_phosphor::Variant::Bold),
        ("ph-fill", egui_phosphor::Variant::Fill),
        ("ph-light", egui_phosphor::Variant::Light),
        ("ph-thin", egui_phosphor::Variant::Thin),
    ] {
        egui_phosphor::add_font_bytes_as_family(&mut defs, name, v.font_bytes());
    }
    // Icons inside the display font too.
    if let Some(list) = defs.families.get_mut(&FontFamily::Name(DISPLAY_FAMILY.into())) {
        if !list.iter().any(|n| n == "phosphor") {
            list.push("phosphor".into());
        }
    }
    (defs, error)
}

pub fn apply(ctx: &egui::Context, f: &FontSettings) -> Option<String> {
    let (defs, err) = definitions(f);
    ctx.set_fonts(defs);
    err
}

pub fn display_family() -> FontFamily {
    FontFamily::Name(DISPLAY_FAMILY.into())
}
