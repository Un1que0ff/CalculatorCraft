//! Quick answers: type two numbers and see every common answer at once
//! (what % of, % change, add / remove a %…), plus ready-made everyday formulas.

use super::{Out, PanelCx, handle_result};
use crate::format::plain_number;
use crate::widgets::{self, icon, num_input, result_line};
use eframe::egui::{self, RichText, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formula {
    Vat,
    Margin,
    Proportion,
    Split,
    Tip,
    Loan,
    Compound,
    UnitPrice,
    Stats,
}

impl Formula {
    pub const ALL: [Formula; 9] = [
        Formula::Vat,
        Formula::Margin,
        Formula::Proportion,
        Formula::Split,
        Formula::Tip,
        Formula::Loan,
        Formula::Compound,
        Formula::UnitPrice,
        Formula::Stats,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Formula::Vat => "Tax / VAT",
            Formula::Margin => "Margin and markup",
            Formula::Proportion => "Rule of three",
            Formula::Split => "Split by ratio",
            Formula::Tip => "Tip and split the bill",
            Formula::Loan => "Loan payment",
            Formula::Compound => "Savings and interest",
            Formula::UnitPrice => "Which is cheaper",
            Formula::Stats => "Average of a list",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Formula::Vat => "receipt",
            Formula::Margin => "tag",
            Formula::Proportion => "scales",
            Formula::Split => "chart-pie-slice",
            Formula::Tip => "fork-knife",
            Formula::Loan => "bank",
            Formula::Compound => "piggy-bank",
            Formula::UnitPrice => "shopping-cart",
            Formula::Stats => "chart-bar",
        }
    }
}

pub struct QuickState {
    pub a: f64,
    pub b: f64,
    pub formula: Formula,
    pub vat_rate: f64,
    pub vat_amount: f64,
    pub vat_included: bool,
    pub cost: f64,
    pub price: f64,
    pub prop: [f64; 3],
    pub split_total: f64,
    pub split_parts: String,
    pub bill: f64,
    pub tip: f64,
    pub people: f64,
    pub loan: f64,
    pub loan_rate: f64,
    pub loan_years: f64,
    pub save_start: f64,
    pub save_monthly: f64,
    pub save_rate: f64,
    pub save_years: f64,
    pub unit: [f64; 4],
    pub list: String,
}

impl Default for QuickState {
    fn default() -> Self {
        Self {
            a: 25.0,
            b: 200.0,
            formula: Formula::Vat,
            vat_rate: 20.0,
            vat_amount: 100.0,
            vat_included: false,
            cost: 80.0,
            price: 100.0,
            prop: [2.0, 5.0, 10.0],
            split_total: 1000.0,
            split_parts: "1 : 2".into(),
            bill: 60.0,
            tip: 10.0,
            people: 3.0,
            loan: 200_000.0,
            loan_rate: 6.0,
            loan_years: 25.0,
            save_start: 1000.0,
            save_monthly: 100.0,
            save_rate: 5.0,
            save_years: 10.0,
            unit: [3.5, 500.0, 5.0, 750.0],
            list: "12, 15, 9, 20, 15".into(),
        }
    }
}

// ---------------------------------------------------------------- maths

fn finite(v: f64) -> Option<f64> {
    v.is_finite().then_some(crate::engine::tidy(v))
}

/// A is what % of B.
pub fn pct_of(a: f64, b: f64) -> Option<f64> {
    if b == 0.0 { None } else { finite(a / b * 100.0) }
}

/// % change going from A to B.
pub fn change(a: f64, b: f64) -> Option<f64> {
    if a == 0.0 { None } else { finite((b - a) / a.abs() * 100.0) }
}

/// % difference between A and B (compared with their average).
pub fn pct_diff(a: f64, b: f64) -> Option<f64> {
    let avg = (a.abs() + b.abs()) / 2.0;
    if avg == 0.0 { None } else { finite((a - b).abs() / avg * 100.0) }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// "3 : 4" for whole numbers (simplified), else "1 : 1.333".
pub fn ratio_text(a: f64, b: f64) -> Option<String> {
    if a == 0.0 || b == 0.0 || !a.is_finite() || !b.is_finite() {
        return None;
    }
    let whole = |v: f64| (v - v.round()).abs() < 1e-9 && v.abs() < 1e15;
    if whole(a) && whole(b) {
        let (x, y) = (a.round().abs() as u64, b.round().abs() as u64);
        let g = gcd(x, y).max(1);
        let sign = if (a < 0.0) != (b < 0.0) { "−" } else { "" };
        return Some(format!("{sign}{} : {}", x / g, y / g));
    }
    let r = b / a;
    r.is_finite().then(|| format!("1 : {}", plain_number(crate::engine::tidy(r))))
}

/// Monthly payment of a loan (annuity).
pub fn loan_payment(amount: f64, yearly_rate: f64, years: f64) -> Option<f64> {
    let n = (years * 12.0).round();
    if n <= 0.0 {
        return None;
    }
    let r = yearly_rate / 100.0 / 12.0;
    if r == 0.0 { finite(amount / n) } else { finite(amount * r / (1.0 - (1.0 + r).powf(-n))) }
}

/// Savings after `years` with a monthly deposit, interest compounded monthly.
pub fn future_value(start: f64, monthly: f64, yearly_rate: f64, years: f64) -> Option<f64> {
    let n = (years * 12.0).round();
    let r = yearly_rate / 100.0 / 12.0;
    if r == 0.0 {
        return finite(start + monthly * n);
    }
    let g = (1.0 + r).powf(n);
    finite(start * g + monthly * (g - 1.0) / r)
}

/// Numbers in a list like "12, 15; 9 20". With a decimal comma, commas are decimals.
pub fn parse_list(text: &str, decimal: char) -> Vec<f64> {
    let seps: &[char] = if decimal == ',' { &[';', ' ', '\n', '\t'] } else { &[',', ';', ' ', '\n', '\t'] };
    text.split(seps).filter(|t| !t.trim().is_empty()).filter_map(|t| widgets::parse_input(t, decimal)).collect()
}

pub struct Stats {
    pub count: usize,
    pub sum: f64,
    pub mean: f64,
    pub median: f64,
    pub min: f64,
    pub max: f64,
    /// Sample standard deviation (n − 1).
    pub sd: Option<f64>,
}

pub fn stats(v: &[f64]) -> Option<Stats> {
    if v.is_empty() {
        return None;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let sum: f64 = s.iter().sum();
    let mean = sum / n as f64;
    let median = if n % 2 == 1 { s[n / 2] } else { (s[n / 2 - 1] + s[n / 2]) / 2.0 };
    let sd = (n > 1).then(|| (s.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt());
    Some(Stats { count: n, sum, mean, median, min: s[0], max: s[n - 1], sd })
}

// ---------------------------------------------------------------- pieces

/// A number for the answer list: the user's rounding, but at most 10 significant
/// digits when it is set to "all digits" (Copy and Use still take the full value).
fn show(cx: &PanelCx, v: f64) -> String {
    match cx.fmt.precision {
        crate::format::Precision::Full => cx.sig(v, 10),
        _ => cx.num(v),
    }
}

/// A number field with a ▾ menu to take the display number, a saved number or a recent answer.
fn input(ui: &mut Ui, cx: &PanelCx, id: &str, label: &str, v: &mut f64, unit: &str) {
    ui.label(RichText::new(label).color(cx.p.text));
    ui.horizontal(|ui| {
        num_input(ui, ("quick", id), v, cx.decimal, 110.0);
        if !cx.picks.is_empty() {
            ui.menu_button(icon("caret-down", cx.icons, 12.0), |ui| {
                ui.set_min_width(220.0);
                ui.label(RichText::new("Use a number").small().color(cx.p.dim));
                for (name, value) in cx.picks {
                    if ui.button(format!("{name}   {}", show(cx, *value))).clicked() {
                        *v = *value;
                        ui.data_mut(|d| d.remove::<String>(ui.make_persistent_id(("quick", id))));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Take the calculator's number, a saved number or a recent answer");
        }
        if !unit.is_empty() {
            ui.label(RichText::new(unit).color(cx.p.dim));
        }
    });
    ui.end_row();
}

/// One answer: label, value, and copy / use / save buttons.
fn answer(ui: &mut Ui, cx: &PanelCx, out: &mut Vec<Out>, label: &str, value: Option<f64>, suffix: &str) {
    let p = cx.p;
    ui.horizontal(|ui| {
        let text = match value {
            Some(v) => format!("{}{suffix}", show(cx, v)),
            None => "—".to_string(),
        };
        ui.label(RichText::new(label).color(p.dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(v) = value {
                if ui.add(egui::Button::new(icon("bookmark-simple", cx.icons, 13.0).color(p.dim)).frame(false)).on_hover_text("Save this number").clicked() {
                    out.push(Out::Save(v, label.trim_end_matches(['=', ' ']).to_string()));
                }
                if ui.add(egui::Button::new(icon("copy", cx.icons, 13.0).color(p.dim)).frame(false)).on_hover_text("Copy").clicked() {
                    ui.ctx().copy_text(plain_number(v));
                    out.push(Out::Toast(format!("Copied {}", plain_number(v))));
                }
                if ui.add(egui::Button::new(RichText::new("Use").small().color(p.accent)).frame(false)).on_hover_text("Put this number on the calculator display").clicked() {
                    out.push(Out::Use(v));
                }
            }
            ui.label(RichText::new(text).strong().size(16.0).color(p.display_text).family(crate::fonts::display_family()));
        });
    });
}

fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(("quick-grid", id)).num_columns(2).spacing([14.0, 8.0]).show(ui, add);
}

// ---------------------------------------------------------------- the panel

pub fn ui(ui: &mut Ui, st: &mut QuickState, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    ui.horizontal(|ui| {
        ui.label(icon("lightning", cx.icons, 18.0).color(p.accent));
        ui.label(RichText::new("Quick answers").strong());
    });
    ui.add_space(4.0);
    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::vertical(), |ui| {
        let w = ui.available_width();
        if w > 980.0 {
            // Wide window: the two sections side by side.
            ui.columns(2, |c| {
                c[0].set_max_width(c[0].available_width().min(760.0));
                two_numbers(&mut c[0], st, cx, &mut out);
                c[1].set_max_width(c[1].available_width().min(760.0));
                formulas(&mut c[1], st, cx, &mut out);
            });
        } else {
            ui.set_max_width(w.min(760.0));
            two_numbers(ui, st, cx, &mut out);
            formulas(ui, st, cx, &mut out);
        }
    });
    out
}

/// Two numbers, every answer.
fn two_numbers(ui: &mut Ui, st: &mut QuickState, cx: &PanelCx, out: &mut Vec<Out>) {
    let p = cx.p;
    {
        widgets::section(ui, p, "Two numbers", |ui| {
            grid(ui, "ab", |ui| {
                input(ui, cx, "a", "A", &mut st.a, "");
                input(ui, cx, "b", "B", &mut st.b, "");
            });
            ui.horizontal(|ui| {
                if ui.small_button("Swap A and B").clicked() {
                    std::mem::swap(&mut st.a, &mut st.b);
                    ui.data_mut(|d| {
                        d.remove::<String>(ui.make_persistent_id(("quick", "a")));
                        d.remove::<String>(ui.make_persistent_id(("quick", "b")));
                    });
                }
                ui.label(RichText::new("Fields take calculations too, like 1200*12").small().color(p.dim));
            });
            ui.add_space(4.0);
            let (a, b) = (st.a, st.b);
            let (ta, tb) = (show(cx, a), show(cx, b));
            answer(ui, cx, out, &format!("{ta} is what % of {tb}"), pct_of(a, b), " %");
            answer(ui, cx, out, &format!("{tb} is what % of {ta}"), pct_of(b, a), " %");
            answer(ui, cx, out, &format!("{ta} % of {tb} ="), finite(b * a / 100.0), "");
            answer(ui, cx, out, &format!("{tb} % of {ta} ="), finite(a * b / 100.0), "");
            let ch = change(a, b);
            let word = match ch {
                Some(c) if c > 0.0 => "increase",
                Some(c) if c < 0.0 => "decrease",
                _ => "change",
            };
            answer(ui, cx, out, &format!("From {ta} to {tb} ({word})"), ch, " %");
            answer(ui, cx, out, &format!("{tb} plus {ta} % ="), finite(b * (1.0 + a / 100.0)), "");
            answer(ui, cx, out, &format!("{tb} minus {ta} % ="), finite(b * (1.0 - a / 100.0)), "");
            answer(ui, cx, out, &format!("{ta} is {tb} % of"), if b == 0.0 { None } else { finite(a / (b / 100.0)) }, "");
            answer(ui, cx, out, &format!("{tb} − {ta} ="), finite(b - a), "");
            answer(ui, cx, out, "% difference (to their average)", pct_diff(a, b), " %");
            answer(ui, cx, out, "Average", finite((a + b) / 2.0), "");
            answer(ui, cx, out, &format!("{ta} ÷ {tb} ="), if b == 0.0 { None } else { finite(a / b) }, "");
            if let Some(r) = ratio_text(a, b) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ratio A : B").color(p.dim));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(r).strong().size(16.0).color(p.display_text));
                    });
                });
            }
        });

    }
}

/// Ready-made everyday formulas.
fn formulas(ui: &mut Ui, st: &mut QuickState, cx: &PanelCx, out: &mut Vec<Out>) {
    let p = cx.p;
    {
        widgets::section(ui, p, "Everyday formulas", |ui| {
            ui.horizontal_wrapped(|ui| {
                for f in Formula::ALL {
                    let on = st.formula == f;
                    let text = format!("{}  {}", widgets::icon_char(f.icon()).map(String::from).unwrap_or_default(), f.label());
                    if widgets::chip(ui, p, text, on).clicked() {
                        st.formula = f;
                    }
                }
            });
            ui.add_space(6.0);
            formula_ui(ui, st, cx, out);
        });
    }
}

fn formula_ui(ui: &mut Ui, st: &mut QuickState, cx: &PanelCx, out: &mut Vec<Out>) {
    let p = cx.p;
    match st.formula {
        Formula::Vat => {
            ui.horizontal(|ui| {
                widgets::segmented(ui, p, &mut st.vat_included, &[(false, "Price without tax"), (true, "Price with tax")]);
            });
            grid(ui, "vat", |ui| {
                input(ui, cx, "vat-amount", "Price", &mut st.vat_amount, "");
                input(ui, cx, "vat-rate", "Tax rate", &mut st.vat_rate, "%");
            });
            let r = st.vat_rate / 100.0;
            let (net, gross) = if st.vat_included { (st.vat_amount / (1.0 + r), st.vat_amount) } else { (st.vat_amount, st.vat_amount * (1.0 + r)) };
            handle_result(out, result_line(ui, p, cx.icons, if st.vat_included { "Without tax" } else { "With tax" }, finite(if st.vat_included { net } else { gross }), &cx.fixed(if st.vat_included { net } else { gross }, 2), "", ""));
            answer(ui, cx, out, "Tax part", finite(gross - net), "");
            answer(ui, cx, out, "Without tax", finite(net), "");
            answer(ui, cx, out, "With tax", finite(gross), "");
        }
        Formula::Margin => {
            grid(ui, "margin", |ui| {
                input(ui, cx, "cost", "Cost", &mut st.cost, "");
                input(ui, cx, "price", "Selling price", &mut st.price, "");
            });
            let profit = st.price - st.cost;
            handle_result(out, result_line(ui, p, cx.icons, "Profit", finite(profit), &cx.fixed(profit, 2), "", ""));
            answer(ui, cx, out, "Margin (profit ÷ price)", pct_of(profit, st.price), " %");
            answer(ui, cx, out, "Markup (profit ÷ cost)", pct_of(profit, st.cost), " %");
            ui.label(RichText::new("Price for a margin of M %: cost ÷ (1 − M/100). For a markup of K %: cost × (1 + K/100).").small().color(p.dim));
        }
        Formula::Proportion => {
            ui.label(RichText::new("A is to B as C is to X").color(p.dim));
            grid(ui, "prop", |ui| {
                input(ui, cx, "pa", "A", &mut st.prop[0], "");
                input(ui, cx, "pb", "B", &mut st.prop[1], "");
                input(ui, cx, "pc", "C", &mut st.prop[2], "");
            });
            let x = if st.prop[0] == 0.0 { None } else { finite(st.prop[1] * st.prop[2] / st.prop[0]) };
            handle_result(out, result_line(ui, p, cx.icons, "X = B × C ÷ A", x, &x.map(|v| show(cx, v)).unwrap_or("—".into()), "", ""));
            ui.label(RichText::new("Example: 2 kg cost 5, how much do 10 kg cost? A = 2, B = 5, C = 10.").small().color(p.dim));
        }
        Formula::Split => {
            grid(ui, "split", |ui| {
                input(ui, cx, "split-total", "Amount", &mut st.split_total, "");
                ui.label("Parts");
                ui.add(egui::TextEdit::singleline(&mut st.split_parts).desired_width(140.0).hint_text("1 : 2 : 3"));
                ui.end_row();
            });
            let parts: Vec<f64> = st.split_parts.split([':', '/', ';']).filter_map(|t| widgets::parse_input(t, cx.decimal)).filter(|v| *v > 0.0).collect();
            let total: f64 = parts.iter().sum();
            if parts.is_empty() || total == 0.0 {
                ui.label(RichText::new("Type the parts like 1 : 2 : 3").color(p.dim));
            } else {
                for (i, part) in parts.iter().enumerate() {
                    answer(ui, cx, out, &format!("Part {} ({})", i + 1, show(cx, *part)), finite(st.split_total * part / total), "");
                }
            }
        }
        Formula::Tip => {
            grid(ui, "tip", |ui| {
                input(ui, cx, "bill", "Bill", &mut st.bill, "");
                input(ui, cx, "tip", "Tip", &mut st.tip, "%");
                input(ui, cx, "people", "People", &mut st.people, "");
            });
            let tip = st.bill * st.tip / 100.0;
            let total = st.bill + tip;
            let n = st.people.round().max(1.0);
            handle_result(out, result_line(ui, p, cx.icons, "Each person pays", finite(total / n), &cx.fixed(total / n, 2), "", ""));
            answer(ui, cx, out, "Tip", finite(tip), "");
            answer(ui, cx, out, "Total with tip", finite(total), "");
        }
        Formula::Loan => {
            grid(ui, "loan", |ui| {
                input(ui, cx, "loan", "Amount", &mut st.loan, "");
                input(ui, cx, "loan-rate", "Interest", &mut st.loan_rate, "% a year");
                input(ui, cx, "loan-years", "Term", &mut st.loan_years, "years");
            });
            let m = loan_payment(st.loan, st.loan_rate, st.loan_years);
            handle_result(out, result_line(ui, p, cx.icons, "Monthly payment", m, &m.map(|v| cx.fixed(v, 2)).unwrap_or("—".into()), "", ""));
            if let Some(m) = m {
                let total = m * (st.loan_years * 12.0).round();
                answer(ui, cx, out, "Total paid", finite(total), "");
                answer(ui, cx, out, "Total interest", finite(total - st.loan), "");
            }
            ui.label(RichText::new("Equal monthly payments (annuity). Banks may add fees.").small().color(p.dim));
        }
        Formula::Compound => {
            grid(ui, "save", |ui| {
                input(ui, cx, "save-start", "Start with", &mut st.save_start, "");
                input(ui, cx, "save-monthly", "Add every month", &mut st.save_monthly, "");
                input(ui, cx, "save-rate", "Interest", &mut st.save_rate, "% a year");
                input(ui, cx, "save-years", "For", &mut st.save_years, "years");
            });
            let fv = future_value(st.save_start, st.save_monthly, st.save_rate, st.save_years);
            handle_result(out, result_line(ui, p, cx.icons, "You will have", fv, &fv.map(|v| cx.fixed(v, 2)).unwrap_or("—".into()), "", "Interest added every month"));
            if let Some(fv) = fv {
                let paid = st.save_start + st.save_monthly * (st.save_years * 12.0).round();
                answer(ui, cx, out, "You put in", finite(paid), "");
                answer(ui, cx, out, "Interest earned", finite(fv - paid), "");
            }
        }
        Formula::UnitPrice => {
            grid(ui, "unit", |ui| {
                input(ui, cx, "ua-price", "Price of A", &mut st.unit[0], "");
                input(ui, cx, "ua-amount", "Amount of A", &mut st.unit[1], "g, ml, pcs…");
                input(ui, cx, "ub-price", "Price of B", &mut st.unit[2], "");
                input(ui, cx, "ub-amount", "Amount of B", &mut st.unit[3], "");
            });
            let ua = if st.unit[1] == 0.0 { None } else { finite(st.unit[0] / st.unit[1]) };
            let ub = if st.unit[3] == 0.0 { None } else { finite(st.unit[2] / st.unit[3]) };
            answer(ui, cx, out, "A per unit", ua, "");
            answer(ui, cx, out, "B per unit", ub, "");
            if let (Some(a), Some(b)) = (ua, ub) {
                let (name, cheap, dear) = if a < b { ("A", a, b) } else { ("B", b, a) };
                let text = if a == b { "Both cost the same per unit".to_string() } else { format!("{name} is cheaper by {} % per unit", cx.fixed((dear - cheap) / dear * 100.0, 1)) };
                ui.label(RichText::new(text).strong().color(p.accent));
            }
        }
        Formula::Stats => {
            ui.label(RichText::new(if cx.decimal == ',' { "Numbers separated by ; or spaces" } else { "Numbers separated by commas or spaces" }).color(p.dim));
            ui.add(egui::TextEdit::multiline(&mut st.list).desired_rows(3).desired_width(f32::INFINITY));
            let v = parse_list(&st.list, cx.decimal);
            match stats(&v) {
                None => {
                    ui.label(RichText::new("Type some numbers").color(p.dim));
                }
                Some(s) => {
                    handle_result(out, result_line(ui, p, cx.icons, "Average (mean)", finite(s.mean), &show(cx, s.mean), "", &format!("{} numbers", s.count)));
                    answer(ui, cx, out, "Median", finite(s.median), "");
                    answer(ui, cx, out, "Sum", finite(s.sum), "");
                    answer(ui, cx, out, "Smallest", finite(s.min), "");
                    answer(ui, cx, out, "Largest", finite(s.max), "");
                    answer(ui, cx, out, "Range", finite(s.max - s.min), "");
                    answer(ui, cx, out, "Standard deviation (sample)", s.sd.and_then(finite), "");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_answers() {
        assert_eq!(pct_of(25.0, 200.0), Some(12.5));
        assert_eq!(pct_of(1.0, 0.0), None);
        assert_eq!(change(80.0, 100.0), Some(25.0));
        assert_eq!(change(100.0, 80.0), Some(-20.0));
        assert_eq!(pct_diff(90.0, 110.0), Some(20.0));
    }

    #[test]
    fn ratios() {
        assert_eq!(ratio_text(6.0, 8.0).as_deref(), Some("3 : 4"));
        assert_eq!(ratio_text(2.0, 3.0).as_deref(), Some("2 : 3"));
        assert_eq!(ratio_text(0.5, 2.0).as_deref(), Some("1 : 4"));
        assert_eq!(ratio_text(0.0, 2.0), None);
    }

    #[test]
    fn money() {
        // 100 000 over 10 years at 0 % = 833.33 a month.
        assert!((loan_payment(100_000.0, 0.0, 10.0).unwrap() - 833.333_333_333).abs() < 1e-6);
        // Standard example: 200 000 at 6 % for 30 years ≈ 1199.10.
        assert!((loan_payment(200_000.0, 6.0, 30.0).unwrap() - 1199.10).abs() < 0.01);
        assert_eq!(future_value(1000.0, 100.0, 0.0, 1.0), Some(2200.0));
        assert!((future_value(1000.0, 0.0, 12.0, 1.0).unwrap() - 1126.825_030_131_97).abs() < 1e-6);
    }

    #[test]
    fn lists() {
        assert_eq!(parse_list("12, 15, 9 20", '.'), vec![12.0, 15.0, 9.0, 20.0]);
        assert_eq!(parse_list("1,5; 2,5", ','), vec![1.5, 2.5]);
        let s = stats(&[12.0, 15.0, 9.0, 20.0, 15.0]).unwrap();
        assert_eq!(s.count, 5);
        assert_eq!(s.median, 15.0);
        assert_eq!(s.mean, 14.2);
        assert_eq!(s.min, 9.0);
        assert!(stats(&[]).is_none());
    }
}
