//! Panels that can be placed on any tab: quick answers, medical, units, sizes, currency, history.

pub mod currency;
pub mod history;
pub mod medical;
pub mod quick;
pub mod sizes;
pub mod units;

use crate::format::NumFormat;
use crate::settings::IconStyle;
use crate::theme::Palette;

/// What a panel needs to know about the app.
pub struct PanelCx<'a> {
    pub p: &'a Palette,
    pub icons: IconStyle,
    pub decimal: char,
    pub fmt: NumFormat,
    /// The number on the calculator display right now.
    pub display_value: Option<f64>,
    /// Numbers a field can take with one click: the display, recent answers, saved numbers.
    pub picks: &'a [(String, f64)],
    /// Free space right of the panel's content where a scroll bar may go (px).
    pub room: f32,
}

/// What a panel asks the app to do.
pub enum Out {
    /// Put this number on the display.
    Use(f64),
    /// Insert this number into the expression.
    Insert(f64),
    /// Open the "save number" dialog with this number and name.
    Save(f64, String),
    /// Edit a saved number.
    EditSaved(u64),
    /// Edit the comment / colour of a history entry.
    EditHistory(u64),
    Toast(String),
}

impl<'a> PanelCx<'a> {
    pub fn num(&self, v: f64) -> String {
        crate::format::format_number(v, &self.fmt)
    }
    /// Rounded to `n` significant digits (exchange rates), with the user's separators.
    pub fn sig(&self, v: f64, n: i32) -> String {
        let r = if v == 0.0 || !v.is_finite() {
            v
        } else {
            let d = n - 1 - v.abs().log10().floor() as i32;
            let m = 10f64.powi(d);
            crate::engine::tidy((v * m).round() / m)
        };
        crate::format::format_number(r, &NumFormat { precision: crate::format::Precision::Full, ..self.fmt })
    }
    /// Rounded to `d` decimals, with the user's separators.
    pub fn fixed(&self, v: f64, d: u8) -> String {
        crate::format::format_number(v, &NumFormat { precision: crate::format::Precision::Fixed(d), ..self.fmt })
    }
}

pub fn handle_result(out: &mut Vec<Out>, a: crate::widgets::ResultAction) {
    match a {
        crate::widgets::ResultAction::None => {}
        crate::widgets::ResultAction::Use(v) => out.push(Out::Use(v)),
        crate::widgets::ResultAction::Save(v, name) => out.push(Out::Save(v, name)),
    }
}
