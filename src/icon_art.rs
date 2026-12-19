//! The CalculatorCraft icon, drawn in code, in BrowserCraft's style: its badger mark as
//! a plain silhouette (white for a dark taskbar, black for a light one) with a badge
//! holding a digit, so it reads as a calculator. Used for the window icon, the exe's icon (build.rs) and
//! the installer. Plain std only, because build scripts and the installer include this
//! file with #[path].

/// BrowserCraft's badger (assets/icon.svg there), in its 623.6 × 623.6 design units.
const BADGER: [&[(f32, f32)]; 7] = [
    &[(65.9, 123.0), (61.2, 179.9), (75.5, 224.5), (102.8, 203.5), (111.9, 169.8), (149.8, 182.6), (208.4, 189.0), (151.8, 144.8)],
    &[(197.7, 329.6), (187.7, 345.6), (192.5, 364.0), (220.1, 385.0), (252.6, 381.2), (251.1, 366.4), (232.2, 338.8)],
    &[(95.4, 233.6), (54.2, 280.7), (5.8, 307.9), (25.4, 325.7), (0.0, 344.5), (30.9, 358.9), (22.2, 373.3), (65.9, 410.4), (144.6, 428.2), (196.2, 456.1), (237.5, 507.5), (234.8, 474.2), (194.5, 385.0), (174.2, 373.3), (165.1, 302.0)],
    &[(557.7, 123.0), (562.4, 179.9), (548.1, 224.5), (520.8, 203.5), (511.7, 169.8), (473.8, 182.6), (415.2, 189.0), (471.8, 144.8)],
    &[(311.8, 155.7), (380.2, 168.6), (345.7, 223.7), (362.8, 327.5), (337.6, 421.0), (358.1, 464.2), (340.5, 492.9), (368.3, 523.6), (356.9, 554.8), (352.3, 530.8), (331.1, 509.7), (311.8, 509.7), (292.5, 509.7), (271.3, 530.8), (266.8, 554.8), (255.3, 523.6), (283.2, 492.9), (265.6, 464.2), (286.0, 421.0), (260.9, 327.5), (277.9, 223.7), (243.4, 168.6)],
    &[(425.9, 329.6), (435.9, 345.6), (431.1, 364.0), (403.5, 385.0), (371.0, 381.2), (372.5, 366.4), (391.5, 338.8)],
    &[(528.2, 233.6), (569.5, 280.7), (617.8, 307.9), (598.2, 325.7), (623.6, 344.5), (592.7, 358.9), (601.4, 373.3), (557.8, 410.4), (479.0, 428.2), (427.4, 456.1), (386.1, 507.5), (388.8, 474.2), (429.1, 385.0), (449.4, 373.3), (458.6, 302.0)],
];
const BADGER_VIEW: f32 = 623.622;

/// Where the badger sits in the 0..1 icon square, and the badge with the digit.
const MARK_X: f32 = 0.02;
const MARK_Y: f32 = -0.17;
const MARK_SIZE: f32 = 0.96;
const BADGE: (f32, f32, f32) = (0.54, 0.54, 0.44); // left, top, size
const GAP: f32 = 0.05; // see-through ring between the badge and the badger

fn in_poly(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn in_round_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    let cx = x.clamp(x0 + r, x1 - r);
    let cy = y.clamp(y0 + r, y1 - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// The "7" of the app's default font (egui's Ubuntu Light), made bold: its outline
/// grown by 35 units on every side. Font units, y up; box (34, -35) .. (525, 728).
const SEVEN: &[(f32, f32)] = &[(136.9, -35.0), (144.4, 46.4), (155.4, 114.4), (171.6, 184.9), (199.5, 278.6), (233.1, 369.2), (271.0, 454.7), (312.1, 533.3), (352.1, 598.0), (34.0, 598.0), (34.0, 728.0), (525.0, 728.0), (525.0, 622.7), (500.7, 591.9), (474.2, 553.8), (445.7, 507.7), (416.8, 455.6), (389.1, 398.6), (371.3, 357.9), (346.2, 294.0), (331.0, 249.7), (310.3, 180.8), (293.8, 111.5), (283.0, 43.0), (276.4, -35.0)];
const SEVEN_BOX: (f32, f32, f32, f32) = (34.0, -35.0, 525.0, 728.0);

/// The digit cut out of the badge.
fn in_digit(x: f32, y: f32) -> bool {
    let (bx, by, b) = BADGE;
    let (gx0, gy0, gx1, gy1) = SEVEN_BOX;
    let h = 0.68 * b;
    let s = h / (gy1 - gy0); // icon units per font unit
    let w = (gx1 - gx0) * s;
    let (x0, y0) = (bx + (b - w) / 2.0, by + (b - h) / 2.0);
    let u = gx0 + (x - x0) / s;
    let v = gy1 - (y - y0) / s;
    in_poly(SEVEN, u, v)
}

/// Is the point (0..1 square) part of the mark?
fn covered(x: f32, y: f32) -> bool {
    let (bx, by, b) = BADGE;
    let r = b * 0.28;
    if in_round_rect(x, y, bx, by, bx + b, by + b, r) {
        return !in_digit(x, y);
    }
    if in_round_rect(x, y, bx - GAP, by - GAP, bx + b + GAP, by + b + GAP, r + GAP) {
        return false;
    }
    let k = BADGER_VIEW / MARK_SIZE;
    let (u, v) = ((x - MARK_X) * k, (y - MARK_Y) * k);
    BADGER.iter().any(|p| in_poly(p, u, v))
}

/// How much of each pixel the mark covers (0..1), smoothed edges.
fn coverage(size: u32) -> Vec<f32> {
    let ss: u32 = if size > 64 { 3 } else { 4 };
    let n = size as usize;
    let mut out = vec![0f32; n * n];
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0u32;
            for sy in 0..ss {
                for sx in 0..ss {
                    let x = (px as f32 + (sx as f32 + 0.5) / ss as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / ss as f32) / size as f32;
                    if covered(x, y) {
                        hits += 1;
                    }
                }
            }
            out[py as usize * n + px as usize] = hits as f32 / (ss * ss) as f32;
        }
    }
    out
}

fn paint(cov: &[f32], rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity(cov.len() * 4);
    for &c in cov {
        out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], (c * 255.0).round() as u8]);
    }
    out
}

/// RGBA pixels (straight alpha) of the icon at `size` × `size`: a white mark, or a
/// black one for a light taskbar.
#[allow(dead_code)]
pub fn rgba(size: u32, light_taskbar: bool) -> Vec<u8> {
    paint(&coverage(size), if light_taskbar { [0, 0, 0] } else { [255, 255, 255] })
}

/// Sizes in the exe's icon.
#[allow(dead_code)]
pub const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// A compiled Windows resource file (.res) for the linker, like BrowserCraft's: icon
/// group 1 = white mark (dark Windows theme, also the file's icon), group 2 = black
/// (light theme). The images are 32-bit bitmaps, so no PNG encoder is needed.
#[allow(dead_code)]
pub fn icon_res() -> Vec<u8> {
    fn entry(out: &mut Vec<u8>, typ: u16, name: u16, flags: u16, data: &[u8]) {
        let p32 = |o: &mut Vec<u8>, v: u32| o.extend_from_slice(&v.to_le_bytes());
        let p16 = |o: &mut Vec<u8>, v: u16| o.extend_from_slice(&v.to_le_bytes());
        p32(out, data.len() as u32); // DataSize
        p32(out, 32); // HeaderSize
        p16(out, 0xFFFF);
        p16(out, typ);
        p16(out, 0xFFFF);
        p16(out, name);
        p32(out, 0); // DataVersion
        p16(out, flags); // MemoryFlags
        p16(out, 0x0409); // LanguageId
        p32(out, 0); // Version
        p32(out, 0); // Characteristics
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    fn bitmap(size: u32, px: &[u8]) -> Vec<u8> {
        let n = size as usize;
        let mask_row = n.div_ceil(32) * 4;
        let mut d = Vec::with_capacity(40 + n * n * 4 + mask_row * n);
        for v in [40u32, size, size * 2] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&1u16.to_le_bytes()); // planes
        d.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        for v in [0u32, (n * n * 4 + mask_row * n) as u32, 0, 0, 0, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        // Rows bottom-up, BGRA.
        for y in (0..n).rev() {
            for x in 0..n {
                let i = (y * n + x) * 4;
                d.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        // AND mask: all zero (the alpha channel does the work).
        d.extend(std::iter::repeat_n(0u8, mask_row * n));
        d
    }
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, &[]); // the mandatory empty first entry
    let covs: Vec<Vec<f32>> = ICON_SIZES.iter().map(|&s| coverage(s)).collect();
    for (gid, rgb, first) in [(1u16, [255u8, 255, 255], 1u16), (2, [0, 0, 0], 101)] {
        let mut group = vec![0u8, 0, 1, 0];
        group.extend_from_slice(&(ICON_SIZES.len() as u16).to_le_bytes());
        for (k, &size) in ICON_SIZES.iter().enumerate() {
            let img = bitmap(size, &paint(&covs[k], rgb));
            let id = first + k as u16;
            entry(&mut out, 3, id, 0x1010, &img); // RT_ICON
            let dim = if size >= 256 { 0 } else { size as u8 };
            group.extend_from_slice(&[dim, dim, 0, 0]);
            group.extend_from_slice(&1u16.to_le_bytes());
            group.extend_from_slice(&32u16.to_le_bytes());
            group.extend_from_slice(&(img.len() as u32).to_le_bytes());
            group.extend_from_slice(&id.to_le_bytes());
        }
        entry(&mut out, 14, gid, 0x1030, &group); // RT_GROUP_ICON
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_shape() {
        let (bx, by, b) = BADGE;
        // The badge is solid, with the digit cut out of it.
        assert!(covered(bx + 0.1 * b, by + 0.9 * b));
        let h = 0.68 * b;
        let top = by + (b - h) / 2.0;
        assert!(!covered(bx + b / 2.0, top + 0.04 * b), "top bar of the 7");
        assert!(covered(bx + 0.2 * b, top + h - 0.05 * b), "left of the 7's foot");
        // A see-through ring around the badge, and empty corners.
        assert!(!covered(bx - GAP / 2.0, by + b / 2.0));
        assert!(!covered(0.99, 0.01));
        assert!(!covered(0.01, 0.99));
        // The badger's forehead stripe.
        let k = MARK_SIZE / BADGER_VIEW;
        assert!(covered(MARK_X + 311.8 * k, MARK_Y + 300.0 * k));
        // Both colours, same shape.
        let (white, black) = (rgba(32, false), rgba(32, true));
        assert_eq!(white.len(), 32 * 32 * 4);
        assert!(white.chunks(4).zip(black.chunks(4)).all(|(a, b)| a[3] == b[3] && (a[3] == 0 || (a[0] == 255 && b[0] == 0))));
        // Optional: ICON_DUMP=<folder> writes the icon as .pgm files to look at.
        if let Some(dir) = std::env::var_os("ICON_DUMP") {
            for size in [256u32, 48, 32, 24, 16] {
                let cov = coverage(size);
                let mut f = format!("P5 {size} {size} 255\n").into_bytes();
                f.extend(cov.iter().map(|c| (c * 255.0).round() as u8));
                std::fs::write(std::path::Path::new(&dir).join(format!("icon{size}.pgm")), f).unwrap();
            }
        }
    }

    #[test]
    fn res_has_both_groups() {
        let res = icon_res();
        // Two RT_GROUP_ICON entries (type 14), ids 1 and 2.
        let groups = res.windows(8).filter(|w| w[0..4] == [0xFF, 0xFF, 14, 0] && w[4..6] == [0xFF, 0xFF]).count();
        assert_eq!(groups, 2);
    }
}
