//! Painting the calculator: element rectangles, buttons and the display.

use crate::calc::Calc;
use crate::fonts::display_family;
use crate::format::{self, NumFormat, Precision, pretty_expr};
use crate::layout::{Action, ButtonRole, ElementKind, LabelCtx, Layout};
use crate::layout::Element;
use crate::settings::{Overflow, Settings};
use crate::shapes::{self, CornerStyle};
use crate::theme::{Palette, mix};
use crate::widgets::{icon_char, icon_family};
use eframe::egui::{self, Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, pos2, vec2};

/// The area a layout is drawn in, minus the outer margin.
pub fn element_rect(area: Rect, layout: &Layout, rect: [f32; 4], gap: f32) -> Rect {
    let inner = area.shrink(gap / 2.0);
    let ux = inner.width() / layout.cols;
    let uy = inner.height() / layout.rows;
    let [x, y, w, h] = rect;
    let cell = Rect::from_min_size(pos2(inner.left() + x * ux, inner.top() + y * uy), vec2(w * ux, h * uy));
    let r = cell.shrink(gap / 2.0);
    if r.width() < 1.0 || r.height() < 1.0 { Rect::from_center_size(cell.center(), vec2(cell.width().max(1.0), cell.height().max(1.0))) } else { r }
}

/// Grid unit size in pixels.
pub fn units(area: Rect, layout: &Layout, gap: f32) -> egui::Vec2 {
    let inner = area.shrink(gap / 2.0);
    vec2(inner.width() / layout.cols, inner.height() / layout.rows)
}

pub fn role_colors(p: &Palette, role: ButtonRole) -> (Color32, Color32) {
    match role {
        ButtonRole::Digit => p.digit,
        ButtonRole::Operator => p.operator,
        ButtonRole::Function => p.function,
        ButtonRole::Equals => p.equals,
        ButtonRole::Clear => p.clear,
        ButtonRole::Tool => p.tool,
    }
}

pub fn label_ctx(s: &Settings, calc: &Calc) -> LabelCtx {
    LabelCtx { decimal: s.display.decimal, precision: s.display.precision, angle: calc.angle }
}

/// Font size so `text` fits `max_w`, starting from `size`.
fn fit_size(painter: &Painter, text: &str, family: egui::FontFamily, size: f32, max_w: f32, min: f32) -> f32 {
    if text.is_empty() {
        return size;
    }
    let w = painter.layout_no_wrap(text.to_string(), FontId::new(size, family), Color32::WHITE).size().x;
    if w <= max_w || w <= 0.0 { size } else { (size * max_w / w * 0.98).max(min) }
}

/// The drawn part of the letters (not the line box), relative to the galley's top-left.
pub(crate) fn ink_rect(galley: &Galley) -> Option<Rect> {
    let mut out: Option<Rect> = None;
    for placed in &galley.rows {
        for g in &placed.row.glyphs {
            if g.uv_rect.is_nothing() {
                continue;
            }
            let r = Rect::from_min_size(placed.pos + g.pos.to_vec2() + g.uv_rect.offset, g.uv_rect.size);
            out = Some(out.map_or(r, |o| o.union(r)));
        }
    }
    out
}

/// How far below the line box's middle the digits' middle is, in this font. egui centres
/// the line box, so a font with a big descent or line gap puts the digits high.
fn digit_offset(painter: &Painter, font: &FontId) -> f32 {
    // All ten: in fonts with old-style figures the digits have different heights.
    let digits = painter.layout_no_wrap("0123456789".into(), font.clone(), Color32::WHITE);
    ink_rect(&digits).map_or(0.0, |r| r.center().y - digits.size().y / 2.0)
}

/// `text` centred on `center`, with the digits in the exact middle whatever the font
/// ("." and "−" keep their usual place next to them), then moved by `nudge` × its size
/// (Settings → Text → Button label position).
fn centered_text(painter: &Painter, center: Pos2, text: &str, font: FontId, color: Color32, nudge: f32) {
    let dy = digit_offset(painter, &font) - nudge * font.size;
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    painter.galley(center - galley.size() / 2.0 - vec2(0.0, dy), galley, color);
}

/// An icon with its drawn shape centred on `center` (to the pixel, whatever the icon's
/// own shape), not its line box.
pub fn centered_icon(painter: &Painter, center: Pos2, glyph: char, font: FontId, color: Color32) {
    let galley = painter.layout_no_wrap(glyph.to_string(), font, color);
    let mid = ink_rect(&galley).map_or(galley.size() / 2.0, |r| r.center().to_vec2());
    painter.galley(center - mid, galley, color);
}

pub struct ButtonLook {
    pub hovered: bool,
    pub pressed: bool,
    /// 0..1 highlight after a key press.
    pub flash: f32,
}

pub fn paint_button(painter: &Painter, rect: Rect, e: &Element, action: &Action, s: &Settings, p: &Palette, lc: &LabelCtx, look: &ButtonLook) {
    let role = action.role();
    let (mut fill, mut ink) = role_colors(p, role);
    if let Some(f) = e.style.fill {
        fill = f.0;
        if e.style.text.is_none() {
            ink = crate::theme::ink_on(fill, s.on_accent);
        }
    }
    if let Some(t) = e.style.text {
        ink = t.0;
    }
    let corners: CornerStyle = e.style.corners.unwrap_or(s.corners);
    let mut r = rect;
    let towards = if p.dark { Color32::WHITE } else { Color32::BLACK };
    if look.hovered {
        fill = mix(fill, towards, 0.07);
    }
    if look.pressed || look.flash > 0.0 {
        let t = if look.pressed { 1.0 } else { look.flash };
        fill = mix(fill, towards, 0.16 * t);
        if s.press_animation {
            r = r.shrink(2.0 * t);
        }
    }
    // Soft glow behind the = button (Settings -> Appearance -> Glow).
    if s.glow && role == ButtonRole::Equals && fill.a() > 0 {
        let glow = egui::epaint::Shadow { offset: [0, 3], blur: 18, spread: 0, color: fill.gamma_multiply(0.45) };
        painter.add(glow.as_shape(r, shapes::widget_radius(corners.radius.min(r.height() / 2.0))));
    }
    let stroke = if role == ButtonRole::Tool { Stroke::new(1.0, p.lines.gamma_multiply(0.7)) } else { Stroke::NONE };
    shapes::paint(painter, r, &corners, fill, stroke);
    if s.glow && role == ButtonRole::Equals && fill.a() > 0 {
        shapes::sheen(painter, r, &corners);
    }

    // Label: own text / icon, else the default.
    let def = action.label(lc);
    let text = if e.style.label.is_empty() { def.text } else { e.style.label.clone() };
    let icon_name = if e.style.icon.is_empty() { def.icon.map(str::to_string) } else { Some(e.style.icon.clone()) };
    let glyph = icon_name.as_deref().and_then(icon_char);
    let scale = e.style.font_scale * s.fonts.button_text_scale;
    let base = (r.height() * 0.40).min(r.width() * 0.36).clamp(8.0, 72.0) * scale;
    let max_w = (r.width() - 8.0).max(4.0);
    let fam = display_family();
    let ifam = icon_family(s.icon_style);
    let nudge = s.fonts.button_text_y;
    match glyph {
        Some(g) if e.style.icon_only || text.is_empty() => {
            let size = (base * 1.1).min(r.height() * 0.6);
            centered_icon(painter, r.center() + vec2(0.0, nudge * size), g, FontId::new(size, ifam), ink);
        }
        Some(g) => {
            // Icon above the text when there is room, else side by side.
            if r.height() > r.width() * 0.9 && r.height() > 50.0 {
                let size = base * 0.8;
                centered_icon(painter, r.center() + vec2(0.0, (nudge - 0.4) * size), g, FontId::new(size, ifam), ink);
                let ts = fit_size(painter, &text, fam.clone(), size * 0.6, max_w, 7.0);
                centered_text(painter, r.center() + vec2(0.0, size * 0.5), &text, FontId::new(ts, fam), ink, nudge);
            } else {
                let label = format!("{g} {text}");
                let size = fit_size(painter, &label, fam.clone(), base * 0.75, max_w, 7.0);
                let font = FontId::new(size, fam);
                let dy = digit_offset(painter, &font) - nudge * font.size;
                let galley = painter.layout_no_wrap(format!(" {text}"), font, ink);
                let ig = painter.layout_no_wrap(g.to_string(), FontId::new(size * 1.1, ifam), ink);
                let total = ig.size().x + galley.size().x;
                let x0 = r.center().x - total / 2.0;
                // The icon's drawn middle on the digits' middle.
                let iy = ink_rect(&ig).map_or(ig.size().y / 2.0, |i| i.center().y);
                painter.galley(pos2(x0, r.center().y + nudge * size - iy), ig.clone(), ink);
                painter.galley(pos2(x0 + ig.size().x, r.center().y - galley.size().y / 2.0 - dy), galley, ink);
            }
        }
        None => {
            let size = fit_size(painter, &text, fam.clone(), base, max_w, 7.0);
            centered_text(painter, r.center(), &text, FontId::new(size, fam), ink, nudge);
        }
    }
}

/// Things the display can be asked to do.
pub enum DisplayAct {
    Precision(Precision),
    CyclePrecision,
    CycleAngle,
    Copy,
    Paste,
    Save,
}

/// Cut text so it fits: from the end with "…" (answers) or from the start (typing).
fn ellipsize(painter: &Painter, text: &str, font: &FontId, max_w: f32, keep_start: bool) -> String {
    let width = |t: &str| painter.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x;
    if width(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = if keep_start {
            chars[..mid].iter().collect::<String>() + "…"
        } else {
            "…".to_string() + &chars[chars.len() - mid..].iter().collect::<String>()
        };
        if width(&candidate) <= max_w { lo = mid } else { hi = mid - 1 }
    }
    if keep_start { chars[..lo].iter().collect::<String>() + "…" } else { "…".to_string() + &chars[chars.len() - lo..].iter().collect::<String>() }
}

/// Paint the display and handle clicks on its indicators.
pub fn display(ui: &mut egui::Ui, rect: Rect, e: &Element, s: &Settings, p: &Palette, calc: &Calc, interactive: bool) -> Vec<DisplayAct> {
    let mut acts = Vec::new();
    let painter = ui.painter_at(rect.expand(2.0));
    let corners = e.style.corners.unwrap_or(s.display_corners);
    let bg = e.style.fill.map(|c| c.0).unwrap_or(p.display);
    let ink = e.style.text.map(|c| c.0).unwrap_or(p.display_text);
    shapes::paint(&painter, rect, &corners, bg, Stroke::new(1.0, p.lines.gamma_multiply(0.5)));
    let pad = (rect.height() * 0.08).clamp(6.0, 16.0) + (corners.radius * 0.25).min(10.0);
    let inner = rect.shrink2(vec2(pad + 2.0, pad * 0.8));
    let fmt: NumFormat = s.display.num_format();
    let fam = display_family();

    // Indicators: angle, memory, precision (click to change).
    let ind_size = (rect.height() * 0.12).clamp(10.0, 15.0) * s.fonts.text_scale.min(1.4);
    let mut x = inner.left();
    let y = inner.top();
    let mut indicator = |ui: &mut egui::Ui, text: &str, tip: &str, act: Option<DisplayAct>, strong: bool| {
        let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(ind_size), if strong { p.accent } else { p.expr_text });
        let r = Rect::from_min_size(pos2(x, y), galley.size() + vec2(8.0, 2.0));
        let hovered = interactive && act.is_some() && ui.rect_contains_pointer(r);
        if hovered {
            painter.rect_filled(r, 4.0, p.hover.gamma_multiply(0.6));
        }
        painter.galley(r.min + vec2(4.0, 1.0), galley, p.expr_text);
        if interactive {
            if let Some(a) = act {
                let resp = ui.interact(r, ui.scope_id().with(("ind", text)), egui::Sense::click()).on_hover_text(tip);
                if resp.clicked() {
                    acts.push(a);
                }
            }
        }
        x = r.right() + 4.0;
    };
    if s.display.show_indicators {
        indicator(ui, calc.angle.label(), "Angle unit: click to switch", Some(DisplayAct::CycleAngle), false);
        indicator(ui, s.display.precision.label(), "Decimals shown: click to switch (all, 0, 0.0, 0.00, 0.000)", Some(DisplayAct::CyclePrecision), false);
        if calc.mem != 0.0 {
            indicator(ui, "M", "A number is in memory", None, true);
        }
    }

    // Two lines: small (expression or live result) and big (what you type or the answer).
    let (small, big, big_is_result, error) = match &calc.result {
        Some(Ok(v)) => (format!("{} =", pretty_expr(&calc.last_expr, &fmt)), format::format_number(*v, &fmt), true, false),
        Some(Err(err)) => (pretty_expr(&calc.last_expr, &fmt), err.to_string(), true, true),
        None => {
            let big = if calc.expr.is_empty() { "0".to_string() } else { pretty_expr(&calc.expr, &fmt) };
            let small = if s.display.live_preview { calc.preview().map(|v| format!("= {}", format::format_number(v, &fmt))).unwrap_or_default() } else { String::new() };
            (small, big, false, false)
        }
    };
    // Layout editor → Text size: the answer and the line above it.
    let k = e.style.font_scale.clamp(0.3, 2.0);
    // The line above shrinks half as fast, so it stays readable, and does not grow: above
    // 100% the room goes to the answer.
    let small_size = ((rect.height() * 0.15).clamp(11.0, 26.0) * (0.5 + 0.5 * k).min(1.0)).max(10.0) * s.fonts.text_scale.min(1.5);
    let top_used = if s.display.show_indicators { ind_size + 6.0 } else { 0.0 };
    let max_w = inner.width();
    if !small.is_empty() {
        let f = FontId::new(small_size, fam.clone());
        let t = ellipsize(&painter, &small, &f, max_w, false);
        painter.text(pos2(inner.right(), inner.top() + top_used), Align2::RIGHT_TOP, t, f, p.expr_text);
    }
    let room_h = inner.height() - top_used - small_size - 4.0;
    let room_top = inner.bottom() - room_h;
    // The digits' line box and drawn part, at a size (the answer is placed by its digits, so
    // a minus sign or an "e" does not move it).
    let digits = |size: f32| {
        let g = painter.layout_no_wrap("0123456789".into(), FontId::new(size, fam.clone()), ink);
        (g.size().y, ink_rect(&g))
    };
    let digit_h = digits(100.0).1.map_or(0.75, |r| r.height() / 100.0).max(0.3);
    // At 100% the line box fills the room. Bigger, the digits also take the empty part of
    // their line under them, up to the whole height.
    let fill = (room_h / digit_h).max(9.0);
    let max_size = ((room_h * 0.92).clamp(12.0, 120.0) * k).min(fill).max(9.0);
    let min = s.display.min_text.min(max_size);
    let mut size = fit_size(&painter, &big, fam.clone(), max_size, max_w, min);
    let mut text = big.clone();
    let font = FontId::new(size, fam.clone());
    let too_wide = painter.layout_no_wrap(text.clone(), font.clone(), ink).size().x > max_w;
    if too_wide {
        if big_is_result && !error && s.display.overflow == Overflow::Scientific {
            if let Some(Ok(v)) = calc.result {
                // 1.2345678E+20 instead of cutting digits off.
                let mut d = 12u8;
                loop {
                    let sci = format_sci(v, d, &fmt);
                    size = fit_size(&painter, &sci, fam.clone(), max_size, max_w, min);
                    text = sci;
                    if painter.layout_no_wrap(text.clone(), FontId::new(size, fam.clone()), ink).size().x <= max_w || d == 0 {
                        break;
                    }
                    d -= 1;
                }
            }
        }
        let font = FontId::new(size, fam.clone());
        text = ellipsize(&painter, &text, &font, max_w, big_is_result);
    }
    let color = if error { p.danger } else { ink };
    let big_resp_rect = Rect::from_min_max(pos2(inner.left(), inner.bottom() - size * 1.25), inner.max);
    // The line sits on the bottom; when its digits would reach into the line above, it moves
    // down, at most until the digits touch the bottom.
    let galley = painter.layout_no_wrap(text.clone(), FontId::new(size, fam.clone()), color);
    let mut top = inner.bottom() - galley.size().y;
    if let (line_h, Some(d)) = digits(size) {
        let line_top = inner.bottom() - line_h;
        let over = room_top - (line_top + d.top());
        let slack = inner.bottom() - (line_top + d.bottom());
        top += over.min(slack).max(0.0);
    }
    painter.galley(pos2(inner.right() - galley.size().x, top), galley, color);

    if interactive {
        let resp = ui.interact(rect, ui.scope_id().with("display"), egui::Sense::click());
        if text != big {
            resp.clone().on_hover_text(big.clone());
        }
        resp.context_menu(|ui| {
            if ui.button("Copy").clicked() {
                acts.push(DisplayAct::Copy);
                ui.close();
            }
            if ui.button("Paste").clicked() {
                acts.push(DisplayAct::Paste);
                ui.close();
            }
            if ui.button("Save number…").clicked() {
                acts.push(DisplayAct::Save);
                ui.close();
            }
            ui.separator();
            for pr in Precision::ALL {
                if ui.radio(s.display.precision == pr, pr.describe()).clicked() {
                    acts.push(DisplayAct::Precision(pr));
                    ui.close();
                }
            }
        });
        let _ = big_resp_rect;
    }
    acts
}

fn format_sci(v: f64, decimals: u8, fmt: &NumFormat) -> String {
    let s = format!("{:.*e}", decimals as usize, v);
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let mut m = m.to_string();
    if m.contains('.') {
        while m.ends_with('0') {
            m.pop();
        }
        if m.ends_with('.') {
            m.pop();
        }
    }
    let exp: i32 = e.parse().unwrap_or(0);
    let m = if fmt.decimal == ',' { m.replace('.', ",") } else { m };
    format!("{}E{}{}", m.replace('-', "−"), if exp < 0 { "−" } else { "+" }, exp.abs())
}

/// Placeholder for panels in the layout editor.
pub fn paint_panel_placeholder(painter: &Painter, rect: Rect, kind: &ElementKind, s: &Settings, p: &Palette) {
    let corners = CornerStyle::new(crate::shapes::CornerShape::Round, s.ui_roundness + 4.0);
    shapes::paint(painter, rect, &corners, p.panel, Stroke::new(1.0, p.lines));
    let icon = match kind {
        ElementKind::History => "clock-counter-clockwise",
        ElementKind::Bookmarks => "bookmarks-simple",
        ElementKind::Medical => "heartbeat",
        ElementKind::Converter => "ruler",
        ElementKind::Sizes => "t-shirt",
        ElementKind::Currency => "currency-circle-dollar",
        ElementKind::Quick => "lightning",
        _ => "squares-four",
    };
    let size = (rect.height().min(rect.width()) * 0.25).clamp(12.0, 48.0);
    if let Some(g) = icon_char(icon) {
        centered_icon(painter, rect.center() - vec2(0.0, size * 0.4), g, FontId::new(size, icon_family(s.icon_style)), p.accent);
    }
    let name = kind.name();
    let ts = (size * 0.4).clamp(9.0, 16.0);
    painter.text(rect.center() + vec2(0.0, size * 0.5), Align2::CENTER_CENTER, name, FontId::proportional(ts), p.dim);
}
