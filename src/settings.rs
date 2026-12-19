//! Everything the user can change, saved as settings.json.
//! Every struct uses `#[serde(default)]`, so files from older versions still load.

use crate::engine::AngleMode;
use crate::format::{NumFormat, Precision};
use crate::layout::{self, Layout};
use crate::shapes::{CornerShape, CornerStyle};
use eframe::egui::Color32;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- colour stored as "#rrggbb"

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub Color32);

impl Rgb {
    pub const fn hex(v: u32) -> Self {
        Rgb(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
    pub fn to_hex(self) -> String {
        let [r, g, b, a] = self.0.to_srgba_unmultiplied();
        if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let h = s.trim().trim_start_matches('#');
        let v = u32::from_str_radix(h, 16).ok()?;
        match h.len() {
            6 => Some(Rgb::hex(v)),
            8 => Some(Rgb(Color32::from_rgba_unmultiplied((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8))),
            3 => {
                let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
                Some(Rgb(Color32::from_rgb((r * 17) as u8, (g * 17) as u8, (b * 17) as u8)))
            }
            _ => None,
        }
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("bad colour {s}")))
    }
}

// ---------------------------------------------------------------- look

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    #[default]
    Dark,
    Darker,
    Oled,
    Light,
    Lighter,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 6] = [ThemeMode::System, ThemeMode::Darker, ThemeMode::Dark, ThemeMode::Oled, ThemeMode::Light, ThemeMode::Lighter];
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Dark => "Dark",
            ThemeMode::Darker => "Darker",
            ThemeMode::Oled => "OLED",
            ThemeMode::Light => "Light",
            ThemeMode::Lighter => "Lighter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Accent {
    /// The Windows accent colour.
    Windows,
    #[default]
    Default,
    Color(Rgb),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OnAccent {
    #[default]
    Auto,
    Black,
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IconStyle {
    #[default]
    Regular,
    Bold,
    Fill,
    Light,
    Thin,
}

impl IconStyle {
    pub const ALL: [IconStyle; 5] = [IconStyle::Regular, IconStyle::Bold, IconStyle::Fill, IconStyle::Light, IconStyle::Thin];
    pub fn label(self) -> &'static str {
        match self {
            IconStyle::Regular => "Line",
            IconStyle::Bold => "Bold",
            IconStyle::Fill => "Filled",
            IconStyle::Light => "Light",
            IconStyle::Thin => "Thin",
        }
    }
    pub fn family(self) -> &'static str {
        match self {
            IconStyle::Regular => "ph-regular",
            IconStyle::Bold => "ph-bold",
            IconStyle::Fill => "ph-fill",
            IconStyle::Light => "ph-light",
            IconStyle::Thin => "ph-thin",
        }
    }
}

/// Every colour of the interface that can be changed under Settings -> Custom colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ColorRole {
    WindowBg,
    Toolbar,
    Tab,
    TabText,
    Display,
    DisplayText,
    ExprText,
    Digit,
    DigitText,
    Operator,
    OperatorText,
    Function,
    FunctionText,
    Equals,
    EqualsText,
    Clear,
    ClearText,
    Tool,
    ToolText,
    Panel,
    Field,
    Text,
    TextDim,
    Lines,
}

impl ColorRole {
    pub const ALL: [ColorRole; 24] = [
        ColorRole::WindowBg,
        ColorRole::Toolbar,
        ColorRole::Tab,
        ColorRole::TabText,
        ColorRole::Display,
        ColorRole::DisplayText,
        ColorRole::ExprText,
        ColorRole::Digit,
        ColorRole::DigitText,
        ColorRole::Operator,
        ColorRole::OperatorText,
        ColorRole::Function,
        ColorRole::FunctionText,
        ColorRole::Equals,
        ColorRole::EqualsText,
        ColorRole::Clear,
        ColorRole::ClearText,
        ColorRole::Tool,
        ColorRole::ToolText,
        ColorRole::Panel,
        ColorRole::Field,
        ColorRole::Text,
        ColorRole::TextDim,
        ColorRole::Lines,
    ];
    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            ColorRole::WindowBg => ("Window background", "Behind the buttons and panels"),
            ColorRole::Toolbar => ("Title bar", "The bar with the tabs and window buttons"),
            ColorRole::Tab => ("Tabs", "Tabs that are not selected (the selected one uses the accent)"),
            ColorRole::TabText => ("Tab text", "Text of tabs that are not selected"),
            ColorRole::Display => ("Display", "Background of the answer screen"),
            ColorRole::DisplayText => ("Display text", "The big number"),
            ColorRole::ExprText => ("Expression text", "The small line above the answer"),
            ColorRole::Digit => ("Digit buttons", "0–9 and the decimal point"),
            ColorRole::DigitText => ("Digit text", "Text on digit buttons"),
            ColorRole::Operator => ("Operator buttons", "+ − × ÷ % ^"),
            ColorRole::OperatorText => ("Operator text", "Text on operator buttons"),
            ColorRole::Function => ("Function buttons", "sin, cos, (, ), memory…"),
            ColorRole::FunctionText => ("Function text", "Text on function buttons"),
            ColorRole::Equals => ("Equals button", "= (the accent colour unless changed)"),
            ColorRole::EqualsText => ("Equals text", "Text on the = button"),
            ColorRole::Clear => ("Clear buttons", "AC, CE, ⌫"),
            ColorRole::ClearText => ("Clear text", "Text on clear buttons"),
            ColorRole::Tool => ("Small tool buttons", "Precision, save, copy… above the keypad"),
            ColorRole::ToolText => ("Tool text", "Text and icons on tool buttons"),
            ColorRole::Panel => ("Panels and cards", "History, converters, settings cards"),
            ColorRole::Field => ("Input fields", "Text boxes and drop-downs"),
            ColorRole::Text => ("Text", "Main text everywhere"),
            ColorRole::TextDim => ("Secondary text", "Hints, units, dates"),
            ColorRole::Lines => ("Lines and borders", "Outlines and separators"),
        }
    }
}

pub type ColorMap = BTreeMap<ColorRole, Rgb>;

/// A named look: theme, accent, colours and corners.
/// Tab styles from BrowserCraft: a filled tab, only an outline, or a line under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabStyle {
    #[default]
    Filled,
    Outline,
    Underline,
}

impl TabStyle {
    pub const ALL: [TabStyle; 3] = [TabStyle::Filled, TabStyle::Outline, TabStyle::Underline];
    pub fn label(self) -> &'static str {
        match self {
            TabStyle::Filled => "Filled",
            TabStyle::Outline => "Outline",
            TabStyle::Underline => "Underline",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemePreset {
    pub name: String,
    pub mode: ThemeMode,
    pub accent: Accent,
    pub on_accent: OnAccent,
    pub colors: ColorMap,
    pub corners: Option<CornerStyle>,
    /// Set by the theme when it has its own tab look (None = keep yours).
    pub tab_style: Option<TabStyle>,
    pub tab_names: Option<bool>,
    pub glow: Option<bool>,
}

impl Default for ThemePreset {
    fn default() -> Self {
        Self {
            name: "My theme".into(),
            mode: ThemeMode::Dark,
            accent: Accent::Default,
            on_accent: OnAccent::Auto,
            colors: ColorMap::new(),
            corners: None,
            tab_style: None,
            tab_names: None,
            glow: None,
        }
    }
}

// ---------------------------------------------------------------- text

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontChoice {
    /// Family name shown in the list; empty = the built-in font.
    pub family: String,
    /// The font file (system font or one the user picked).
    pub path: String,
    /// Face inside a .ttc collection.
    pub index: u32,
}

impl FontChoice {
    pub fn is_builtin(&self) -> bool {
        self.family.is_empty() || self.path.is_empty()
    }
    pub fn label(&self) -> String {
        if self.is_builtin() { "Built-in (default)".into() } else { self.family.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSettings {
    /// Font of the whole interface.
    pub ui: FontChoice,
    /// Font of the display and the buttons (empty = same as `ui`).
    pub display: FontChoice,
    pub text_scale: f32,
    pub button_text_scale: f32,
    /// Button labels up (−) or down (+) from the automatic centre, as a share of the
    /// label's size.
    pub button_text_y: f32,
}

impl Default for FontSettings {
    fn default() -> Self {
        Self { ui: FontChoice::default(), display: FontChoice::default(), text_scale: 1.0, button_text_scale: 1.0, button_text_y: 0.0 }
    }
}

// ---------------------------------------------------------------- display

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Overflow {
    /// Shrink the text, then cut it with "…" near the last digit.
    #[default]
    Ellipsis,
    /// Shrink the text, then switch to 1.23E+20.
    Scientific,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub precision: Precision,
    pub decimal: char,
    /// '\0' = none
    pub group: char,
    pub overflow: Overflow,
    pub live_preview: bool,
    /// Smallest text size (pt) before cutting with "…".
    pub min_text: f32,
    pub show_indicators: bool,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self { precision: Precision::Full, decimal: '.', group: ' ', overflow: Overflow::Ellipsis, live_preview: true, min_text: 18.0, show_indicators: true }
    }
}

impl DisplaySettings {
    pub fn num_format(&self) -> NumFormat {
        NumFormat { precision: self.precision, decimal: self.decimal, group: if self.group == '\0' { None } else { Some(self.group) } }
    }
    pub fn full_format(&self) -> NumFormat {
        NumFormat { precision: Precision::Full, ..self.num_format() }
    }
}

// ---------------------------------------------------------------- tabs

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabKind {
    Basic,
    Scientific,
    Medical,
    Converter,
    Sizes,
    Currency,
    History,
    Custom,
    Quick,
}

impl TabKind {
    pub fn default_title(self) -> &'static str {
        match self {
            TabKind::Basic => "Basic",
            TabKind::Scientific => "Scientific",
            TabKind::Medical => "Medical",
            TabKind::Converter => "Units",
            TabKind::Sizes => "Sizes",
            TabKind::Currency => "Currency",
            TabKind::History => "History",
            TabKind::Custom => "My tab",
            TabKind::Quick => "Quick",
        }
    }
    pub fn default_icon(self) -> &'static str {
        match self {
            TabKind::Basic => "calculator",
            TabKind::Scientific => "function",
            TabKind::Medical => "heartbeat",
            TabKind::Converter => "ruler",
            TabKind::Sizes => "t-shirt",
            TabKind::Currency => "currency-circle-dollar",
            TabKind::History => "clock-counter-clockwise",
            TabKind::Custom => "squares-four",
            TabKind::Quick => "lightning",
        }
    }
    /// Window size the tab starts with (screen points, at the default interface size).
    pub fn default_window(self) -> [f32; 2] {
        scale_window(self.base_window(), default_scale())
    }

    /// Window size at interface size 1.0.
    fn base_window(self) -> [f32; 2] {
        match self {
            TabKind::Basic => [380.0, 620.0],
            TabKind::Scientific => [820.0, 560.0],
            TabKind::Medical | TabKind::Converter | TabKind::Currency | TabKind::Quick => [560.0, 660.0],
            TabKind::Sizes => [640.0, 640.0],
            TabKind::History => [520.0, 660.0],
            TabKind::Custom => [480.0, 640.0],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabConfig {
    pub id: u64,
    pub kind: TabKind,
    pub title: String,
    pub icon: String,
    pub visible: bool,
    pub layout: Layout,
    /// Window size used on this tab (remembered when you resize it).
    pub window: Option<[f32; 2]>,
}

impl Default for TabConfig {
    fn default() -> Self {
        TabConfig::new(1, TabKind::Basic)
    }
}

impl TabConfig {
    pub fn new(id: u64, kind: TabKind) -> Self {
        let window = kind.default_window();
        Self {
            id,
            kind,
            title: kind.default_title().into(),
            icon: kind.default_icon().into(),
            visible: true,
            layout: layout::default_layout(kind, window[0] > window[1]),
            window: Some(window),
        }
    }
}

pub fn default_tabs() -> Vec<TabConfig> {
    [TabKind::Basic, TabKind::Scientific, TabKind::Quick, TabKind::Medical, TabKind::Converter, TabKind::Sizes, TabKind::Currency, TabKind::History]
        .iter()
        .enumerate()
        .map(|(i, k)| TabConfig::new(i as u64 + 1, *k))
        .collect()
}

// ---------------------------------------------------------------- all settings

/// 2: adds the Quick answers tab.
pub const FORMAT_VERSION: u32 = 4;

/// The interface size a new profile starts with (the title bar always stays at
/// Windows' own size).
pub fn default_scale() -> f32 {
    0.85
}

/// A window size for interface size `k` from its size at 1.0: what is inside scales,
/// the title bar keeps Windows' own height.
pub fn scale_window(w: [f32; 2], k: f32) -> [f32; 2] {
    let title = crate::app::TITLE_H;
    [(w[0] * k).round(), (title + (w[1] - title) * k).round()]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format_version: u32,

    // Appearance
    pub theme: ThemeMode,
    pub accent: Accent,
    pub on_accent: OnAccent,
    pub colors_dark: ColorMap,
    pub colors_light: ColorMap,
    pub saved_themes: Vec<ThemePreset>,
    pub icon_style: IconStyle,
    pub ui_scale: f32,
    pub glow: bool,
    pub press_animation: bool,

    // Corners
    pub corners: CornerStyle,
    pub display_corners: CornerStyle,
    pub ui_roundness: f32,
    pub button_gap: f32,
    /// Space between the window's edges and what is inside (px).
    pub edge_margin: f32,

    // Text
    pub fonts: FontSettings,

    // Numbers
    pub display: DisplaySettings,
    pub angle: AngleMode,

    // Tabs and layout
    pub tabs: Vec<TabConfig>,
    pub active_tab: u64,
    pub remember_window_per_tab: bool,

    // Window
    pub custom_title_bar: bool,
    /// Names next to the icons in the title-bar tabs (off: square icon tabs).
    pub tab_names: bool,
    /// How the selected tab is marked (Settings -> Window -> Tab style).
    pub tab_style: TabStyle,
    pub always_on_top: bool,
    pub window_pos: Option<[f32; 2]>,

    // History
    pub save_history: bool,
    pub history_limit: usize,

    // Currency
    pub currency_from: String,
    pub currency_to: String,
    pub currency_favorites: Vec<String>,

    // Updates
    pub auto_update_check: bool,
    pub last_update_check: i64,
    pub skipped_version: String,
    pub last_run_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            theme: ThemeMode::Dark,
            accent: Accent::Default,
            on_accent: OnAccent::Auto,
            colors_dark: ColorMap::new(),
            colors_light: ColorMap::new(),
            saved_themes: Vec::new(),
            icon_style: IconStyle::Regular,
            ui_scale: default_scale(),
            glow: true,
            press_animation: true,
            corners: CornerStyle { shape: CornerShape::Round, radius: 12.0, corners: [true; 4] },
            display_corners: CornerStyle { shape: CornerShape::Round, radius: 14.0, corners: [true; 4] },
            ui_roundness: 8.0,
            button_gap: 6.0,
            edge_margin: 12.0,
            fonts: FontSettings::default(),
            display: DisplaySettings::default(),
            angle: AngleMode::Deg,
            tabs: default_tabs(),
            active_tab: 1,
            remember_window_per_tab: true,
            custom_title_bar: true,
            tab_names: false,
            tab_style: TabStyle::Filled,
            always_on_top: false,
            window_pos: None,
            save_history: true,
            history_limit: 500,
            currency_from: "USD".into(),
            currency_to: "EUR".into(),
            currency_favorites: vec!["USD".into(), "EUR".into(), "GBP".into(), "JPY".into(), "CNY".into(), "BTC".into(), "ETH".into()],
            auto_update_check: true,
            last_update_check: 0,
            skipped_version: String::new(),
            last_run_version: String::new(),
        }
    }
}

impl Settings {
    pub fn tab(&self, id: u64) -> Option<&TabConfig> {
        self.tabs.iter().find(|t| t.id == id)
    }
    pub fn tab_mut(&mut self, id: u64) -> Option<&mut TabConfig> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }
    pub fn next_tab_id(&self) -> u64 {
        self.tabs.iter().map(|t| t.id).max().unwrap_or(0) + 1
    }
    /// Make sure the file is usable (at least one visible tab, sane numbers).
    pub fn sanitize(&mut self) {
        if self.tabs.is_empty() {
            self.tabs = default_tabs();
        }
        // Older profiles get the new default interface size if they still had the old
        // one, and their windows follow. Version 3 (development builds only) had shrunk
        // every window to 70%: that is undone first.
        if self.format_version < 4 {
            let shrunk = if self.format_version == 3 { 0.7 } else { 1.0 };
            // The old default: 1.0 before version 3, 0.7 in version 3 (where 1.0 was a choice).
            let old_default = if self.format_version == 3 { 0.7 } else { 1.0 };
            let at_default = (self.ui_scale - old_default).abs() < 0.001;
            let target = if at_default { default_scale() } else { self.ui_scale };
            if at_default || self.format_version == 3 {
                self.ui_scale = target;
                for t in &mut self.tabs {
                    if let Some(w) = &mut t.window {
                        *w = scale_window([w[0] / shrunk, w[1] / shrunk], target);
                    }
                }
            }
        }
        // Profiles from version 1 get the Quick answers tab, after Scientific.
        if self.format_version < 2 && !self.tabs.iter().any(|t| t.kind == TabKind::Quick) {
            let at = self.tabs.iter().position(|t| t.kind == TabKind::Scientific).map(|i| i + 1).unwrap_or(self.tabs.len());
            let tab = TabConfig::new(self.next_tab_id(), TabKind::Quick);
            self.tabs.insert(at, tab);
        }
        self.format_version = FORMAT_VERSION;
        if !self.tabs.iter().any(|t| t.visible) {
            self.tabs[0].visible = true;
        }
        if self.tab(self.active_tab).is_none_or(|t| !t.visible) {
            self.active_tab = self.tabs.iter().find(|t| t.visible).map(|t| t.id).unwrap_or(1);
        }
        self.ui_scale = self.ui_scale.clamp(0.6, 2.0);
        self.fonts.text_scale = self.fonts.text_scale.clamp(0.5, 2.5);
        self.fonts.button_text_scale = self.fonts.button_text_scale.clamp(0.4, 2.5);
        self.fonts.button_text_y = if self.fonts.button_text_y.is_finite() { self.fonts.button_text_y.clamp(-0.3, 0.3) } else { 0.0 };
        self.button_gap = self.button_gap.clamp(0.0, 40.0);
        self.edge_margin = self.edge_margin.clamp(0.0, 40.0);
        self.history_limit = self.history_limit.clamp(10, 100_000);
        if self.display.decimal != ',' {
            self.display.decimal = '.';
        }
        if self.display.group == self.display.decimal {
            self.display.group = '\0';
        }
        for t in &mut self.tabs {
            t.layout.sanitize();
        }
    }
    pub fn colors(&self, dark: bool) -> &ColorMap {
        if dark { &self.colors_dark } else { &self.colors_light }
    }
    pub fn colors_mut(&mut self, dark: bool) -> &mut ColorMap {
        if dark { &mut self.colors_dark } else { &mut self.colors_light }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_round_trip() {
        assert_eq!(Rgb::parse("#ff8000").unwrap().to_hex(), "#ff8000");
        assert_eq!(Rgb::parse("f80").unwrap().to_hex(), "#ff8800");
        assert!(Rgb::parse("zz").is_none());
    }

    #[test]
    fn settings_round_trip() {
        let s = Settings::default();
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(s, back);
        // Old / partial files still load.
        let partial: Settings = serde_json::from_str(r#"{"theme":"Light"}"#).unwrap();
        assert_eq!(partial.theme, ThemeMode::Light);
        assert!(!partial.tabs.is_empty());
    }

    /// A profile as an older version saved it, with every tab window at `k` × its size at 1.0.
    fn old_profile(version: u32, scale: f32, k: f32) -> Settings {
        let mut s = Settings { format_version: version, ui_scale: scale, ..Settings::default() };
        for t in &mut s.tabs {
            let [w, h] = t.kind.base_window();
            t.window = Some([(w * k).round(), (h * k).round()]);
        }
        s
    }

    fn basic_window(s: &Settings) -> [f32; 2] {
        s.tabs.iter().find(|t| t.kind == TabKind::Basic).and_then(|t| t.window).unwrap()
    }

    #[test]
    fn default_windows_follow_default_scale() {
        let s = Settings::default();
        assert_eq!(s.ui_scale, default_scale());
        for t in &s.tabs {
            assert_eq!(t.kind.default_window(), scale_window(t.kind.base_window(), default_scale()));
        }
        // The title bar keeps its height; only what is under it scales.
        let title = crate::app::TITLE_H;
        assert_eq!(scale_window([400.0, 600.0], 1.0), [400.0, 600.0]);
        assert_eq!(scale_window([400.0, 600.0], 0.5), [200.0, (title + (600.0 - title) * 0.5).round()]);
    }

    #[test]
    fn old_default_size_moves_to_new_default() {
        let mut s = old_profile(2, 1.0, 1.0);
        s.sanitize();
        assert_eq!(s.format_version, FORMAT_VERSION);
        assert_eq!(s.ui_scale, default_scale());
        assert_eq!(basic_window(&s), scale_window([380.0, 620.0], default_scale()));
    }

    #[test]
    fn chosen_size_is_kept() {
        let mut s = old_profile(2, 1.3, 1.0);
        s.sanitize();
        assert_eq!(s.ui_scale, 1.3);
        assert_eq!(basic_window(&s), [380.0, 620.0]);
    }

    #[test]
    fn version_3_shrink_is_undone() {
        // Version 3 had moved everyone to 0.7 and shrunk the windows to 70%.
        let mut s = old_profile(3, 0.7, 0.7);
        s.sanitize();
        assert_eq!(s.ui_scale, default_scale());
        let want = scale_window([380.0, 620.0], default_scale());
        let got = basic_window(&s);
        assert!((got[0] - want[0]).abs() <= 1.0 && (got[1] - want[1]).abs() <= 1.0, "{got:?} vs {want:?}");
        // Someone who then chose 100% keeps it, and gets full-size windows back.
        let mut s = old_profile(3, 1.0, 0.7);
        s.sanitize();
        assert_eq!(s.ui_scale, 1.0);
        let got = basic_window(&s);
        assert!((got[0] - 380.0).abs() <= 1.0 && (got[1] - 620.0).abs() <= 1.0, "{got:?}");
        // Already migrated profiles are left alone.
        let mut s = old_profile(FORMAT_VERSION, 1.0, 0.7);
        s.sanitize();
        assert_eq!(s.ui_scale, 1.0);
        assert_eq!(basic_window(&s), [266.0, 434.0]);
    }

    #[test]
    fn version_1_gets_quick_tab_after_scientific() {
        let mut s = Settings { format_version: 1, ..Settings::default() };
        s.tabs.retain(|t| t.kind != TabKind::Quick);
        s.sanitize();
        let kinds: Vec<TabKind> = s.tabs.iter().map(|t| t.kind).collect();
        let sci = kinds.iter().position(|k| *k == TabKind::Scientific).unwrap();
        assert_eq!(kinds[sci + 1], TabKind::Quick);
        assert_eq!(kinds.iter().filter(|k| **k == TabKind::Quick).count(), 1);
        let mut ids: Vec<u64> = s.tabs.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), s.tabs.len(), "tab ids stay unique");
    }

    #[test]
    fn sanitize_fixes_bad_values() {
        let mut s = Settings { ui_scale: 9.0, button_gap: -3.0, edge_margin: 99.0, history_limit: 0, ..Settings::default() };
        s.display.decimal = 'x';
        s.display.group = '.';
        for t in &mut s.tabs {
            t.visible = false;
        }
        s.active_tab = 9999;
        s.fonts.button_text_y = 5.0;
        s.sanitize();
        assert_eq!(s.fonts.button_text_y, 0.3);
        assert_eq!(s.ui_scale, 2.0);
        assert_eq!(s.button_gap, 0.0);
        assert_eq!(s.edge_margin, 40.0);
        assert_eq!(s.history_limit, 10);
        assert_eq!(s.display.decimal, '.');
        assert_eq!(s.display.group, '\0', "group and decimal cannot be the same");
        assert!(s.tabs[0].visible, "one tab always stays on");
        assert_eq!(s.active_tab, s.tabs[0].id);
        let mut s = Settings::default();
        s.fonts.button_text_y = f32::NAN;
        s.sanitize();
        assert_eq!(s.fonts.button_text_y, 0.0);
        // An empty tab list gets the defaults back.
        let mut s = Settings { tabs: vec![], ..Settings::default() };
        s.sanitize();
        assert_eq!(s.tabs.len(), default_tabs().len());
    }
}
