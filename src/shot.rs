//! Debug builds only: pictures of the window for the README.
//!
//! `CALCULATORCRAFT_SCREENSHOT=<file.png>` saves the window as a PNG (with its
//! transparent corners) about 1.5 s after the start, then closes the app.
//! `CALCULATORCRAFT_SCREENSHOT_INPUT=<expression>` is typed and calculated first.
//! `CALCULATORCRAFT_SCREENSHOT_PAGE=<settings section>` (e.g. `Text`) shows that page of
//! Settings instead of the calculator.
//! `CALCULATORCRAFT_SCREENSHOT_LOOK=<file.json>` sets up a look first (see [`apply_look`]).
//! `tools/screenshots.ps1` uses them to make docs/screenshots from tools/looks.

use crate::history::Store;
use crate::layout::{ElemStyle, Element, ElementKind};
use crate::rates::Rates;
use crate::settings::Settings;
use eframe::egui::{self, ColorImage, ViewportCommand};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn look_file() -> Option<Value> {
    let path = std::env::var_os("CALCULATORCRAFT_SCREENSHOT_LOOK")?;
    let text = std::fs::read_to_string(&path).map_err(|e| eprintln!("{}: {e}", PathBuf::from(&path).display())).ok()?;
    serde_json::from_str(&text).map_err(|e| eprintln!("{}: {e}", PathBuf::from(&path).display())).ok()
}

/// Objects merge key by key; anything else replaces.
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}

/// One layout key: `[name, x, y, w, h]` or `[name, x, y, w, h, style]`. The name is
/// "Display", a digit ("7"), an action ("Clear", "Equals"…) or an action object
/// (`{"Func": "sin"}`).
fn element(id: u64, key: &Value) -> Result<Element, String> {
    let a = key.as_array().ok_or("a key must be [name, x, y, w, h]")?;
    let num = |i: usize| a.get(i).and_then(Value::as_f64).map(|v| v as f32).ok_or(format!("{key}: number {i} missing"));
    let kind = match &a[0] {
        Value::String(n) if n == "Display" => json!("Display"),
        Value::String(n) if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => json!({ "Button": { "Digit": n.parse::<u8>().unwrap() } }),
        Value::String(n) if n == "00" => json!({ "Button": "DoubleZero" }),
        other => json!({ "Button": other }),
    };
    let kind: ElementKind = serde_json::from_value(kind).map_err(|e| format!("{key}: {e}"))?;
    let style: ElemStyle = match a.get(5) {
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("{key}: {e}"))?,
        None => ElemStyle::default(),
    };
    Ok(Element { id, kind, rect: [num(1)?, num(2)?, num(3)?, num(4)?], style })
}

/// Set up the look in `CALCULATORCRAFT_SCREENSHOT_LOOK` (a JSON file):
/// - `settings`: merged over the profile (don't put `tabs` here);
/// - `tabs`: the tabs to show, in order, the first one open (e.g. `["Basic", "Quick"]`);
/// - `layout`: `{"cols", "rows", "keys": [...]}` for the open tab (see [`element`]);
/// - `window`: the open tab's window size in points;
/// - `store`: history and saved numbers (`time` ≤ 0 = seconds before now);
/// - `rates: "update"`: download today's rates first.
pub fn apply_look(s: &mut Settings, store: &mut Store, rates: &mut Rates) {
    let Some(look) = look_file() else { return };
    look_settings(&look, s);
    look_data(&look, store, rates);
}

/// Only the settings part of the look (main uses it for the window's first size).
pub fn apply_look_settings(s: &mut Settings) {
    if let Some(look) = look_file() {
        look_settings(&look, s);
    }
}

fn look_settings(look: &Value, s: &mut Settings) {
    if let Some(patch) = look.get("settings") {
        let mut v = serde_json::to_value(&*s).unwrap_or(Value::Null);
        merge(&mut v, patch);
        match serde_json::from_value(v) {
            Ok(new) => *s = new,
            Err(e) => eprintln!("look settings: {e}"),
        }
    }
    if let Some(names) = look.get("tabs").and_then(Value::as_array) {
        let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
        let rank = |t: &crate::settings::TabConfig| names.iter().position(|n| *n == format!("{:?}", t.kind)).unwrap_or(usize::MAX);
        s.tabs.sort_by_key(rank);
        for t in &mut s.tabs {
            t.visible = rank(t) != usize::MAX;
        }
        if let Some(first) = s.tabs.first().filter(|t| t.visible) {
            s.active_tab = first.id;
        }
    }
    let active = s.active_tab;
    if let Some(tab) = s.tab_mut(active) {
        if let Some(l) = look.get("layout") {
            let keys = l.get("keys").and_then(Value::as_array).cloned().unwrap_or_default();
            let elements: Result<Vec<Element>, String> = keys.iter().enumerate().map(|(i, k)| element(i as u64 + 1, k)).collect();
            match elements {
                Ok(elements) => {
                    tab.layout.cols = l.get("cols").and_then(Value::as_f64).unwrap_or(4.0) as f32;
                    tab.layout.rows = l.get("rows").and_then(Value::as_f64).unwrap_or(7.0) as f32;
                    tab.layout.elements = elements;
                }
                Err(e) => eprintln!("look layout: {e}"),
            }
        }
        if let Some(w) = look.get("window").and_then(|w| serde_json::from_value::<[f32; 2]>(w.clone()).ok()) {
            tab.window = Some(w);
        }
    }
}

fn look_data(look: &Value, store: &mut Store, rates: &mut Rates) {
    if let Some(v) = look.get("store") {
        match serde_json::from_value::<Store>(v.clone()) {
            Ok(mut new) => {
                let now = chrono::Local::now().timestamp();
                for h in &mut new.history {
                    if h.time <= 0 {
                        h.time += now;
                    }
                }
                for n in &mut new.saved {
                    if n.time <= 0 {
                        n.time += now;
                    }
                }
                new.next_id = new.history.iter().map(|h| h.id).chain(new.saved.iter().map(|n| n.id)).max().unwrap_or(0) + 1;
                *store = new;
            }
            Err(e) => eprintln!("look store: {e}"),
        }
    }
    if look.get("rates").and_then(Value::as_str) == Some("update") {
        match crate::rates::fetch(rates) {
            Ok((new, _)) => *rates = new,
            Err(e) => eprintln!("rates: {e}"),
        }
    }
}

pub struct Shot {
    path: PathBuf,
    input: Option<String>,
    page: Option<String>,
    start: Option<f64>,
    asked: bool,
    image: Arc<Mutex<Option<Arc<ColorImage>>>>,
}

impl Shot {
    pub fn from_env() -> Option<Self> {
        let path = std::env::var_os("CALCULATORCRAFT_SCREENSHOT")?;
        let look = look_file();
        let from_look = |key: &str| look.as_ref().and_then(|l| l.get(key)).and_then(Value::as_str).map(str::to_string);
        let var = |name: &str, key: &str| std::env::var(name).ok().filter(|s| !s.is_empty()).or_else(|| from_look(key));
        let (input, page) = (var("CALCULATORCRAFT_SCREENSHOT_INPUT", "input"), var("CALCULATORCRAFT_SCREENSHOT_PAGE", "page"));
        Some(Self { path: path.into(), input, page, start: None, asked: false, image: Arc::default() })
    }

    /// The Settings section to show, once.
    pub fn take_page(&mut self) -> Option<String> {
        self.page.take()
    }

    /// Call once a frame. Gives the expression to type, once, on the first frame.
    pub fn frame(&mut self, ctx: &egui::Context) -> Option<String> {
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        ctx.request_repaint();
        let image = self.image.lock().ok().and_then(|mut i| i.take());
        if let Some(image) = image {
            if let Err(e) = std::fs::write(&self.path, png(&image)) {
                eprintln!("{}: {e}", self.path.display());
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if !self.asked && now - start > 1.5 {
            self.asked = true;
            let slot = self.image.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(image);
                }
            });
        }
        self.input.take()
    }
}

/// An RGBA PNG. Uncompressed (stored deflate blocks): small code, no extra crate.
fn png(img: &ColorImage) -> Vec<u8> {
    let [w, h] = img.resolution();
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for row in img.pixels().chunks(w.max(1)) {
        raw.push(0);
        for c in row {
            raw.extend_from_slice(&c.to_srgba_unmultiplied());
        }
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        let n = b.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut a, mut s) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        s = (s + a) % 65521;
    }
    z.extend_from_slice(&((s << 16) | a).to_be_bytes());

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    #[test]
    fn png_layout() {
        // Every PNG ends with the same IEND chunk.
        let img = ColorImage::new([3, 2], vec![Color32::from_rgb(10, 20, 30); 6]);
        let data = png(&img);
        assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(data.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));
        assert_eq!(&data[16..24], &[0, 0, 0, 3, 0, 0, 0, 2]);
    }
}
