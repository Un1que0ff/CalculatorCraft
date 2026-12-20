//! Currency and crypto conversion with offline rates and one Update button.

use super::{Out, PanelCx, handle_result};
use crate::rates::{self, Rates};
use crate::widgets::{self, num_input, result_line};
use eframe::egui::{self, RichText, Ui};
use std::sync::mpsc::{Receiver, channel};

type FetchResult = Result<(Rates, Option<String>), String>;

#[derive(Default)]
pub struct CurrencyState {
    pub amount: f64,
    fetching: Option<Receiver<FetchResult>>,
    message: Option<(String, bool)>,
    edit_rates: bool,
    rate_filter: String,
    new_code: String,
    new_rate: f64,
    add_fav: String,
}

impl CurrencyState {
    pub fn new() -> Self {
        Self { amount: 100.0, new_rate: 1.0, ..Default::default() }
    }
    /// Start downloading rates on a background thread.
    pub fn start_update(&mut self, ctx: &egui::Context, current: &Rates) {
        if self.fetching.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let old = current.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rates::fetch(&old));
            ctx.request_repaint();
        });
        self.fetching = Some(rx);
        self.message = None;
    }
    /// Pick up a finished download. Returns true when the rates changed.
    pub fn poll(&mut self, rates: &mut Rates) -> bool {
        let Some(rx) = &self.fetching else { return false };
        match rx.try_recv() {
            Ok(Ok((new, note))) => {
                *rates = new;
                let _ = rates.save();
                self.message = Some((note.unwrap_or_else(|| "Rates updated".into()), false));
                self.fetching = None;
                true
            }
            Ok(Err(e)) => {
                self.message = Some((format!("Could not update: {e}"), true));
                self.fetching = None;
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(_) => {
                self.fetching = None;
                false
            }
        }
    }
}

fn label(code: &str) -> String {
    let n = rates::name(code);
    if n.is_empty() { code.to_string() } else { format!("{code} · {n}") }
}

fn when(t: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_opt(t, 0).single().map(|d| d.format("%d %b %Y, %H:%M").to_string()).unwrap_or_default()
}

pub fn ui(ui: &mut Ui, st: &mut CurrencyState, rates: &mut Rates, from: &mut String, to: &mut String, favorites: &mut Vec<String>, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    st.poll(rates);
    let codes = rates.codes();
    let items: Vec<(String, String)> = codes.iter().map(|c| (c.clone(), label(c))).collect();

    // Status and the Update button.
    ui.horizontal(|ui| {
        let busy = st.fetching.is_some();
        let text = if busy { "Updating…" } else { "Update rates" };
        if ui.add_enabled(!busy, egui::Button::new(RichText::new(format!("{} {text}", widgets::icon_char("arrows-clockwise").map(String::from).unwrap_or_default())).color(p.on_accent)).fill(p.accent)).on_hover_text("Download today's rates once. They are kept until you press Update again.").clicked() {
            st.start_update(ui.ctx(), rates);
        }
        if busy {
            ui.spinner();
        }
        if rates.updated > 0 {
            ui.label(RichText::new(format!("Rates from {}", when(rates.updated))).color(p.dim)).on_hover_text(format!("Source: {}\nPublished: {}", rates.source, when(rates.source_time)));
        }
    });
    if let Some((m, err)) = &st.message {
        ui.label(RichText::new(m).color(if *err { p.danger } else { p.good }));
    }
    if rates.is_empty() {
        ui.add_space(10.0);
        widgets::section(ui, p, "No rates yet", |ui| {
            ui.label("Press Update rates to download currency and crypto rates once. CalculatorCraft keeps them between sessions and works offline until you press Update again.");
            ui.label(RichText::new("You can also type your own rates under Edit rates.").color(p.dim));
        });
    }
    ui.add_space(6.0);

    // Wraps: in a narrow window the second unit goes to the next line instead of off the edge.
    ui.horizontal_wrapped(|ui| {
        num_input(ui, "fx-amount", &mut st.amount, cx.decimal, 120.0);
        widgets::search_combo(ui, "fx-from", label(from), 170.0, &items, from);
        if ui.button(widgets::icon("arrows-left-right", cx.icons, 16.0)).on_hover_text("Swap").clicked() {
            std::mem::swap(from, to);
        }
        widgets::search_combo(ui, "fx-to", label(to), 170.0, &items, to);
        if let Some(v) = cx.display_value {
            if ui.button("From display").clicked() {
                st.amount = v;
            }
        }
    });
    ui.add_space(4.0);
    match rates.convert(st.amount, from, to) {
        Some(v) => {
            let one = rates.convert(1.0, from, to).unwrap_or(0.0);
            let back = rates.convert(1.0, to, from).unwrap_or(0.0);
            let note = format!("1 {from} = {} {to} · 1 {to} = {} {from}", cx.sig(one, 6), cx.sig(back, 6));
            handle_result(&mut out, result_line(ui, p, cx.icons, &format!("{} {from} =", cx.num(st.amount)), Some(v), &cx.fixed(v, if rates.is_crypto(to) { 8 } else { 2 }), to, &note));
        }
        None => {
            ui.label(RichText::new(format!("No rate for {from} or {to} yet")).color(p.dim));
        }
    }
    ui.add_space(6.0);

    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::vertical(), |ui| {
        widgets::section(ui, p, "Favourites", |ui| {
            let mut remove = None;
            egui::Grid::new("fx-favs").num_columns(3).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (i, code) in favorites.iter().enumerate() {
                    if ui.add(egui::Label::new(RichText::new(label(code)).color(p.text)).sense(egui::Sense::click())).on_hover_text("Convert to this").clicked() {
                        *to = code.clone();
                    }
                    match rates.convert(st.amount, from, code) {
                        Some(v) => ui.label(RichText::new(format!("{} {code}", cx.fixed(v, if rates.is_crypto(code) { 8 } else { 2 }))).strong()),
                        None => ui.label(RichText::new("—").color(p.dim)),
                    };
                    if ui.small_button(widgets::icon("x", cx.icons, 12.0)).on_hover_text("Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                favorites.remove(i);
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Add").color(p.dim));
                if widgets::search_combo(ui, "fx-addfav", "Choose…".into(), 180.0, &items, &mut st.add_fav) && !favorites.contains(&st.add_fav) {
                    favorites.push(st.add_fav.clone());
                }
            });
        });
        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new("Edit rates").color(p.text)).default_open(st.edit_rates).show(ui, |ui| {
            ui.label(RichText::new("Your own rate (units per 1 US dollar) wins over the downloaded one. Leave empty to use the downloaded rate.").small().color(p.dim));
            ui.add(egui::TextEdit::singleline(&mut st.rate_filter).hint_text("Filter…").desired_width(160.0));
            let f = st.rate_filter.to_lowercase();
            let mut changed = false;
            egui::Grid::new("fx-rates").num_columns(3).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                for code in &codes {
                    if !f.is_empty() && !label(code).to_lowercase().contains(&f) {
                        continue;
                    }
                    ui.label(label(code));
                    let downloaded = if code == "USD" { Some(1.0) } else { rates.fiat.get(code).copied().or_else(|| rates.crypto.get(code).map(|p| 1.0 / p)) };
                    ui.label(RichText::new(downloaded.map(|v| cx.num(v)).unwrap_or_else(|| "—".into())).color(p.dim));
                    let mut own = rates.manual.get(code).copied().unwrap_or(0.0);
                    let had = rates.manual.contains_key(code);
                    ui.horizontal(|ui| {
                        if num_input(ui, ("fx-own", code), &mut own, cx.decimal, 100.0).changed() {
                            if own > 0.0 {
                                rates.manual.insert(code.clone(), own);
                            } else {
                                rates.manual.remove(code);
                            }
                            changed = true;
                        }
                        if had && ui.small_button("Reset").clicked() {
                            rates.manual.remove(code);
                            changed = true;
                        }
                    });
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Own currency");
                ui.add(egui::TextEdit::singleline(&mut st.new_code).hint_text("CODE").desired_width(60.0));
                num_input(ui, "fx-newrate", &mut st.new_rate, cx.decimal, 90.0);
                ui.label(RichText::new("per 1 USD").color(p.dim));
                if ui.button("Add").clicked() && !st.new_code.trim().is_empty() && st.new_rate > 0.0 {
                    rates.manual.insert(st.new_code.trim().to_uppercase(), st.new_rate);
                    st.new_code.clear();
                    changed = true;
                }
            });
            if changed {
                let _ = rates.save();
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Fiat rates:").small().color(p.dim));
            ui.hyperlink_to(RichText::new("Rates By Exchange Rate API").small(), "https://www.exchangerate-api.com");
            ui.label(RichText::new("· Crypto: CoinGecko").small().color(p.dim));
        });
        // On its own line, so it wraps in a narrow window instead of running off the edge.
        ui.label(RichText::new("Rates are for information, not for trading.").small().color(p.dim));
    });
    out
}
