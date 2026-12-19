//! Layouts: every tab is a canvas measured in grid units (cols × rows). Each element
//! (the display, a button, a panel) has a rectangle on it. The canvas is stretched to
//! the window, so X and Y scale independently. The layout editor moves and resizes
//! elements in steps of `step` units and lines them up with each other.

use crate::engine::AngleMode;
use crate::format::Precision;
use crate::settings::{Rgb, TabKind};
use crate::shapes::CornerStyle;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Digit(u8),
    Dot,
    DoubleZero,
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Mod,
    Percent,
    Open,
    Close,
    Equals,
    Clear,
    ClearEntry,
    Backspace,
    Negate,
    Square,
    Cube,
    Reciprocal,
    Factorial,
    Sqrt,
    Cbrt,
    NthRoot,
    Exp10,
    ExpE,
    Abs,
    /// Inserts "name(".
    Func(String),
    /// Inserts a constant name (pi, e, …).
    Const(String),
    /// Inserts any text.
    Insert(String),
    Ans,
    Ee,
    MemClear,
    MemRecall,
    MemAdd,
    MemSub,
    MemStore,
    AngleCycle,
    PrecisionCycle,
    SaveNumber,
    Copy,
    Paste,
    Undo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonRole {
    Digit,
    Operator,
    Function,
    Equals,
    Clear,
    Tool,
}

pub struct LabelCtx {
    pub decimal: char,
    pub precision: Precision,
    pub angle: AngleMode,
}

/// What a button shows by default: text, and optionally an icon name.
pub struct DefaultLabel {
    pub text: String,
    pub icon: Option<&'static str>,
}

impl Action {
    pub fn role(&self) -> ButtonRole {
        use Action::*;
        match self {
            Digit(_) | Dot | DoubleZero => ButtonRole::Digit,
            Add | Sub | Mul | Div | Pow | Mod | Percent => ButtonRole::Operator,
            Equals => ButtonRole::Equals,
            Clear | ClearEntry | Backspace => ButtonRole::Clear,
            AngleCycle | PrecisionCycle | SaveNumber | Copy | Paste | Undo => ButtonRole::Tool,
            _ => ButtonRole::Function,
        }
    }

    pub fn label(&self, cx: &LabelCtx) -> DefaultLabel {
        use Action::*;
        let t = |s: &str| DefaultLabel { text: s.to_string(), icon: None };
        let i = |s: &str, icon: &'static str| DefaultLabel { text: s.to_string(), icon: Some(icon) };
        match self {
            Digit(d) => t(&d.to_string()),
            Dot => t(&cx.decimal.to_string()),
            DoubleZero => t("00"),
            Add => t("+"),
            Sub => t("−"),
            Mul => t("×"),
            Div => t("÷"),
            Pow => t("xʸ"),
            Mod => t("mod"),
            Percent => t("%"),
            Open => t("("),
            Close => t(")"),
            Equals => t("="),
            Clear => t("AC"),
            ClearEntry => t("CE"),
            Backspace => i("Delete", "backspace"),
            Negate => t("±"),
            Square => t("x²"),
            Cube => t("x³"),
            Reciprocal => t("1/x"),
            Factorial => t("n!"),
            Sqrt => t("√x"),
            Cbrt => t("∛x"),
            NthRoot => t("ʸ√x"),
            Exp10 => t("10ˣ"),
            ExpE => t("eˣ"),
            Abs => t("|x|"),
            Func(name) => t(match name.as_str() {
                "asin" => "sin⁻¹",
                "acos" => "cos⁻¹",
                "atan" => "tan⁻¹",
                "asinh" => "sinh⁻¹",
                "acosh" => "cosh⁻¹",
                "atanh" => "tanh⁻¹",
                "ncr" => "nCr",
                "npr" => "nPr",
                other => other,
            }),
            Const(name) => t(match name.as_str() {
                "pi" => "π",
                "tau" => "τ",
                "phi" => "φ",
                "na" => "Nₐ",
                "kb" => "k",
                "qe" => "qₑ",
                other => other,
            }),
            Insert(s) => t(s),
            Ans => t("Ans"),
            Ee => t("EE"),
            MemClear => t("MC"),
            MemRecall => t("MR"),
            MemAdd => t("M+"),
            MemSub => t("M−"),
            MemStore => t("MS"),
            AngleCycle => t(cx.angle.label()),
            PrecisionCycle => t(cx.precision.label()),
            SaveNumber => i("Save", "bookmark-simple"),
            Copy => i("Copy", "copy"),
            Paste => i("Paste", "clipboard-text"),
            Undo => i("Undo", "arrow-counter-clockwise"),
        }
    }

    /// Short description for tooltips and the "Add" menu.
    pub fn describe(&self) -> String {
        use Action::*;
        match self {
            Digit(d) => format!("Digit {d}"),
            Dot => "Decimal point".into(),
            DoubleZero => "Two zeros".into(),
            Add => "Add (a + b%  adds b percent of a)".into(),
            Sub => "Subtract (a − b%  takes off b percent of a)".into(),
            Mul => "Multiply".into(),
            Div => "Divide".into(),
            Pow => "Power".into(),
            Mod => "Remainder (modulo)".into(),
            Percent => "Percent".into(),
            Open => "Open parenthesis".into(),
            Close => "Close parenthesis".into(),
            Equals => "Calculate".into(),
            Clear => "Clear all".into(),
            ClearEntry => "Clear the last number".into(),
            Backspace => "Delete the last character".into(),
            Negate => "Change sign".into(),
            Square => "Square".into(),
            Cube => "Cube".into(),
            Reciprocal => "1 divided by x".into(),
            Factorial => "Factorial".into(),
            Sqrt => "Square root".into(),
            Cbrt => "Cube root".into(),
            NthRoot => "n-th root: root(x, n)".into(),
            Exp10 => "10 to the power x".into(),
            ExpE => "e to the power x".into(),
            Abs => "Absolute value".into(),
            Func(n) => crate::engine::FUNCTIONS.iter().find(|f| f.0 == n).map(|f| f.1.to_string()).unwrap_or_else(|| n.clone()),
            Const(n) => crate::engine::CONSTANTS.iter().find(|c| c.0 == n).map(|c| c.2.to_string()).unwrap_or_else(|| n.clone()),
            Insert(s) => format!("Type \"{s}\""),
            Ans => "Last answer".into(),
            Ee => "×10 to the power (scientific notation)".into(),
            MemClear => "Memory clear".into(),
            MemRecall => "Memory recall".into(),
            MemAdd => "Add to memory".into(),
            MemSub => "Subtract from memory".into(),
            MemStore => "Store in memory".into(),
            AngleCycle => "Degrees / radians / grads".into(),
            PrecisionCycle => "Decimals shown: all, 0, 0.0, 0.00, 0.000".into(),
            SaveNumber => "Save the number (with a name, comment and colour)".into(),
            Copy => "Copy the answer".into(),
            Paste => "Paste".into(),
            Undo => "Undo the last input".into(),
        }
    }

    /// The keyboard character that presses this button (for the press highlight).
    pub fn key(&self) -> Option<&'static str> {
        use Action::*;
        Some(match self {
            Digit(0) => "0",
            Digit(1) => "1",
            Digit(2) => "2",
            Digit(3) => "3",
            Digit(4) => "4",
            Digit(5) => "5",
            Digit(6) => "6",
            Digit(7) => "7",
            Digit(8) => "8",
            Digit(9) => "9",
            Dot => ".",
            Add => "+",
            Sub => "-",
            Mul => "*",
            Div => "/",
            Pow => "^",
            Percent => "%",
            Open => "(",
            Close => ")",
            Equals => "=",
            Backspace => "\u{8}",
            Clear => "\u{1b}",
            Factorial => "!",
            _ => return None,
        })
    }
}

/// Groups shown in the editor's "Add" menu.
pub fn catalog() -> Vec<(&'static str, Vec<Action>)> {
    use Action::*;
    let funcs = |names: &[&str]| names.iter().map(|n| Func(n.to_string())).collect::<Vec<_>>();
    vec![
        ("Digits", (0..=9).map(Digit).chain([Dot, DoubleZero]).collect()),
        ("Operators", vec![Add, Sub, Mul, Div, Percent, Pow, Mod, Open, Close, Equals]),
        ("Editing", vec![Clear, ClearEntry, Backspace, Negate, Undo, Copy, Paste]),
        ("Powers and roots", vec![Square, Cube, Reciprocal, Sqrt, Cbrt, NthRoot, Exp10, ExpE, Factorial, Abs]),
        ("Trigonometry", funcs(&["sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "cot", "sec", "csc", "atan2"])),
        ("Logarithms", funcs(&["ln", "log", "log2", "exp"])),
        (
            "More functions",
            funcs(&["floor", "ceil", "round", "trunc", "frac", "ncr", "npr", "gcd", "lcm", "min", "max", "sum", "avg", "hyp", "rand", "randint", "gamma", "deg", "rad", "sign"]),
        ),
        ("Constants", crate::engine::CONSTANTS.iter().map(|c| Const(c.0.to_string())).chain([Ans]).collect()),
        ("Memory", vec![MemClear, MemRecall, MemAdd, MemSub, MemStore]),
        ("Display tools", vec![PrecisionCycle, AngleCycle, SaveNumber, Ee]),
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ElementKind {
    Display,
    Button(Action),
    History,
    Bookmarks,
    Medical,
    Converter,
    Sizes,
    Currency,
    Quick,
}

impl ElementKind {
    pub fn name(&self) -> String {
        match self {
            ElementKind::Display => "Display (answer screen)".into(),
            ElementKind::Button(a) => format!("Button: {}", a.describe()),
            ElementKind::History => "History panel".into(),
            ElementKind::Bookmarks => "Saved numbers panel".into(),
            ElementKind::Medical => "Medical calculators".into(),
            ElementKind::Converter => "Unit converter".into(),
            ElementKind::Sizes => "Size charts".into(),
            ElementKind::Currency => "Currency and crypto".into(),
            ElementKind::Quick => "Quick answers".into(),
        }
    }
    pub fn panels() -> [ElementKind; 8] {
        [ElementKind::Display, ElementKind::History, ElementKind::Bookmarks, ElementKind::Quick, ElementKind::Medical, ElementKind::Converter, ElementKind::Sizes, ElementKind::Currency]
    }
    pub fn is_panel(&self) -> bool {
        !matches!(self, ElementKind::Display | ElementKind::Button(_))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ElemStyle {
    /// Own text instead of the default label (empty = default).
    pub label: String,
    /// Phosphor icon name (empty = none, or the button's default icon).
    pub icon: String,
    /// With an icon: hide the text.
    pub icon_only: bool,
    pub fill: Option<Rgb>,
    pub text: Option<Rgb>,
    pub corners: Option<CornerStyle>,
    pub font_scale: f32,
}

impl Default for ElemStyle {
    fn default() -> Self {
        Self { label: String::new(), icon: String::new(), icon_only: true, fill: None, text: None, corners: None, font_scale: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub id: u64,
    pub kind: ElementKind,
    /// x, y, w, h in grid units.
    pub rect: [f32; 4],
    pub style: ElemStyle,
}

impl Default for Element {
    fn default() -> Self {
        Self { id: 0, kind: ElementKind::Display, rect: [0.0, 0.0, 1.0, 1.0], style: ElemStyle::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub cols: f32,
    pub rows: f32,
    /// Move / resize step in grid units.
    pub step: f32,
    pub elements: Vec<Element>,
}

impl Default for Layout {
    fn default() -> Self {
        default_layout(TabKind::Basic, false)
    }
}

impl Layout {
    fn new(cols: f32, rows: f32) -> Self {
        Self { cols, rows, step: 0.25, elements: Vec::new() }
    }
    pub fn next_id(&self) -> u64 {
        self.elements.iter().map(|e| e.id).max().unwrap_or(0) + 1
    }
    fn put(&mut self, kind: ElementKind, x: f32, y: f32, w: f32, h: f32) -> &mut Element {
        let id = self.next_id();
        self.elements.push(Element { id, kind, rect: [x, y, w, h], style: ElemStyle::default() });
        self.elements.last_mut().unwrap()
    }
    fn btn(&mut self, x: f32, y: f32, w: f32, h: f32, a: Action) -> &mut Element {
        self.put(ElementKind::Button(a), x, y, w, h)
    }
    /// A row of 1-unit buttons starting at (x, y).
    fn row(&mut self, x: f32, y: f32, h: f32, actions: Vec<Action>) {
        for (i, a) in actions.into_iter().enumerate() {
            self.btn(x + i as f32, y, 1.0, h, a);
        }
    }
    pub fn get(&self, id: u64) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    /// Swap X and Y: a tall layout becomes a wide one and back.
    pub fn transpose(&mut self) {
        std::mem::swap(&mut self.cols, &mut self.rows);
        for e in &mut self.elements {
            let [x, y, w, h] = e.rect;
            e.rect = [y, x, h, w];
        }
    }

    /// Add an element in the first free spot (or on top, top-left).
    pub fn add(&mut self, kind: ElementKind, size: [f32; 2]) -> u64 {
        let [w, h] = [size[0].min(self.cols), size[1].min(self.rows)];
        let mut spot = (0.0, 0.0);
        'search: for yi in 0..((self.rows - h) / self.step).floor() as i32 + 1 {
            for xi in 0..((self.cols - w) / self.step).floor() as i32 + 1 {
                let (x, y) = (xi as f32 * self.step, yi as f32 * self.step);
                let free = self.elements.iter().all(|e| {
                    let [ex, ey, ew, eh] = e.rect;
                    x + w <= ex + 1e-4 || ex + ew <= x + 1e-4 || y + h <= ey + 1e-4 || ey + eh <= y + 1e-4
                });
                if free {
                    spot = (x, y);
                    break 'search;
                }
            }
        }
        let id = self.next_id();
        self.elements.push(Element { id, kind, rect: [spot.0, spot.1, w, h], style: ElemStyle::default() });
        id
    }

    pub fn sanitize(&mut self) {
        self.cols = self.cols.clamp(1.0, 64.0);
        self.rows = self.rows.clamp(1.0, 64.0);
        if !(0.01..=4.0).contains(&self.step) {
            self.step = 0.25;
        }
        let mut seen = std::collections::HashSet::new();
        let mut next = self.next_id();
        for e in &mut self.elements {
            if !seen.insert(e.id) {
                e.id = next;
                next += 1;
            }
            let [x, y, w, h] = e.rect;
            let w = w.clamp(0.05, self.cols);
            let h = h.clamp(0.05, self.rows);
            e.rect = [x.clamp(0.0, self.cols - w), y.clamp(0.0, self.rows - h), w, h];
            if !(0.2..=5.0).contains(&e.style.font_scale) {
                e.style.font_scale = 1.0;
            }
        }
    }
}

/// The layout a tab starts with. `horizontal` = the wide variant.
pub fn default_layout(kind: TabKind, horizontal: bool) -> Layout {
    use Action::*;
    let f = |s: &str| Func(s.to_string());
    let c = |s: &str| Const(s.to_string());
    match (kind, horizontal) {
        (TabKind::Basic | TabKind::Custom, false) => {
            let mut l = Layout::new(4.0, 7.0);
            l.put(ElementKind::Display, 0.0, 0.0, 4.0, 1.5);
            l.row(0.0, 1.5, 0.5, vec![PrecisionCycle, SaveNumber, Copy, Backspace]);
            l.row(0.0, 2.0, 1.0, vec![Clear, Open, Close, Div]);
            l.row(0.0, 3.0, 1.0, vec![Digit(7), Digit(8), Digit(9), Mul]);
            l.row(0.0, 4.0, 1.0, vec![Digit(4), Digit(5), Digit(6), Sub]);
            l.row(0.0, 5.0, 1.0, vec![Digit(1), Digit(2), Digit(3), Add]);
            l.row(0.0, 6.0, 1.0, vec![Percent, Digit(0), Dot, Equals]);
            l
        }
        (TabKind::Basic | TabKind::Custom, true) => {
            let mut l = Layout::new(8.0, 4.5);
            l.put(ElementKind::Display, 0.0, 0.0, 8.0, 1.5);
            l.row(0.0, 1.5, 1.0, vec![Digit(7), Digit(8), Digit(9), Div, Clear, Open, Close, Backspace]);
            l.row(0.0, 2.5, 1.0, vec![Digit(4), Digit(5), Digit(6), Mul, Percent, Negate, SaveNumber, Copy]);
            l.row(0.0, 3.5, 1.0, vec![Digit(1), Digit(2), Digit(3), Sub, Digit(0), Dot, Add, Equals]);
            l
        }
        (TabKind::Scientific, true) => {
            let mut l = Layout::new(9.0, 7.0);
            l.put(ElementKind::Display, 0.0, 0.0, 9.0, 1.5);
            l.row(0.0, 1.5, 0.5, vec![AngleCycle, PrecisionCycle, SaveNumber, Copy, MemClear, MemRecall, MemAdd, MemSub, Backspace]);
            l.row(0.0, 2.0, 1.0, vec![f("sin"), f("cos"), f("tan"), f("ln"), f("log"), Clear, Open, Close, Div]);
            l.row(0.0, 3.0, 1.0, vec![f("asin"), f("acos"), f("atan"), ExpE, Exp10, Digit(7), Digit(8), Digit(9), Mul]);
            l.row(0.0, 4.0, 1.0, vec![Square, Cube, Pow, Sqrt, NthRoot, Digit(4), Digit(5), Digit(6), Sub]);
            l.row(0.0, 5.0, 1.0, vec![Reciprocal, Factorial, Mod, c("pi"), c("e"), Digit(1), Digit(2), Digit(3), Add]);
            l.row(0.0, 6.0, 1.0, vec![Ee, Ans, Negate, f("rand"), Abs, Percent, Digit(0), Dot, Equals]);
            l
        }
        (TabKind::Scientific, false) => {
            let mut l = Layout::new(5.0, 10.0);
            l.put(ElementKind::Display, 0.0, 0.0, 5.0, 1.5);
            l.row(0.0, 1.5, 0.5, vec![AngleCycle, PrecisionCycle, SaveNumber, Copy, Backspace]);
            l.row(0.0, 2.0, 1.0, vec![f("sin"), f("cos"), f("tan"), f("ln"), f("log")]);
            l.row(0.0, 3.0, 1.0, vec![Square, Pow, Sqrt, c("pi"), c("e")]);
            l.row(0.0, 4.0, 1.0, vec![Reciprocal, Factorial, Mod, Open, Close]);
            l.row(0.0, 5.0, 1.0, vec![f("asin"), Clear, Negate, Percent, Div]);
            l.row(0.0, 6.0, 1.0, vec![f("acos"), Digit(7), Digit(8), Digit(9), Mul]);
            l.row(0.0, 7.0, 1.0, vec![f("atan"), Digit(4), Digit(5), Digit(6), Sub]);
            l.row(0.0, 8.0, 1.0, vec![ExpE, Digit(1), Digit(2), Digit(3), Add]);
            l.row(0.0, 9.0, 1.0, vec![Ans, Ee, Digit(0), Dot, Equals]);
            l
        }
        (TabKind::History, false) => {
            let mut l = Layout::new(12.0, 12.0);
            l.put(ElementKind::History, 0.0, 0.0, 12.0, 7.0);
            l.put(ElementKind::Bookmarks, 0.0, 7.0, 12.0, 5.0);
            l
        }
        (TabKind::History, true) => {
            let mut l = Layout::new(12.0, 12.0);
            l.put(ElementKind::History, 0.0, 0.0, 6.0, 12.0);
            l.put(ElementKind::Bookmarks, 6.0, 0.0, 6.0, 12.0);
            l
        }
        (panel, _) => {
            let mut l = Layout::new(12.0, 12.0);
            let k = match panel {
                TabKind::Medical => ElementKind::Medical,
                TabKind::Converter => ElementKind::Converter,
                TabKind::Sizes => ElementKind::Sizes,
                TabKind::Quick => ElementKind::Quick,
                _ => ElementKind::Currency,
            };
            l.put(k, 0.0, 0.0, 12.0, 12.0);
            l
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_fit_their_canvas() {
        for k in [TabKind::Basic, TabKind::Scientific, TabKind::Quick, TabKind::Medical, TabKind::Converter, TabKind::Sizes, TabKind::Currency, TabKind::History, TabKind::Custom] {
            for h in [false, true] {
                let l = default_layout(k, h);
                for e in &l.elements {
                    let [x, y, w, ht] = e.rect;
                    assert!(x >= 0.0 && y >= 0.0 && x + w <= l.cols + 1e-4 && y + ht <= l.rows + 1e-4, "{k:?} {h} {:?}", e.kind);
                }
            }
        }
    }

    #[test]
    fn transpose_twice_is_identity() {
        let a = default_layout(TabKind::Scientific, true);
        let mut b = a.clone();
        b.transpose();
        b.transpose();
        assert_eq!(a, b);
    }

    #[test]
    fn add_finds_free_space() {
        let mut l = Layout::new(4.0, 4.0);
        l.put(ElementKind::Display, 0.0, 0.0, 4.0, 1.0);
        let id = l.add(ElementKind::Button(Action::Digit(1)), [1.0, 1.0]);
        assert_eq!(l.get(id).unwrap().rect, [0.0, 1.0, 1.0, 1.0]);
    }
}
