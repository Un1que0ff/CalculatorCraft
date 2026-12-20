//! Fonts: the installed system fonts (listed on a background thread), the font of
//! the whole app, a separate font for the display and buttons, and the icon fonts.

use crate::settings::{FontChoice, FontSettings};
use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};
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
    centre_glyphs(&mut defs);
    (defs, error)
}

/// A face's line box and the middle of a glyph's ink, in units of the font size.
struct Lines {
    ascent: f32,
    height: f32,
    /// Middle of the glyph's ink above the baseline.
    mid: f32,
}

fn lines(fd: &FontData, glyph: char) -> Option<Lines> {
    let font = FontRef::from_index((*fd.font).as_ref(), fd.index).ok()?;
    // The same metrics egui reads.
    let m = font.metrics(Size::unscaled(), LocationRef::default());
    let em = m.units_per_em as f32;
    if em <= 0.0 {
        return None;
    }
    let mid = font
        .charmap()
        .map(glyph)
        .and_then(|g| font.glyph_metrics(Size::unscaled(), LocationRef::default()).bounds(g))
        .filter(|b| b.y_max > b.y_min)
        .map(|b| (b.y_min + b.y_max) / 2.0)
        .or(m.cap_height.map(|c| c / 2.0))?;
    let k = fd.tweak.scale / em;
    Some(Lines { ascent: m.ascent * k, height: (m.ascent - m.descent + m.leading) * k, mid: mid * k })
}

/// How far down a glyph has to move so its middle is on the middle of `main`'s line box
/// (every glyph of a family sits on its main face's baseline), as a share of the size.
fn shift(main: &Lines, glyph_mid: f32) -> f32 {
    main.height / 2.0 - main.ascent + glyph_mid
}

fn tweak_y(defs: &mut FontDefinitions, face: &str, f: impl FnOnce(&mut egui::FontTweak)) {
    if let Some(fd) = defs.font_data.get_mut(face) {
        f(&mut Arc::make_mut(fd).tweak);
    }
}

/// egui centres a text's line box, not its letters. With a tall line gap (Calibri,
/// Bahnschrift) every button, chip, tab and field label sits high, and the icons with it:
/// Phosphor's icon families take their baseline from the interface font. Move the glyphs
/// (only where they are drawn: sizes and layout stay) so capitals, digits and icons have
/// their middle on the middle of the line, in any font.
fn centre_glyphs(defs: &mut FontDefinitions) {
    let icon_faces: Vec<String> = defs.font_data.keys().filter(|k| *k == "phosphor" || k.starts_with("ph-")).cloned().collect();
    let square = crate::widgets::icon_char("square").unwrap_or('\u{E464}');
    let Some(icon) = defs.font_data.get("phosphor").and_then(|fd| lines(fd, square)) else { return };
    let first = |defs: &FontDefinitions, fam: &FontFamily| defs.families.get(fam).and_then(|l| l.first().cloned());

    // The interface: its main face, the faces it falls back to (by the same amount, to keep
    // one baseline) and every icon style.
    let Some(ui_face) = first(defs, &FontFamily::Proportional) else { return };
    let Some(ui) = defs.font_data.get(&ui_face).and_then(|fd| lines(fd, 'H')) else { return };
    let text = shift(&ui, ui.mid);
    let fallbacks: Vec<String> = defs.families[&FontFamily::Proportional].iter().skip(1).filter(|n| !icon_faces.contains(n)).cloned().collect();
    for face in std::iter::once(&ui_face).chain(&fallbacks) {
        tweak_y(defs, face, |t| t.y_offset_factor += text / t.scale);
    }
    for face in &icon_faces {
        tweak_y(defs, face, |t| t.y_offset_factor = shift(&ui, icon.mid) / t.scale);
    }

    // The display, when it has a font of its own: digits in the middle, and its own copy of
    // the icons (on its baseline).
    let display = display_family();
    let Some(d_face) = first(defs, &display).filter(|f| *f != ui_face) else { return };
    let Some(d) = defs.font_data.get(&d_face).and_then(|fd| lines(fd, '0')) else { return };
    tweak_y(defs, &d_face, |t| t.y_offset_factor += shift(&d, d.mid) / t.scale);
    if let Some(mut fd) = defs.font_data.get("phosphor").map(|fd| (**fd).clone()) {
        fd.tweak.y_offset_factor = shift(&d, icon.mid) / fd.tweak.scale;
        defs.font_data.insert("phosphor-display".into(), Arc::new(fd));
        if let Some(list) = defs.families.get_mut(&display) {
            for name in list.iter_mut().filter(|n| *n == "phosphor") {
                *name = "phosphor-display".into();
            }
        }
    }
}

pub fn apply(ctx: &egui::Context, f: &FontSettings) -> Option<String> {
    let (defs, err) = definitions(f);
    ctx.set_fonts(defs);
    err
}

pub fn display_family() -> FontFamily {
    FontFamily::Name(DISPLAY_FAMILY.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Color32, FontId};

    /// Capitals, digits and icons have their middle on the middle of the line box (where
    /// egui centres text in buttons and chips) in fonts with very different line gaps.
    #[test]
    fn letters_digits_and_icons_sit_in_the_middle() {
        let copy = crate::widgets::icon_char("copy").unwrap().to_string();
        let backspace = crate::widgets::icon_char("backspace").unwrap().to_string();
        for (family, path) in [("", ""), ("Calibri", r"C:\Windows\Fonts\calibri.ttf"), ("Segoe UI", r"C:\Windows\Fonts\segoeui.ttf"), ("Bahnschrift", r"C:\Windows\Fonts\bahnschrift.ttf")] {
            if !path.is_empty() && !std::path::Path::new(path).exists() {
                continue;
            }
            let choice = FontChoice { family: family.into(), path: path.into(), index: 0 };
            // The same font for both, then a different display font.
            for display in [choice.clone(), FontChoice { family: "Bahnschrift".into(), path: r"C:\Windows\Fonts\bahnschrift.ttf".into(), index: 0 }] {
                if !display.is_builtin() && !std::path::Path::new(&display.path).exists() {
                    continue;
                }
                let f = FontSettings { ui: choice.clone(), display, ..Default::default() };
                let (defs, err) = definitions(&f);
                assert!(err.is_none(), "{err:?}");
                let mut fonts = egui::epaint::text::Fonts::new(Default::default(), defs);
                let mut view = fonts.with_pixels_per_point(1.0);
                for (fam, text) in [
                    (FontFamily::Proportional, "HELLO".to_string()),
                    (FontFamily::Proportional, copy.clone()),
                    (FontFamily::Name("ph-regular".into()), copy.clone()),
                    (FontFamily::Name("ph-bold".into()), backspace.clone()),
                    (FontFamily::Name("ph-fill".into()), copy.clone()),
                    (display_family(), "0123456789".to_string()),
                    (display_family(), copy.clone()),
                ] {
                    let g = view.layout_no_wrap(text.clone(), FontId::new(100.0, fam.clone()), Color32::WHITE);
                    let ink = crate::view::ink_rect(&g).unwrap();
                    let off = ink.center().y - g.size().y / 2.0;
                    assert!(off.abs() <= 1.5, "{family:?} {fam:?} {text:?}: {off:+.1} off the middle of a {:.0} line", g.size().y);
                }
            }
        }
    }
}
