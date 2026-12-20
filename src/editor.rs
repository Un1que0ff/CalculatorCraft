//! Layout editor: drag elements to move them, drag the handles to resize them
//! (X and Y separately). Edges snap to the grid step and line up with the edges of
//! other elements (guide lines show it). Works in Settings -> Layout and right on
//! the calculator (the pencil button in the title bar).

use crate::layout::{self, Action, ElementKind, Layout};
use crate::settings::{Rgb, Settings, TabKind};
use crate::shapes::{CornerShape, CornerStyle};
use crate::theme::Palette;
use crate::view;
use crate::widgets;
use eframe::egui::{self, Color32, CursorIcon, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Edges {
    left: bool,
    right: bool,
    top: bool,
    bottom: bool,
}

#[derive(Clone, Debug)]
struct Drag {
    id: u64,
    /// None = move
    resize: Option<Edges>,
    start_rect: [f32; 4],
    start_ptr: Pos2,
    moved: bool,
}

#[derive(Default)]
pub struct Editor {
    pub selected: Option<u64>,
    drag: Option<Drag>,
    pub undo: Vec<Layout>,
    pub redo: Vec<Layout>,
    pub hide_grid: bool,
    pub no_item_snap: bool,
    /// Tab edited in Settings -> Layout.
    pub tab: u64,
    guides: Vec<(bool, f32)>,
}

/// What the editor asks the app to do.
#[derive(Default)]
pub struct EditorOut {
    pub changed: bool,
    /// Open the icon picker for this element.
    pub pick_icon: Option<u64>,
}

impl Editor {
    pub fn push_undo(&mut self, l: &Layout) {
        self.undo.push(l.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn do_undo(&mut self, l: &mut Layout) -> bool {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(l, prev));
            true
        } else {
            false
        }
    }
    pub fn do_redo(&mut self, l: &mut Layout) -> bool {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(l, next));
            true
        } else {
            false
        }
    }
    pub fn reset_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.selected = None;
        self.drag = None;
    }
}

fn edges_at(r: Rect, p: Pos2, grab: f32) -> Option<Edges> {
    if !r.expand(grab).contains(p) {
        return None;
    }
    let e = Edges {
        left: (p.x - r.left()).abs() <= grab,
        right: (p.x - r.right()).abs() <= grab,
        top: (p.y - r.top()).abs() <= grab,
        bottom: (p.y - r.bottom()).abs() <= grab,
    };
    if e.left || e.right || e.top || e.bottom { Some(e) } else { None }
}

fn cursor_for(e: Edges) -> CursorIcon {
    match (e.left || e.right, e.top || e.bottom) {
        (true, true) => {
            if (e.left && e.top) || (e.right && e.bottom) {
                CursorIcon::ResizeNwSe
            } else {
                CursorIcon::ResizeNeSw
            }
        }
        (true, false) => CursorIcon::ResizeHorizontal,
        (false, true) => CursorIcon::ResizeVertical,
        _ => CursorIcon::Grab,
    }
}

/// Snap `v` to the nearest candidate edge within `thresh`, else to the grid.
fn snap(v: f32, candidates: &[f32], step: f32, thresh: f32) -> (f32, Option<f32>) {
    let mut best: Option<(f32, f32)> = None;
    for &c in candidates {
        let d = (v - c).abs();
        if d <= thresh && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((c, d));
        }
    }
    match best {
        Some((c, _)) => (c, Some(c)),
        None => ((v / step).round() * step, None),
    }
}

/// The canvas. `paint` draws one element (preview) into its rectangle.
pub fn canvas(ui: &mut Ui, area: Rect, layout: &mut Layout, ed: &mut Editor, s: &Settings, p: &Palette, paint: &mut dyn FnMut(&mut Ui, Rect, &layout::Element)) -> EditorOut {
    let mut out = EditorOut::default();
    let gap = s.button_gap;
    let id = ui.scope_id().with("layout-canvas");
    let resp = ui.interact(area, id, Sense::click_and_drag());
    let painter = ui.painter_at(area);
    let u = view::units(area, layout, gap);
    let inner = area.shrink(gap / 2.0);
    let to_units = |pt: Pos2| vec2((pt.x - inner.left()) / u.x, (pt.y - inner.top()) / u.y);

    // Grid.
    painter.rect_filled(area, 0.0, p.bg);
    if !ed.hide_grid {
        let step = layout.step.max(0.05);
        let dots_x = (layout.cols / step).round() as i32;
        let dots_y = (layout.rows / step).round() as i32;
        if dots_x * dots_y < 20_000 {
            for yi in 0..=dots_y {
                for xi in 0..=dots_x {
                    let (xu, yu) = (xi as f32 * step, yi as f32 * step);
                    let major = (xu.fract() == 0.0) && (yu.fract() == 0.0);
                    let pt = pos2(inner.left() + xu * u.x, inner.top() + yu * u.y);
                    painter.circle_filled(pt, if major { 1.6 } else { 0.9 }, p.dim.gamma_multiply(if major { 0.7 } else { 0.35 }));
                }
            }
        }
        painter.rect_stroke(inner, 0.0, Stroke::new(1.0, p.lines), StrokeKind::Inside);
    }

    // Elements.
    let ids: Vec<u64> = layout.elements.iter().map(|e| e.id).collect();
    for e in layout.elements.clone().iter() {
        let r = view::element_rect(area, layout, e.rect, gap);
        paint(ui, r, e);
    }
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let grab = 7.0;

    // Hover outline and cursor.
    if ed.drag.is_none() {
        if let Some(pt) = pointer.filter(|pt| area.contains(*pt)) {
            let sel_edges = ed.selected.and_then(|sid| layout.get(sid)).and_then(|e| edges_at(view::element_rect(area, layout, e.rect, gap), pt, grab));
            if let Some(edges) = sel_edges {
                ui.ctx().set_cursor_icon(cursor_for(edges));
            } else if let Some(e) = layout.elements.iter().rev().find(|e| view::element_rect(area, layout, e.rect, gap).contains(pt)) {
                let r = view::element_rect(area, layout, e.rect, gap);
                painter.rect_stroke(r.expand(1.0), 4.0, Stroke::new(1.0, p.dim), StrokeKind::Outside);
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
    }

    // Press: pick a handle of the selected element, or an element, or nothing.
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    if pressed && resp.hovered() {
        if let Some(pt) = pointer {
            let mut started = false;
            if let Some(sel) = ed.selected.and_then(|sid| layout.get(sid)) {
                let r = view::element_rect(area, layout, sel.rect, gap);
                if let Some(edges) = edges_at(r, pt, grab) {
                    ed.drag = Some(Drag { id: sel.id, resize: Some(edges), start_rect: sel.rect, start_ptr: pt, moved: false });
                    started = true;
                }
            }
            if !started {
                if let Some(e) = layout.elements.iter().rev().find(|e| view::element_rect(area, layout, e.rect, gap).contains(pt)) {
                    ed.selected = Some(e.id);
                    ed.drag = Some(Drag { id: e.id, resize: None, start_rect: e.rect, start_ptr: pt, moved: false });
                } else {
                    ed.selected = None;
                }
            }
        }
    }

    // Dragging.
    ed.guides.clear();
    let down = ui.input(|i| i.pointer.primary_down());
    if let (Some(d), Some(pt)) = (ed.drag.clone(), pointer) {
        if down {
            let delta = to_units(pt) - to_units(d.start_ptr);
            if !d.moved && (pt - d.start_ptr).length() > 2.0 {
                ed.push_undo(layout);
                if let Some(dd) = ed.drag.as_mut() {
                    dd.moved = true;
                }
            }
            if d.moved || (pt - d.start_ptr).length() > 2.0 {
                let step = layout.step.max(0.01);
                let thresh_x = 6.0 / u.x;
                let thresh_y = 6.0 / u.y;
                let (mut xs, mut ys) = (vec![0.0, layout.cols], vec![0.0, layout.rows]);
                if !ed.no_item_snap {
                    for o in layout.elements.iter().filter(|o| o.id != d.id) {
                        let [ox, oy, ow, oh] = o.rect;
                        xs.extend([ox, ox + ow]);
                        ys.extend([oy, oy + oh]);
                    }
                }
                let [sx, sy, sw, sh] = d.start_rect;
                let (cols, rows) = (layout.cols, layout.rows);
                let mut guides = Vec::new();
                let new = match d.resize {
                    None => {
                        // Move: snap whichever edge is closer to something.
                        let (nx, ny) = (sx + delta.x, sy + delta.y);
                        let (lx, gl) = snap(nx, &xs, step, thresh_x);
                        let (rx, gr) = snap(nx + sw, &xs, step, thresh_x);
                        let x = if gr.is_some() && (gl.is_none() || (rx - (nx + sw)).abs() < (lx - nx).abs()) {
                            guides.push((true, rx));
                            rx - sw
                        } else {
                            if let Some(g) = gl {
                                guides.push((true, g));
                            }
                            lx
                        };
                        let (ty, gt) = snap(ny, &ys, step, thresh_y);
                        let (by, gb) = snap(ny + sh, &ys, step, thresh_y);
                        let y = if gb.is_some() && (gt.is_none() || (by - (ny + sh)).abs() < (ty - ny).abs()) {
                            guides.push((false, by));
                            by - sh
                        } else {
                            if let Some(g) = gt {
                                guides.push((false, g));
                            }
                            ty
                        };
                        [x.clamp(0.0, (cols - sw).max(0.0)), y.clamp(0.0, (rows - sh).max(0.0)), sw, sh]
                    }
                    Some(edges) => {
                        let (mut l, mut t, mut r, mut b) = (sx, sy, sx + sw, sy + sh);
                        if edges.left {
                            let (v, g) = snap(sx + delta.x, &xs, step, thresh_x);
                            l = v.clamp(0.0, r - step);
                            if let Some(g) = g {
                                guides.push((true, g));
                            }
                        }
                        if edges.right {
                            let (v, g) = snap(sx + sw + delta.x, &xs, step, thresh_x);
                            r = v.clamp(l + step, cols);
                            if let Some(g) = g {
                                guides.push((true, g));
                            }
                        }
                        if edges.top {
                            let (v, g) = snap(sy + delta.y, &ys, step, thresh_y);
                            t = v.clamp(0.0, b - step);
                            if let Some(g) = g {
                                guides.push((false, g));
                            }
                        }
                        if edges.bottom {
                            let (v, g) = snap(sy + sh + delta.y, &ys, step, thresh_y);
                            b = v.clamp(t + step, rows);
                            if let Some(g) = g {
                                guides.push((false, g));
                            }
                        }
                        [l, t, r - l, b - t]
                    }
                };
                if let Some(e) = layout.get_mut(d.id) {
                    if e.rect != new {
                        e.rect = new;
                        out.changed = true;
                    }
                }
                ed.guides = guides;
                ui.ctx().set_cursor_icon(match d.resize {
                    Some(e) => cursor_for(e),
                    None => CursorIcon::Grabbing,
                });
            }
        } else {
            ed.drag = None;
        }
    }

    // Guides, selection and handles on top.
    for (vertical, at) in &ed.guides {
        if *vertical {
            let x = inner.left() + at * u.x;
            painter.vline(x, area.y_range(), Stroke::new(1.0, p.accent.gamma_multiply(0.8)));
        } else {
            let y = inner.top() + at * u.y;
            painter.hline(area.x_range(), y, Stroke::new(1.0, p.accent.gamma_multiply(0.8)));
        }
    }
    if let Some(sel) = ed.selected.and_then(|sid| layout.get(sid)) {
        let r = view::element_rect(area, layout, sel.rect, gap);
        painter.rect_stroke(r.expand(2.0), 4.0, Stroke::new(2.0, p.accent), StrokeKind::Outside);
        let hs = 7.0;
        for (hx, hy) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (1.0, 0.5), (0.0, 1.0), (0.5, 1.0), (1.0, 1.0)] {
            let c = pos2(r.left() + r.width() * hx, r.top() + r.height() * hy);
            let h = Rect::from_center_size(c, vec2(hs, hs));
            painter.rect(h, 2.0, p.on_accent, Stroke::new(1.5, p.accent), StrokeKind::Middle);
        }
        let [x, y, w, h] = sel.rect;
        let tag = format!("{} , {}   {} × {}", trim(x), trim(y), trim(w), trim(h));
        let galley = painter.layout_no_wrap(tag, egui::FontId::proportional(11.0), p.on_accent);
        let tr = Rect::from_min_size(pos2(r.left(), (r.top() - galley.size().y - 8.0).max(area.top())), galley.size() + vec2(8.0, 4.0));
        painter.rect_filled(tr, 3.0, p.accent);
        painter.galley(tr.min + vec2(4.0, 2.0), galley, p.on_accent);
    }

    // Keyboard: Delete, arrows (Shift = resize), Ctrl+D, Ctrl+Z / Ctrl+Y, Esc.
    let typing = ui.ctx().egui_wants_keyboard_input();
    if !typing && (resp.hovered() || ed.selected.is_some()) {
        let (del, esc, dup, undo, redo, arrows, shift) = ui.input(|i| {
            let ctrl = i.modifiers.command;
            (
                i.key_pressed(Key::Delete) || (i.key_pressed(Key::Backspace) && !ctrl),
                i.key_pressed(Key::Escape),
                ctrl && i.key_pressed(Key::D),
                ctrl && i.key_pressed(Key::Z) && !i.modifiers.shift,
                ctrl && (i.key_pressed(Key::Y) || (i.key_pressed(Key::Z) && i.modifiers.shift)),
                (
                    i.key_pressed(Key::ArrowLeft) as i32 * -1 + i.key_pressed(Key::ArrowRight) as i32,
                    i.key_pressed(Key::ArrowUp) as i32 * -1 + i.key_pressed(Key::ArrowDown) as i32,
                ),
                i.modifiers.shift,
            )
        });
        if undo && ed.do_undo(layout) {
            out.changed = true;
        }
        if redo && ed.do_redo(layout) {
            out.changed = true;
        }
        if esc {
            ed.selected = None;
        }
        if let Some(sid) = ed.selected {
            if del {
                ed.push_undo(layout);
                layout.elements.retain(|e| e.id != sid);
                ed.selected = None;
                out.changed = true;
            } else if dup {
                if let Some(id) = duplicate(layout, ed, sid) {
                    ed.selected = Some(id);
                    out.changed = true;
                }
            } else if arrows != (0, 0) {
                ed.push_undo(layout);
                let (cols, rows, step) = (layout.cols, layout.rows, layout.step);
                if let Some(e) = layout.get_mut(sid) {
                    let [x, y, w, h] = e.rect;
                    let (dx, dy) = (arrows.0 as f32 * step, arrows.1 as f32 * step);
                    e.rect = if shift {
                        let w = (w + dx).clamp(step, cols - x);
                        let h = (h + dy).clamp(step, rows - y);
                        [x, y, w, h]
                    } else {
                        [(x + dx).clamp(0.0, cols - w), (y + dy).clamp(0.0, rows - h), w, h]
                    };
                    out.changed = true;
                }
            }
        }
    }
    // Double-click opens the icon picker for buttons.
    if resp.double_clicked() {
        if let Some(sid) = ed.selected {
            if matches!(layout.get(sid).map(|e| &e.kind), Some(ElementKind::Button(_))) {
                out.pick_icon = Some(sid);
            }
        }
    }
    let _ = ids;
    out
}

fn trim(v: f32) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

pub fn duplicate(layout: &mut Layout, ed: &mut Editor, id: u64) -> Option<u64> {
    let e = layout.get(id)?.clone();
    ed.push_undo(layout);
    let new_id = layout.next_id();
    let [x, y, w, h] = e.rect;
    // Next to the original if there is room, else below, else on top of it.
    let nx = if x + 2.0 * w <= layout.cols { x + w } else { x };
    let ny = if nx == x { if y + 2.0 * h <= layout.rows { y + h } else { y } } else { y };
    layout.elements.push(layout::Element { id: new_id, rect: [nx, ny, w, h], ..e });
    Some(new_id)
}

/// The toolbar above the canvas.
pub fn toolbar(ui: &mut Ui, layout: &mut Layout, kind: TabKind, ed: &mut Editor, p: &Palette, s: &Settings) -> EditorOut {
    let mut out = EditorOut::default();
    let icons = s.icon_style;
    let ib = |name: &str| widgets::icon(name, icons, 15.0);
    ui.horizontal_wrapped(|ui| {
        ui.menu_button(RichText::new(format!("{} Add", widgets::icon_char("plus").map(String::from).unwrap_or_default())).color(p.accent), |ui| {
            ui.set_min_width(220.0);
            ui.label(RichText::new("PANELS").small().color(p.dim));
            for k in ElementKind::panels() {
                if ui.button(k.name()).clicked() {
                    ed.push_undo(layout);
                    let size = if matches!(k, ElementKind::Display) { [layout.cols.min(4.0), 1.5f32.min(layout.rows)] } else { [layout.cols.min(6.0), layout.rows.min(6.0)] };
                    ed.selected = Some(layout.add(k, size));
                    out.changed = true;
                    ui.close();
                }
            }
            ui.separator();
            ui.label(RichText::new("BUTTONS").small().color(p.dim));
            let lc = layout::LabelCtx { decimal: s.display.decimal, precision: s.display.precision, angle: s.angle };
            for (group, actions) in layout::catalog() {
                ui.menu_button(group, |ui| {
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for a in actions {
                            let l = a.label(&lc);
                            let text = match l.icon.and_then(widgets::icon_char) {
                                Some(g) => format!("{g}  {}", l.text),
                                None => l.text.clone(),
                            };
                            if ui.button(text).on_hover_text(a.describe()).clicked() {
                                ed.push_undo(layout);
                                ed.selected = Some(layout.add(ElementKind::Button(a.clone()), [1.0f32.min(layout.cols), 1.0f32.min(layout.rows)]));
                                out.changed = true;
                                ui.close();
                            }
                        }
                    });
                });
            }
        });
        if ui.add_enabled(!ed.undo.is_empty(), egui::Button::new(ib("arrow-counter-clockwise"))).on_hover_text("Undo (Ctrl+Z)").clicked() && ed.do_undo(layout) {
            out.changed = true;
        }
        if ui.add_enabled(!ed.redo.is_empty(), egui::Button::new(ib("arrow-clockwise"))).on_hover_text("Redo (Ctrl+Y)").clicked() && ed.do_redo(layout) {
            out.changed = true;
        }
        ui.separator();
        if ui.button(RichText::new(format!("{} Rotate", widgets::icon_char("arrows-clockwise").map(String::from).unwrap_or_default()))).on_hover_text("Swap X and Y: a tall layout becomes wide, and back").clicked() {
            ed.push_undo(layout);
            layout.transpose();
            out.changed = true;
        }
        ui.menu_button("Start from", |ui| {
            for (label, horizontal) in [("Vertical (tall)", false), ("Horizontal (wide)", true)] {
                if ui.button(label).clicked() {
                    ed.push_undo(layout);
                    *layout = layout::default_layout(kind, horizontal);
                    ed.selected = None;
                    out.changed = true;
                    ui.close();
                }
            }
            for (label, other) in [("Basic keypad", TabKind::Basic), ("Scientific keypad", TabKind::Scientific)] {
                if kind != other && ui.button(label).clicked() {
                    ed.push_undo(layout);
                    *layout = layout::default_layout(other, false);
                    ed.selected = None;
                    out.changed = true;
                    ui.close();
                }
            }
            if ui.button("Empty").clicked() {
                ed.push_undo(layout);
                layout.elements.clear();
                ed.selected = None;
                out.changed = true;
                ui.close();
            }
        });
        ui.separator();
        ui.label(RichText::new("Grid").color(p.dim));
        let (mut c, mut r) = (layout.cols, layout.rows);
        let cr = ui.add(egui::DragValue::new(&mut c).range(1.0..=64.0).speed(0.05).max_decimals(2)).on_hover_text("Columns");
        ui.label("×");
        let rr = ui.add(egui::DragValue::new(&mut r).range(1.0..=64.0).speed(0.05).max_decimals(2)).on_hover_text("Rows");
        if cr.drag_started() || rr.drag_started() || cr.gained_focus() || rr.gained_focus() {
            ed.push_undo(layout);
        }
        if c != layout.cols || r != layout.rows {
            // Keep elements where they are; ones that stick out move in.
            layout.cols = c;
            layout.rows = r;
            layout.sanitize();
            out.changed = true;
        }
        ui.label(RichText::new("Step").color(p.dim));
        egui::ComboBox::from_id_salt("ed-step").selected_text(trim(layout.step)).width(60.0).show_ui(ui, |ui| {
            for st in [1.0, 0.5, 0.25, 0.125, 0.1, 0.05] {
                if ui.selectable_value(&mut layout.step, st, trim(st)).clicked() {
                    out.changed = true;
                }
            }
        });
        ui.checkbox(&mut ed.no_item_snap, "Free").on_hover_text("Do not line up with other elements (grid step only)");
        let mut show = !ed.hide_grid;
        if ui.checkbox(&mut show, "Dots").changed() {
            ed.hide_grid = !show;
        }
    });
    out
}

/// Settings of the selected element.
pub fn properties(ui: &mut Ui, layout: &mut Layout, ed: &mut Editor, p: &Palette, s: &Settings) -> EditorOut {
    let mut out = EditorOut::default();
    let Some(sid) = ed.selected else {
        ui.label(RichText::new("Click an element to select it. Drag it to move; drag its edges or corners to resize. Arrow keys nudge it, Shift+arrows resize, Delete removes, Ctrl+D duplicates.").color(p.dim));
        return out;
    };
    let Some(snapshot) = layout.get(sid).cloned() else {
        ed.selected = None;
        return out;
    };
    let mut e = snapshot.clone();
    ui.label(RichText::new(e.kind.name()).strong());
    ui.add_space(4.0);

    // Position and size.
    egui::Grid::new("ed-geo").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
        let step = layout.step as f64;
        let [x, y, w, h] = &mut e.rect;
        ui.label("X");
        ui.add(egui::DragValue::new(x).range(0.0..=layout.cols).speed(step * 0.2).max_decimals(3));
        ui.label("Y");
        ui.add(egui::DragValue::new(y).range(0.0..=layout.rows).speed(step * 0.2).max_decimals(3));
        ui.end_row();
        ui.label("Width");
        ui.add(egui::DragValue::new(w).range(0.05..=layout.cols).speed(step * 0.2).max_decimals(3));
        ui.label("Height");
        ui.add(egui::DragValue::new(h).range(0.05..=layout.rows).speed(step * 0.2).max_decimals(3));
        ui.end_row();
    });

    if let ElementKind::Button(action) = &mut e.kind {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Does");
            let lc = layout::LabelCtx { decimal: s.display.decimal, precision: s.display.precision, angle: s.angle };
            ui.menu_button(action.label(&lc).text, |ui| {
                for (group, actions) in layout::catalog() {
                    ui.menu_button(group, |ui| {
                        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                            for a in actions {
                                if ui.button(a.label(&lc).text).on_hover_text(a.describe()).clicked() {
                                    *action = a.clone();
                                    ui.close();
                                }
                            }
                        });
                    });
                }
                ui.separator();
                ui.label(RichText::new("Type any text").small().color(p.dim));
                let mut t = if let Action::Insert(t) = action { t.clone() } else { String::new() };
                if ui.text_edit_singleline(&mut t).changed() {
                    *action = Action::Insert(t);
                }
            });
        });
        ui.label(RichText::new(action.describe()).small().color(p.dim));
        ui.horizontal(|ui| {
            ui.label("Text");
            ui.add(egui::TextEdit::singleline(&mut e.style.label).hint_text("default").desired_width(110.0));
        });
        ui.horizontal(|ui| {
            ui.label("Icon");
            let current = if e.style.icon.is_empty() { "None".to_string() } else { e.style.icon.clone() };
            let label = match widgets::icon_char(&e.style.icon) {
                Some(g) => RichText::new(format!("{g}  {current}")),
                None => RichText::new(current),
            };
            if ui.button(label).clicked() {
                out.pick_icon = Some(sid);
            }
            if !e.style.icon.is_empty() && ui.small_button("×").on_hover_text("No icon").clicked() {
                e.style.icon.clear();
            }
        });
        ui.checkbox(&mut e.style.icon_only, "Icon only (hide the text)");
    }

    if !e.kind.is_panel() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Text size");
            // The display's answer fills its whole height at about 160–200%.
            let max = if matches!(e.kind, ElementKind::Display) { 2.0 } else { 3.0 };
            e.style.font_scale = e.style.font_scale.min(max);
            crate::widgets::slider(ui, p, &mut e.style.font_scale, 0.3..=max, 0.05, |v| format!("{:.0}%", v * 100.0));
        });
    }
    ui.add_space(6.0);
    // Colours.
    let mut own_fill = e.style.fill.is_some();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut own_fill, "Own colour").changed() {
            e.style.fill = if own_fill { Some(Rgb(p.accent)) } else { None };
        }
        if let Some(f) = &mut e.style.fill {
            egui::color_picker::color_edit_button_srgba(ui, &mut f.0, egui::color_picker::Alpha::OnlyBlend);
        }
    });
    let mut own_text = e.style.text.is_some();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut own_text, "Own text colour").changed() {
            e.style.text = if own_text { Some(Rgb(p.text)) } else { None };
        }
        if let Some(t) = &mut e.style.text {
            egui::color_picker::color_edit_button_srgba(ui, &mut t.0, egui::color_picker::Alpha::Opaque);
        }
    });
    // Corners.
    if !e.kind.is_panel() {
        let mut own_corners = e.style.corners.is_some();
        if ui.checkbox(&mut own_corners, "Own corners").changed() {
            e.style.corners = if own_corners { Some(if matches!(e.kind, ElementKind::Display) { s.display_corners } else { s.corners }) } else { None };
        }
        if let Some(c) = &mut e.style.corners {
            corner_editor(ui, p, c, "ed");
        }
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Duplicate").clicked() {
            if let Some(id) = duplicate(layout, ed, sid) {
                ed.selected = Some(id);
                out.changed = true;
            }
        }
        if ui.button("To front").clicked() {
            ed.push_undo(layout);
            if let Some(i) = layout.elements.iter().position(|x| x.id == sid) {
                let el = layout.elements.remove(i);
                layout.elements.push(el);
                out.changed = true;
            }
        }
        if ui.button("To back").clicked() {
            ed.push_undo(layout);
            if let Some(i) = layout.elements.iter().position(|x| x.id == sid) {
                let el = layout.elements.remove(i);
                layout.elements.insert(0, el);
                out.changed = true;
            }
        }
        if ui.button(RichText::new("Delete").color(p.danger)).clicked() {
            ed.push_undo(layout);
            layout.elements.retain(|x| x.id != sid);
            ed.selected = None;
            out.changed = true;
        }
    });
    if ed.selected == Some(sid) && e != snapshot {
        if let Some(slot) = layout.get_mut(sid) {
            // One undo step per edit burst is enough: push when the kind or rect changes.
            *slot = e;
        }
        layout.sanitize();
        out.changed = true;
    }
    out
}

/// Shape, roundness and which corners.
pub fn corner_editor(ui: &mut Ui, p: &Palette, c: &mut CornerStyle, id: &str) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for shape in CornerShape::ALL {
            let (rect, resp) = ui.allocate_exact_size(vec2(46.0, 34.0), Sense::click());
            let on = c.shape == shape;
            let style = CornerStyle { shape, radius: 9.0, corners: c.corners };
            crate::shapes::paint(ui.painter(), rect.shrink(3.0), &style, if on { p.accent } else { p.button }, Stroke::NONE);
            let resp = resp.on_hover_text(shape.label());
            if resp.clicked() {
                c.shape = shape;
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Roundness");
        changed |= crate::widgets::slider(ui, p, &mut c.radius, 0.0..=60.0, 1.0, |v| format!("{v:.0} px")).changed();
    });
    ui.horizontal(|ui| {
        ui.label("Corners");
        for (i, name) in ["↖", "↗", "↘", "↙"].iter().enumerate() {
            if widgets::chip(ui, p, *name, c.corners[i]).on_hover_text(["Top left", "Top right", "Bottom right", "Bottom left"][i]).clicked() {
                c.corners[i] = !c.corners[i];
                changed = true;
            }
        }
    });
    let _ = id;
    let _ = Color32::TRANSPARENT;
    changed
}
