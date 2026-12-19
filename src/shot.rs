//! Debug builds only: pictures of the window for the README.
//!
//! `CALCULATORCRAFT_SCREENSHOT=<file.png>` saves the window as a PNG (with its
//! transparent corners) about 1.5 s after the start, then closes the app.
//! `CALCULATORCRAFT_SCREENSHOT_INPUT=<expression>` is typed and calculated first.
//! `CALCULATORCRAFT_SCREENSHOT_PAGE=<settings section>` (e.g. `Text`) shows that page of
//! Settings instead of the calculator.
//! `tools/screenshots.ps1` uses both to make docs/screenshots.

use eframe::egui::{self, ColorImage, ViewportCommand};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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
        let var = |name: &str| std::env::var(name).ok().filter(|s| !s.is_empty());
        let (input, page) = (var("CALCULATORCRAFT_SCREENSHOT_INPUT"), var("CALCULATORCRAFT_SCREENSHOT_PAGE"));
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
