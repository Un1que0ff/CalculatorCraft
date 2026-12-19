//! History and saved numbers panels.

use super::{Out, PanelCx};
use crate::format::{plain_number, pretty_expr};
use crate::history::{Store, when};
use crate::settings::Rgb;
use crate::theme::MARK_COLORS;
use crate::widgets::{self, icon};
use eframe::egui::{self, Color32, Margin, RichText, Sense, Stroke, Ui};

#[derive(Default)]
pub struct HistoryState {
    pub search: String,
    pub color: Option<Rgb>,
    pub saved_search: String,
    pub saved_color: Option<Rgb>,
    confirm_clear: bool,
}

fn color_filter(ui: &mut Ui, cx: &PanelCx, value: &mut Option<Rgb>, used: &[Rgb]) {
    ui.horizontal_wrapped(|ui| {
        if widgets::chip(ui, cx.p, "All", value.is_none()).clicked() {
            *value = None;
        }
        for (_, c) in MARK_COLORS {
            let rgb = Rgb::hex(c);
            if !used.contains(&rgb) {
                continue;
            }
            if widgets::swatch(ui, rgb.0, *value == Some(rgb), 20.0).clicked() {
                *value = if *value == Some(rgb) { None } else { Some(rgb) };
            }
        }
    });
}

fn small_icon_button(ui: &mut Ui, cx: &PanelCx, name: &str, tip: &str) -> bool {
    ui.add(egui::Button::new(icon(name, cx.icons, 14.0).color(cx.p.dim)).frame(false)).on_hover_text(tip).clicked()
}

pub fn history_ui(ui: &mut Ui, st: &mut HistoryState, store: &mut Store, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    ui.horizontal(|ui| {
        ui.label(icon("clock-counter-clockwise", cx.icons, 16.0).color(p.accent));
        ui.label(RichText::new(format!("History ({})", store.history.len())).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if st.confirm_clear {
                if ui.button(RichText::new("Clear all").color(p.danger)).clicked() {
                    store.clear_history(false);
                    st.confirm_clear = false;
                }
                if ui.button("Keep marked").on_hover_text("Keep entries with a comment, colour or pin").clicked() {
                    store.clear_history(true);
                    st.confirm_clear = false;
                }
                if ui.button("Cancel").clicked() {
                    st.confirm_clear = false;
                }
            } else if !store.history.is_empty() && small_icon_button(ui, cx, "trash", "Clear history") {
                st.confirm_clear = true;
            }
            ui.add(egui::TextEdit::singleline(&mut st.search).hint_text("Search…").desired_width(120.0));
        });
    });
    let used: Vec<Rgb> = store.history.iter().filter_map(|h| h.color).collect();
    if !used.is_empty() {
        color_filter(ui, cx, &mut st.color, &used);
    }
    let q = st.search.to_lowercase();
    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::vertical().stick_to_bottom(false), |ui| {
        if store.history.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Calculations you finish with = appear here.").color(p.dim)));
        }
        let mut delete = None;
        let mut toggle_pin = None;
        let mut last_day = String::new();
        for h in store.history.iter().rev() {
            if let Some(c) = st.color {
                if h.color != Some(c) {
                    continue;
                }
            }
            let value_text = cx.num(h.value);
            if !q.is_empty() && !h.expr.to_lowercase().contains(&q) && !h.comment.to_lowercase().contains(&q) && !value_text.contains(&q) && !plain_number(h.value).contains(&q) {
                continue;
            }
            let day = when(h.time).split(' ').next().unwrap_or("").to_string();
            if day != last_day && (day == "Today" || day == "Yesterday" || last_day.is_empty()) {
                ui.label(RichText::new(day.to_uppercase()).small().color(p.dim));
                last_day = day;
            }
            let frame = egui::Frame::new().fill(p.panel).corner_radius(ui.visuals().widgets.inactive.corner_radius).inner_margin(Margin::symmetric(10, 6)).stroke(Stroke::new(1.0, p.lines.gamma_multiply(0.5)));
            let resp = frame
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let Some(c) = h.color {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(4.0, 34.0), Sense::hover());
                            ui.painter().rect_filled(r, 2.0, c.0);
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("{} =", pretty_expr(&h.expr, &cx.fmt))).small().color(p.dim));
                            ui.label(RichText::new(&value_text).size(18.0).strong().color(p.text).family(crate::fonts::display_family()));
                            if !h.comment.is_empty() {
                                ui.label(RichText::new(&h.comment).italics().color(p.text));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            if small_icon_button(ui, cx, "x", "Delete") {
                                delete = Some(h.id);
                            }
                            if small_icon_button(ui, cx, "copy", "Copy") {
                                ui.ctx().copy_text(plain_number(h.value));
                                out.push(Out::Toast("Copied".into()));
                            }
                            if small_icon_button(ui, cx, "chat-text", "Comment and colour") {
                                out.push(Out::EditHistory(h.id));
                            }
                            if small_icon_button(ui, cx, "bookmark-simple", "Save this number") {
                                out.push(Out::Save(h.value, String::new()));
                            }
                            let pin = if h.pinned { "push-pin-slash" } else { "push-pin" };
                            if ui.add(egui::Button::new(icon(pin, cx.icons, 14.0).color(if h.pinned { p.accent } else { p.dim })).frame(false)).on_hover_text(if h.pinned { "Unpin" } else { "Pin (never removed by the history limit)" }).clicked() {
                                toggle_pin = Some(h.id);
                            }
                            ui.label(RichText::new(when(h.time)).small().color(p.dim));
                        });
                    });
                })
                .response
                .interact(Sense::click());
            if resp.clicked() {
                out.push(Out::Insert(h.value));
            }
            resp.on_hover_text("Click to put this number into the calculation");
            ui.add_space(2.0);
        }
        if let Some(id) = delete {
            store.history.retain(|h| h.id != id);
        }
        if let Some(id) = toggle_pin {
            if let Some(h) = store.entry_mut(id) {
                h.pinned = !h.pinned;
            }
        }
    });
    out
}

pub fn saved_ui(ui: &mut Ui, st: &mut HistoryState, store: &mut Store, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    ui.horizontal(|ui| {
        ui.label(icon("bookmarks-simple", cx.icons, 16.0).color(p.accent));
        ui.label(RichText::new(format!("Saved numbers ({})", store.saved.len())).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(RichText::new(format!("{} Add number", widgets::icon_char("plus").map(String::from).unwrap_or_default()))).on_hover_text("Type any number and keep it with a name, comment and colour").clicked() {
                out.push(Out::Save(cx.display_value.unwrap_or(0.0), String::new()));
            }
            ui.add(egui::TextEdit::singleline(&mut st.saved_search).hint_text("Search…").desired_width(110.0));
        });
    });
    let used: Vec<Rgb> = store.saved.iter().map(|n| n.color).collect();
    if store.saved.len() > 1 {
        color_filter(ui, cx, &mut st.saved_color, &used);
    }
    let q = st.saved_search.to_lowercase();
    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::vertical(), |ui| {
        if store.saved.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(RichText::new("Keep numbers here: press the bookmark button on the keypad, in the history, or Add number.").color(p.dim)));
        }
        let mut delete = None;
        let mut move_up = None;
        for (i, n) in store.saved.iter().enumerate() {
            if let Some(c) = st.saved_color {
                if n.color != c {
                    continue;
                }
            }
            let value_text = cx.num(n.value);
            if !q.is_empty() && !n.name.to_lowercase().contains(&q) && !n.comment.to_lowercase().contains(&q) && !value_text.contains(&q) {
                continue;
            }
            let frame = egui::Frame::new()
                .fill(crate::theme::mix(p.panel, n.color.0, 0.08))
                .corner_radius(ui.visuals().widgets.inactive.corner_radius)
                .inner_margin(Margin::symmetric(10, 6))
                .stroke(Stroke::new(1.0, n.color.0.gamma_multiply(0.55)));
            let resp = frame
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(icon(&n.icon, cx.icons, 22.0).color(n.color.0));
                        ui.vertical(|ui| {
                            if !n.name.is_empty() {
                                ui.label(RichText::new(&n.name).strong().color(p.text));
                            }
                            ui.label(RichText::new(&value_text).size(18.0).color(p.text).family(crate::fonts::display_family()));
                            if !n.comment.is_empty() {
                                ui.label(RichText::new(&n.comment).small().color(p.dim));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            if small_icon_button(ui, cx, "x", "Delete") {
                                delete = Some(n.id);
                            }
                            if small_icon_button(ui, cx, "pencil-simple", "Edit") {
                                out.push(Out::EditSaved(n.id));
                            }
                            if small_icon_button(ui, cx, "copy", "Copy") {
                                ui.ctx().copy_text(plain_number(n.value));
                                out.push(Out::Toast("Copied".into()));
                            }
                            if i > 0 && small_icon_button(ui, cx, "arrow-up", "Move up") {
                                move_up = Some(i);
                            }
                        });
                    });
                })
                .response
                .interact(Sense::click());
            if resp.clicked() {
                out.push(Out::Insert(n.value));
            }
            if resp.double_clicked() {
                out.push(Out::EditSaved(n.id));
            }
            ui.add_space(2.0);
        }
        if let Some(id) = delete {
            store.saved.retain(|n| n.id != id);
        }
        if let Some(i) = move_up {
            store.saved.swap(i, i - 1);
        }
    });
    let _ = Color32::TRANSPARENT;
    out
}
