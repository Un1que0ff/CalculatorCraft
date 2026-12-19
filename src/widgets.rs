//! Small reusable pieces in BrowserCraft's style.

use crate::format::plain_number;
use crate::settings::IconStyle;
use crate::theme::{Palette, mix};
use eframe::egui::{self, Color32, FontFamily, FontId, Margin, Response, RichText, Sense, Stroke, Ui, Vec2, vec2};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::OnceLock;

/// The glyph of a Phosphor icon by name ("star", "copy", …).
pub fn icon_char(name: &str) -> Option<char> {
    static MAP: OnceLock<HashMap<&'static str, char>> = OnceLock::new();
    MAP.get_or_init(|| crate::icon_list::ICONS.iter().copied().collect()).get(name).copied()
}

pub fn icon_family(style: IconStyle) -> FontFamily {
    FontFamily::Name(style.family().into())
}

/// An icon as text (empty when the name is unknown).
pub fn icon(name: &str, style: IconStyle, size: f32) -> RichText {
    RichText::new(icon_char(name).map(String::from).unwrap_or_default()).font(FontId::new(size, icon_family(style)))
}

/// Where the app leaves Settings → Glow for widgets that draw themselves.
pub fn glow_id() -> egui::Id {
    egui::Id::unique("calculatorcraft-glow")
}

/// A part of a panel: an UPPERCASE heading and the content, with no box around it
/// (panels sit straight on the window: no window in a window).
pub fn section<R>(ui: &mut Ui, p: &Palette, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    if !title.is_empty() {
        ui.label(RichText::new(title.to_uppercase()).small().strong().color(p.dim));
        ui.add_space(2.0);
    }
    let r = add(ui);
    ui.add_space(14.0);
    r
}

/// A card with an UPPERCASE heading, like BrowserCraft's settings.
pub fn card<R>(ui: &mut Ui, p: &Palette, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.lines))
        .corner_radius(ui.visuals().window_corner_radius)
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title.to_uppercase()).small().strong().color(p.dim));
                ui.add_space(4.0);
            }
            add(ui)
        })
        .inner
}

/// A scroll area whose bar may sit in the free space right of the content (up to `room` px,
/// e.g. the margin to the window edge), so the content keeps the same margin on both
/// sides and the same width whether it scrolls or not.
pub fn scroll_area<R>(ui: &mut Ui, room: f32, area: egui::ScrollArea, add: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_rect_before_wrap();
    let width = avail.width();
    let extra = room.min(ui.spacing().scroll.allocated_width()).max(0.0).floor();
    let outer = egui::Rect::from_min_max(avail.min, egui::pos2(avail.max.x + extra, avail.max.y));
    let mut clip = ui.clip_rect();
    clip.max.x += extra;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(outer).id_salt("scroll-room").layout(*ui.layout()));
    child.set_clip_rect(clip);
    let inner = area
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            // Without a bar the area is `extra` wider: the content keeps its own width.
            ui.set_max_width(ui.max_rect().width().min(width));
            add(ui)
        })
        .inner;
    ui.advance_cursor_after_rect(avail);
    inner
}

/// Makes what is added to `ui` `k` times bigger (text and spacing): menus of the title
/// bar, which stays at Windows' own size whatever the interface size.
pub fn scale_ui(ui: &mut Ui, k: f32) {
    if (k - 1.0).abs() < 0.01 {
        return;
    }
    let st = ui.style_mut();
    for f in st.text_styles.values_mut() {
        f.size *= k;
    }
    let s = &mut st.spacing;
    s.item_spacing *= k;
    s.button_padding *= k;
    s.interact_size *= k;
    s.icon_width *= k;
    s.icon_width_inner *= k;
    s.icon_spacing *= k;
    s.indent *= k;
}

/// A slider like BrowserCraft's: a pill track, the accent colour up to a round knob
/// with an accent ring (like a switch that is on), and the value beside it.
/// Drag or click to set it; arrow keys move it by `step` when it has focus.
pub fn slider(ui: &mut Ui, p: &Palette, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f32, text: impl Fn(f32) -> String) -> Response {
    let (min, max) = (*range.start(), *range.end());
    let h = 22.0;
    // Room for the widest value text, so a long one ("30% down") never pushes the row
    // (and its card) past the window's edge.
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label_w = [min, max, *value].into_iter().map(|v| ui.painter().layout_no_wrap(text(v), font.clone(), p.dim).size().x).fold(0.0, f32::max);
    let w = 170.0_f32.min(ui.available_width() - label_w - 16.0).max(80.0);
    let r = h / 2.0;
    let mut resp = ui
        .horizontal(|ui| {
            let (track, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
            let span = (track.width() - h).max(1.0);
            let snap = |v: f32| {
                let v = if step > 0.0 { min + ((v - min) / step).round() * step } else { v };
                v.clamp(min, max)
            };
            let old = *value;
            if resp.is_pointer_button_down_on() || resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let t = ((pos.x - track.left() - r) / span).clamp(0.0, 1.0);
                    *value = snap(min + t * (max - min));
                }
            }
            if resp.has_focus() {
                let s = if step > 0.0 { step } else { (max - min) / 100.0 };
                ui.input(|i| {
                    if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                        *value = snap(*value + s);
                    }
                    if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                        *value = snap(*value - s);
                    }
                });
            }
            if *value != old {
                resp.mark_changed();
            }
            let label = text(*value);
            let shown = *value;
            resp.widget_info(|| egui::WidgetInfo::slider(true, shown as f64, label.clone()));
            let t = if max > min { ((*value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
            let knob = egui::pos2(track.left() + r + t * span, track.center().y);
            let enabled = ui.is_enabled();
            let mut accent = if resp.hovered() || resp.dragged() { mix(p.accent, Color32::WHITE, 0.12) } else { p.accent };
            if !enabled {
                accent = accent.gamma_multiply(0.5);
            }
            let painter = ui.painter();
            painter.rect_filled(track, r, p.button);
            // The colour runs from the left end into the knob's ring.
            painter.rect_filled(egui::Rect::from_min_max(track.min, egui::pos2(knob.x + r, track.bottom())), r, accent);
            painter.circle_filled(knob, r - 3.0, p.on_accent);
            if resp.has_focus() {
                painter.rect_stroke(track.expand(2.0), r + 2.0, Stroke::new(1.0, p.accent.gamma_multiply(0.6)), egui::StrokeKind::Outside);
            }
            ui.add_space(4.0);
            ui.label(RichText::new(label).color(p.dim));
            resp
        })
        .inner;
    if resp.hovered() {
        resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp
}

/// An on / off switch.
pub fn toggle(ui: &mut Ui, p: &Palette, on: &mut bool, enabled: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, state, "On"));
    let t = ui.ctx().animate_bool_responsive(resp.id, state);
    let mut bg = crate::theme::mix(p.button, p.accent, t);
    if resp.hovered() && enabled {
        bg = crate::theme::mix(bg, p.text, 0.08);
    }
    if !enabled {
        bg = bg.gamma_multiply(0.5);
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, bg);
    let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
    painter.circle_filled(egui::pos2(x, rect.center().y), 7.0, crate::theme::mix(p.text, p.on_accent, t));
    resp
}

/// A settings row: title and hint on the left, the control on the right.
pub fn row(ui: &mut Ui, p: &Palette, title: &str, hint: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        let left = (w * 0.45).max(160.0).min(w);
        ui.allocate_ui_with_layout(vec2(left, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(left);
            ui.label(RichText::new(title).color(p.text));
            if !hint.is_empty() {
                ui.label(RichText::new(hint).small().color(p.dim));
            }
        });
        // Controls start at a fixed column, left to right (keeps segmented choices in order).
        ui.horizontal_wrapped(|ui| control(ui));
    });
    ui.add_space(2.0);
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, p.lines.gamma_multiply(0.6)));
    ui.add_space(6.0);
}

/// A button that looks selected when `on` (accent fill).
pub fn chip(ui: &mut Ui, p: &Palette, text: impl Into<egui::WidgetText>, on: bool) -> Response {
    let text = text.into();
    let b = if on {
        egui::Button::new(text.color(p.on_accent)).fill(p.accent).stroke(Stroke::NONE)
    } else {
        egui::Button::new(text).fill(p.button).stroke(Stroke::NONE)
    };
    ui.add(b.min_size(vec2(0.0, 26.0)))
}

/// Pick one value from a few, as a row of chips.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, p: &Palette, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    for (v, label) in options {
        if chip(ui, p, *label, *value == *v).clicked() && *value != *v {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// A round colour swatch.
pub fn swatch(ui: &mut Ui, color: Color32, selected: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let c = rect.center();
    let r = size / 2.0 - 2.0;
    let painter = ui.painter();
    painter.circle_filled(c, r, color);
    let text = ui.visuals().text_color();
    if selected {
        painter.circle_stroke(c, r + 1.5, Stroke::new(2.0, text));
    } else if resp.hovered() {
        painter.circle_stroke(c, r + 1.0, Stroke::new(1.0, mix(color, text, 0.5)));
    }
    resp
}

/// Rainbow swatch that opens a colour picker.
pub fn custom_swatch(ui: &mut Ui, color: &mut Color32, selected: bool, size: f32) -> bool {
    let resp = {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let c = rect.center();
        let r = size / 2.0 - 2.0;
        let painter = ui.painter();
        let n = 24;
        for k in 0..n {
            let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
            let hue = k as f32 / n as f32;
            let col: Color32 = egui::ecolor::Hsva::new(hue, 0.65, 1.0, 1.0).into();
            painter.add(egui::Shape::convex_polygon(
                vec![c, c + vec2(a0.cos(), a0.sin()) * r, c + vec2(a1.cos(), a1.sin()) * r],
                col,
                Stroke::NONE,
            ));
        }
        painter.circle_filled(c, r * 0.45, *color);
        if selected {
            painter.circle_stroke(c, r + 1.5, Stroke::new(2.0, ui.visuals().text_color()));
        }
        resp
    };
    let mut changed = false;
    let popup = egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    popup.show(|ui| {
        changed |= egui::color_picker::color_picker_color32(ui, color, egui::color_picker::Alpha::Opaque);
    });
    changed
}

fn format_input(v: f64, decimal: char) -> String {
    let s = plain_number(v);
    if decimal == ',' { s.replace('.', ",") } else { s }
}

/// Read a number field: also takes calculations ("70*2", "1,5" with a decimal comma).
pub fn parse_input(s: &str, decimal: char) -> Option<f64> {
    let mut t: String = s.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').collect();
    if t.is_empty() {
        return None;
    }
    if decimal == ',' {
        t = t.replace(',', ".");
    }
    crate::engine::evaluate(&t, &Default::default()).ok()
}

/// A text box for a number. You can type a calculation into it.
pub fn num_input(ui: &mut Ui, id_salt: impl Hash + std::fmt::Debug, value: &mut f64, decimal: char, width: f32) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let mut buf: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| format_input(*value, decimal));
    // Glow: a soft accent halo behind the field while you type in it (painted under it).
    let halo = ui.painter().add(egui::Shape::Noop);
    let resp = ui.add(egui::TextEdit::singleline(&mut buf).id(id.with("edit")).desired_width(width).align(egui::Align2::RIGHT_CENTER));
    if resp.has_focus() && ui.data(|d| d.get_temp::<bool>(glow_id())).unwrap_or(false) {
        let accent = ui.visuals().selection.stroke.color;
        let radius = ui.visuals().widgets.inactive.corner_radius;
        let shadow = egui::epaint::Shadow { offset: [0, 0], blur: 12, spread: 1, color: accent.gamma_multiply(0.5) };
        ui.painter().set(halo, shadow.as_shape(resp.rect, radius));
    }
    if resp.changed() {
        if let Some(v) = parse_input(&buf, decimal) {
            *value = v;
        }
    }
    if !resp.has_focus() && parse_input(&buf, decimal) != Some(*value) {
        buf = format_input(*value, decimal);
    }
    ui.data_mut(|d| d.insert_temp(id, buf));
    resp
}

/// Combo box with a search field, for long lists (currencies, units, fonts).
pub fn search_combo(ui: &mut Ui, id_salt: impl Hash + std::fmt::Debug, selected_text: String, width: f32, items: &[(String, String)], selected: &mut String) -> bool {
    let id = ui.make_persistent_id(id_salt);
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(selected_text).width(width).height(360.0).show_ui(ui, |ui| {
        let mut q: String = ui.data_mut(|d| d.get_temp::<String>(id.with("q"))).unwrap_or_default();
        let te = ui.add(egui::TextEdit::singleline(&mut q).hint_text("Search…").desired_width(f32::INFINITY));
        if !te.has_focus() && q.is_empty() {
            te.request_focus();
        }
        let ql = q.to_lowercase();
        for (key, label) in items {
            if !ql.is_empty() && !label.to_lowercase().contains(&ql) && !key.to_lowercase().contains(&ql) {
                continue;
            }
            if ui.selectable_label(selected == key, label).clicked() {
                *selected = key.clone();
                changed = true;
                q.clear();
                ui.close();
            }
        }
        ui.data_mut(|d| d.insert_temp(id.with("q"), q));
    });
    changed
}

/// A big result line with "Use" (put it on the display) and "Save" buttons.
pub enum ResultAction {
    None,
    Use(f64),
    Save(f64, String),
}

pub fn result_line(ui: &mut Ui, p: &Palette, style: IconStyle, label: &str, value: Option<f64>, text: &str, unit: &str, note: &str) -> ResultAction {
    let mut act = ResultAction::None;
    egui::Frame::new().fill(p.display).corner_radius(ui.visuals().window_corner_radius).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).small().color(p.dim));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(text).size(26.0).strong().color(p.display_text).family(crate::fonts::display_family()));
                    if !unit.is_empty() {
                        ui.label(RichText::new(unit).color(p.dim));
                    }
                });
                if !note.is_empty() {
                    ui.label(RichText::new(note).color(p.accent));
                }
            });
            if let Some(v) = value {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(icon("bookmark-simple", style, 16.0))).on_hover_text("Save this number").clicked() {
                        act = ResultAction::Save(v, format!("{label} {unit}").trim().to_string());
                    }
                    if ui.add(egui::Button::new(icon("copy", style, 16.0))).on_hover_text("Copy").clicked() {
                        ui.ctx().copy_text(plain_number(v));
                    }
                    if ui.add(egui::Button::new(RichText::new("Use").color(p.accent))).on_hover_text("Put this number on the calculator display").clicked() {
                        act = ResultAction::Use(v);
                    }
                });
            }
        });
    });
    act
}
