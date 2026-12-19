//! Size charts: shoes, rings, clothes, hats, paper, and screen sizes.
//! Sizes vary by brand: the charts are a guide.

use super::{Out, PanelCx, handle_result};
use crate::widgets::{self, num_input, result_line};
use eframe::egui::{self, RichText, Ui};
use std::sync::OnceLock;

pub struct SizeTable {
    pub name: &'static str,
    pub icon: &'static str,
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
    pub note: &'static str,
}

fn rows(data: &[&[&str]]) -> Vec<Vec<String>> {
    data.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
}

fn uk_ring(us: f64) -> &'static str {
    const L: [&str; 21] = ["F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "Y", "Z", "Z+1"];
    let i = ((us - 3.0) * 2.0).round().clamp(0.0, 20.0) as usize;
    L[i]
}

pub fn tables() -> &'static [SizeTable] {
    static T: OnceLock<Vec<SizeTable>> = OnceLock::new();
    T.get_or_init(|| {
        let mut ring_rows = Vec::new();
        let mut us = 3.0;
        while us <= 13.0 + 1e-9 {
            let d = 11.63 + 0.8128 * us;
            let c = std::f64::consts::PI * d;
            ring_rows.push(vec![format!("{us}"), uk_ring(us).to_string(), format!("{:.0}", c), format!("{:.1}", d), format!("{:.1}", c)]);
            us += 0.5;
        }
        vec![
            SizeTable {
                name: "Shoes",
                icon: "sneaker",
                headers: vec!["EU", "UK", "US men", "US women", "Foot cm", "Japan"],
                rows: rows(&[
                    &["35", "2.5", "3.5", "5", "22.5", "22.5"],
                    &["36", "3.5", "4.5", "6", "23", "23"],
                    &["37", "4", "5", "6.5", "23.5", "23.5"],
                    &["38", "5", "6", "7.5", "24", "24"],
                    &["39", "6", "7", "8.5", "25", "25"],
                    &["40", "6.5", "7.5", "9", "25.5", "25.5"],
                    &["41", "7", "8", "9.5", "26", "26"],
                    &["42", "8", "9", "10.5", "26.5", "26.5"],
                    &["43", "9", "10", "11.5", "27.5", "27.5"],
                    &["44", "9.5", "10.5", "12", "28", "28"],
                    &["45", "10.5", "11.5", "13", "29", "29"],
                    &["46", "11", "12", "13.5", "29.5", "29.5"],
                    &["47", "12", "13", "14.5", "30.5", "30.5"],
                    &["48", "13", "14", "15.5", "31", "31"],
                ]),
                note: "Measure your foot from heel to the longest toe. Brands differ by up to a size.",
            },
            SizeTable {
                name: "Rings",
                icon: "circle-notch",
                headers: vec!["US / Canada", "UK / Australia", "EU / ISO", "Diameter mm", "Circumference mm"],
                rows: ring_rows,
                note: "EU / ISO size = inside circumference in mm.",
            },
            SizeTable {
                name: "Women's clothes",
                icon: "dress",
                headers: vec!["Letter", "EU / FR", "UK", "US", "Italy", "Bust cm", "Waist cm"],
                rows: rows(&[
                    &["XXS", "32", "4", "0", "36", "76–79", "58–61"],
                    &["XS", "34", "6", "2", "38", "80–83", "62–65"],
                    &["S", "36", "8", "4", "40", "84–87", "66–69"],
                    &["M", "38", "10", "6", "42", "88–91", "70–73"],
                    &["M", "40", "12", "8", "44", "92–95", "74–77"],
                    &["L", "42", "14", "10", "46", "96–99", "78–81"],
                    &["L", "44", "16", "12", "48", "100–104", "82–86"],
                    &["XL", "46", "18", "14", "50", "105–109", "87–91"],
                    &["XXL", "48", "20", "16", "52", "110–114", "92–96"],
                    &["3XL", "50", "22", "18", "54", "115–119", "97–101"],
                ]),
                note: "",
            },
            SizeTable {
                name: "Men's clothes",
                icon: "t-shirt",
                headers: vec!["Letter", "EU", "UK / US chest in", "Chest cm", "Waist cm", "Collar cm"],
                rows: rows(&[
                    &["XS", "44", "34", "86–89", "71–74", "36"],
                    &["S", "46", "36", "90–94", "75–79", "37–38"],
                    &["M", "48–50", "38–40", "95–102", "80–87", "39–40"],
                    &["L", "52–54", "42–44", "103–110", "88–95", "41–42"],
                    &["XL", "56", "46", "111–118", "96–103", "43–44"],
                    &["XXL", "58", "48", "119–126", "104–111", "45–46"],
                    &["3XL", "60", "50", "127–134", "112–119", "47–48"],
                ]),
                note: "",
            },
            SizeTable {
                name: "Hats",
                icon: "baseball-cap",
                headers: vec!["Letter", "Head cm", "US / UK fitted", "Head inches"],
                rows: rows(&[
                    &["XS", "53–54", "6 5/8 – 6 3/4", "20 7/8 – 21 1/4"],
                    &["S", "55–56", "6 7/8 – 7", "21 5/8 – 22"],
                    &["M", "57–58", "7 1/8 – 7 1/4", "22 3/8 – 22 3/4"],
                    &["L", "59–60", "7 3/8 – 7 1/2", "23 1/8 – 23 1/2"],
                    &["XL", "61–62", "7 5/8 – 7 3/4", "24 – 24 3/8"],
                    &["XXL", "63–64", "7 7/8 – 8", "24 3/4 – 25 1/8"],
                ]),
                note: "Measure around the head, 1 cm above the ears.",
            },
            SizeTable {
                name: "Paper",
                icon: "file",
                headers: vec!["Format", "Millimetres", "Inches"],
                rows: [
                    ("A0", 841.0, 1189.0),
                    ("A1", 594.0, 841.0),
                    ("A2", 420.0, 594.0),
                    ("A3", 297.0, 420.0),
                    ("A4", 210.0, 297.0),
                    ("A5", 148.0, 210.0),
                    ("A6", 105.0, 148.0),
                    ("A7", 74.0, 105.0),
                    ("A8", 52.0, 74.0),
                    ("B4", 250.0, 353.0),
                    ("B5", 176.0, 250.0),
                    ("C4 envelope", 229.0, 324.0),
                    ("C5 envelope", 162.0, 229.0),
                    ("DL envelope", 110.0, 220.0),
                    ("Letter", 215.9, 279.4),
                    ("Legal", 215.9, 355.6),
                    ("Tabloid", 279.4, 431.8),
                    ("Executive", 184.15, 266.7),
                ]
                .iter()
                .map(|(n, w, h)| vec![n.to_string(), format!("{} × {}", w, h), format!("{:.2} × {:.2}", w / 25.4, h / 25.4)])
                .collect(),
                note: "",
            },
        ]
    })
}

pub struct SizesState {
    pub table: usize,
    pub column: usize,
    pub find: String,
    pub screen_in: f64,
    pub aspect: (f64, f64),
}

impl Default for SizesState {
    fn default() -> Self {
        Self { table: 0, column: 0, find: String::new(), screen_in: 27.0, aspect: (16.0, 9.0) }
    }
}

/// Number at the start of a cell ("23.5", "76–79" -> 76, "6 5/8" -> 6).
fn cell_num(s: &str) -> Option<f64> {
    let t: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    t.parse().ok()
}

pub fn ui(ui: &mut Ui, st: &mut SizesState, cx: &PanelCx) -> Vec<Out> {
    let mut out = Vec::new();
    let p = cx.p;
    let tables = tables();
    ui.horizontal_wrapped(|ui| {
        for (i, t) in tables.iter().enumerate() {
            let text = RichText::new(format!("{} {}", widgets::icon_char(t.icon).map(String::from).unwrap_or_default(), t.name));
            if widgets::chip(ui, p, text, st.table == i).clicked() {
                st.table = i;
                st.column = 0;
            }
        }
        let text = RichText::new(format!("{} Screens", widgets::icon_char("monitor").map(String::from).unwrap_or_default()));
        if widgets::chip(ui, p, text, st.table == tables.len()).clicked() {
            st.table = tables.len();
        }
    });
    ui.add_space(8.0);
    if st.table >= tables.len() {
        // Screen size from diagonal and aspect ratio.
        ui.horizontal(|ui| {
            ui.label("Diagonal");
            num_input(ui, "screen-in", &mut st.screen_in, cx.decimal, 70.0);
            ui.label(RichText::new("inches").color(p.dim));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Aspect");
            for (a, b) in [(16.0, 9.0), (16.0, 10.0), (21.0, 9.0), (32.0, 9.0), (4.0, 3.0), (3.0, 2.0), (1.0, 1.0)] {
                if widgets::chip(ui, p, format!("{a}:{b}"), st.aspect == (a, b)).clicked() {
                    st.aspect = (a, b);
                }
            }
        });
        let (a, b) = st.aspect;
        let k = st.screen_in / (a * a + b * b).sqrt();
        let (w, h) = (a * k, b * k);
        handle_result(&mut out, result_line(ui, p, cx.icons, "Width", Some(w * 2.54), &cx.fixed(w * 2.54, 1), "cm", &format!("{} in", cx.fixed(w, 1))));
        handle_result(&mut out, result_line(ui, p, cx.icons, "Height", Some(h * 2.54), &cx.fixed(h * 2.54, 1), "cm", &format!("{} in", cx.fixed(h, 1))));
        ui.label(RichText::new(format!("Diagonal {} cm · area {} cm²", cx.fixed(st.screen_in * 2.54, 1), cx.fixed(w * h * 6.4516, 0))).color(p.dim));
        return out;
    }
    let t = &tables[st.table];
    st.column = st.column.min(t.headers.len() - 1);
    ui.horizontal(|ui| {
        ui.label("Find");
        egui::ComboBox::from_id_salt("size-col").selected_text(t.headers[st.column]).show_ui(ui, |ui| {
            for (i, h) in t.headers.iter().enumerate() {
                ui.selectable_value(&mut st.column, i, *h);
            }
        });
        ui.add(egui::TextEdit::singleline(&mut st.find).hint_text("size").desired_width(90.0));
    });
    // Row to highlight: exact text, else the nearest number.
    let q = st.find.trim().to_lowercase().replace(',', ".");
    let hit = if q.is_empty() {
        None
    } else {
        t.rows.iter().position(|r| r[st.column].to_lowercase() == q).or_else(|| {
            let v: f64 = q.parse().ok()?;
            t.rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| cell_num(&r[st.column]).map(|c| (i, (c - v).abs())))
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
        })
    };
    ui.add_space(6.0);
    crate::widgets::scroll_area(ui, cx.room, egui::ScrollArea::both(), |ui| {
        egui::Grid::new(("size-grid", st.table)).striped(true).num_columns(t.headers.len()).spacing([18.0, 6.0]).show(ui, |ui| {
            for (i, h) in t.headers.iter().enumerate() {
                let text = RichText::new(*h).small().strong().color(if i == st.column { p.accent } else { p.dim });
                if ui.add(egui::Label::new(text).sense(egui::Sense::click())).clicked() {
                    st.column = i;
                }
            }
            ui.end_row();
            for (ri, r) in t.rows.iter().enumerate() {
                for cell in r {
                    let mut text = RichText::new(cell);
                    if Some(ri) == hit {
                        text = text.strong().color(p.accent);
                    }
                    ui.label(text);
                }
                ui.end_row();
            }
        });
        if !t.note.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(t.note).small().color(p.dim));
        }
        ui.label(RichText::new("Sizes differ between brands: use the chart as a guide.").small().color(p.dim));
    });
    out
}
