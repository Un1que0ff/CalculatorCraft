//! Colours: the base palettes (taken from BrowserCraft), the accent, the user's own
//! colours, built-in themes, and turning all of it into an egui style.

use crate::settings::{Accent, ColorMap, ColorRole, OnAccent, Rgb, Settings, ThemeMode, ThemePreset};
use crate::shapes::{CornerShape, CornerStyle};
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle};

/// BrowserCraft's base colours:
/// [bg, toolbar, field, button, hover, tab, tab text, text, secondary text, lines]
const BASES: [(ThemeMode, [u32; 10]); 5] = [
    (ThemeMode::Dark, [0x161616, 0x1f1f1f, 0x272727, 0x2e2e2e, 0x3b3b3b, 0x2e2e2e, 0x8e8e8e, 0xececec, 0x8e8e8e, 0x383838]),
    (ThemeMode::Darker, [0x000000, 0x0c0c0c, 0x161616, 0x1c1c1c, 0x2a2a2a, 0x1c1c1c, 0x8a8a8a, 0xf2f2f2, 0x8a8a8a, 0x262626]),
    (ThemeMode::Oled, [0x000000, 0x000000, 0x000000, 0x0d0d0d, 0x1c1c1c, 0x0d0d0d, 0x7c7c7c, 0xd4d4d4, 0x7c7c7c, 0x232323]),
    (ThemeMode::Light, [0xf2f2f2, 0xffffff, 0xffffff, 0xe5e5e5, 0xd8d8d8, 0xe5e5e5, 0x6b6b6b, 0x1c1c1c, 0x6b6b6b, 0xd0d0d0]),
    (ThemeMode::Lighter, [0xf8f8f8, 0xffffff, 0xf6f6f6, 0xf0f0f0, 0xe6e6e6, 0xececec, 0x707070, 0x111111, 0x707070, 0xe2e2e2]),
];

/// Accent swatches (the first is the default).
pub const ACCENTS: [(&str, u32); 12] = [
    ("Cyan", 0x22b8cf),
    ("Violet", 0xb07cff),
    ("Green", 0x4cd37b),
    ("Yellow", 0xffd43b),
    ("Red", 0xff8a8a),
    ("Blue", 0x5b9dff),
    ("Orange", 0xff9a3c),
    ("Pink", 0xff6ec7),
    ("Teal", 0x20c997),
    ("Lime", 0xa9e34b),
    ("Indigo", 0x7c83ff),
    ("Silver", 0xc8ccd2),
];

/// Colours for saved numbers and history marks.
pub const MARK_COLORS: [(&str, u32); 9] = [
    ("Red", 0xff6b6b),
    ("Orange", 0xff9a3c),
    ("Yellow", 0xffd43b),
    ("Green", 0x4cd37b),
    ("Cyan", 0x3cd6e0),
    ("Blue", 0x5b9dff),
    ("Violet", 0xb07cff),
    ("Pink", 0xff6ec7),
    ("Grey", 0x9aa0a6),
];

/// Every colour of the interface, resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub toolbar: Color32,
    pub tab: Color32,
    pub tab_text: Color32,
    pub field: Color32,
    pub button: Color32,
    pub hover: Color32,
    pub panel: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub lines: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub display: Color32,
    pub display_text: Color32,
    pub expr_text: Color32,
    pub digit: (Color32, Color32),
    pub operator: (Color32, Color32),
    pub function: (Color32, Color32),
    pub equals: (Color32, Color32),
    pub clear: (Color32, Color32),
    pub tool: (Color32, Color32),
    pub danger: Color32,
    pub good: Color32,
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn luminance(c: Color32) -> f32 {
    0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32
}

/// Text that reads well on `bg`.
pub fn ink_on(bg: Color32, pref: OnAccent) -> Color32 {
    match pref {
        OnAccent::Black => Color32::from_rgb(0x1c, 0x1c, 0x1c),
        OnAccent::White => Color32::WHITE,
        OnAccent::Auto => {
            if luminance(bg) > 160.0 {
                Color32::from_rgb(0x1c, 0x1c, 0x1c)
            } else {
                Color32::WHITE
            }
        }
    }
}

/// Is Windows set to dark mode for apps?
pub fn system_dark() -> bool {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") {
            if let Ok(v) = k.get_value::<u32, _>("AppsUseLightTheme") {
                return v == 0;
            }
        }
    }
    true
}

/// The Windows taskbar is light ("Choose your default Windows mode": Light). Read at
/// most every 2 s.
pub fn taskbar_light() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = *c {
        if at.elapsed() < Duration::from_secs(2) {
            return v;
        }
    }
    let mut v = false;
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") {
            if let Ok(x) = k.get_value::<u32, _>("SystemUsesLightTheme") {
                v = x != 0;
            }
        }
    }
    *c = Some((Instant::now(), v));
    v
}

/// The Windows accent colour, if there is one.
pub fn windows_accent() -> Option<Color32> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\DWM").ok()?;
        let v: u32 = k.get_value("AccentColor").ok()?; // 0xAABBGGRR
        return Some(Color32::from_rgb(v as u8, (v >> 8) as u8, (v >> 16) as u8));
    }
    #[allow(unreachable_code)]
    None
}

/// What Windows says: dark mode and accent colour (read once in a while, not every frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sys {
    pub dark: bool,
    pub accent: Option<Color32>,
}

pub fn sys() -> Sys {
    Sys { dark: system_dark(), accent: windows_accent() }
}

pub fn is_dark(mode: ThemeMode, system_is_dark: bool) -> bool {
    match mode {
        ThemeMode::System => system_is_dark,
        ThemeMode::Light | ThemeMode::Lighter => false,
        _ => true,
    }
}

pub fn accent_color(accent: Accent, sys: &Sys) -> Color32 {
    match accent {
        Accent::Color(c) => c.0,
        Accent::Windows => sys.accent.unwrap_or(Color32::from_rgb(0x22, 0xb8, 0xcf)),
        Accent::Default => {
            let v = ACCENTS[0].1;
            Rgb::hex(v).0
        }
    }
}

/// Resolve every colour from the theme mode, accent and the user's own colours.
pub fn palette(mode: ThemeMode, accent: Accent, on_accent: OnAccent, colors: &ColorMap, sys: &Sys) -> Palette {
    let dark = is_dark(mode, sys.dark);
    let base_mode = match mode {
        ThemeMode::System => {
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            }
        }
        m => m,
    };
    let b = BASES.iter().find(|(m, _)| *m == base_mode).map(|(_, c)| *c).unwrap_or(BASES[0].1);
    let c = |i: usize| Rgb::hex(b[i]).0;
    let (bg, toolbar, field, button, hover, tab, tab_text, text, dim, lines) = (c(0), c(1), c(2), c(3), c(4), c(5), c(6), c(7), c(8), c(9));
    let accent = accent_color(accent, sys);
    let on_acc = ink_on(accent, on_accent);
    let danger = if dark { Color32::from_rgb(0xff, 0x6b, 0x6b) } else { Color32::from_rgb(0xd6, 0x33, 0x33) };
    let good = if dark { Color32::from_rgb(0x4c, 0xd3, 0x7b) } else { Color32::from_rgb(0x2f, 0x9e, 0x44) };
    // Accent text must stay readable on a button.
    let acc_text = if dark {
        if luminance(accent) < 90.0 { mix(accent, Color32::WHITE, 0.45) } else { accent }
    } else if luminance(accent) > 170.0 {
        mix(accent, Color32::BLACK, 0.45)
    } else {
        accent
    };
    let mut p = Palette {
        dark,
        bg,
        toolbar,
        tab,
        tab_text,
        field,
        button,
        hover,
        panel: toolbar,
        text,
        dim,
        lines,
        accent,
        on_accent: on_acc,
        display: field,
        display_text: text,
        expr_text: dim,
        digit: (button, text),
        operator: (mix(button, accent, if dark { 0.14 } else { 0.18 }), acc_text),
        function: (mix(button, bg, 0.45), text),
        equals: (accent, on_acc),
        clear: (button, danger),
        tool: (mix(bg, button, 0.5), dim),
        danger,
        good,
    };
    // The user's own colours win.
    for (role, rgb) in colors {
        let v = rgb.0;
        match role {
            ColorRole::WindowBg => p.bg = v,
            ColorRole::Toolbar => p.toolbar = v,
            ColorRole::Tab => p.tab = v,
            ColorRole::TabText => p.tab_text = v,
            ColorRole::Display => p.display = v,
            ColorRole::DisplayText => p.display_text = v,
            ColorRole::ExprText => p.expr_text = v,
            ColorRole::Digit => p.digit.0 = v,
            ColorRole::DigitText => p.digit.1 = v,
            ColorRole::Operator => p.operator.0 = v,
            ColorRole::OperatorText => p.operator.1 = v,
            ColorRole::Function => p.function.0 = v,
            ColorRole::FunctionText => p.function.1 = v,
            ColorRole::Equals => p.equals.0 = v,
            ColorRole::EqualsText => p.equals.1 = v,
            ColorRole::Clear => p.clear.0 = v,
            ColorRole::ClearText => p.clear.1 = v,
            ColorRole::Tool => p.tool.0 = v,
            ColorRole::ToolText => p.tool.1 = v,
            ColorRole::Panel => p.panel = v,
            ColorRole::Field => p.field = v,
            ColorRole::Text => p.text = v,
            ColorRole::TextDim => p.dim = v,
            ColorRole::Lines => p.lines = v,
        }
    }
    p
}

pub fn palette_for(s: &Settings, sys: &Sys) -> Palette {
    let dark = is_dark(s.theme, sys.dark);
    palette(s.theme, s.accent, s.on_accent, s.colors(dark), sys)
}

pub fn role_value(p: &Palette, role: ColorRole) -> Color32 {
    match role {
        ColorRole::WindowBg => p.bg,
        ColorRole::Toolbar => p.toolbar,
        ColorRole::Tab => p.tab,
        ColorRole::TabText => p.tab_text,
        ColorRole::Display => p.display,
        ColorRole::DisplayText => p.display_text,
        ColorRole::ExprText => p.expr_text,
        ColorRole::Digit => p.digit.0,
        ColorRole::DigitText => p.digit.1,
        ColorRole::Operator => p.operator.0,
        ColorRole::OperatorText => p.operator.1,
        ColorRole::Function => p.function.0,
        ColorRole::FunctionText => p.function.1,
        ColorRole::Equals => p.equals.0,
        ColorRole::EqualsText => p.equals.1,
        ColorRole::Clear => p.clear.0,
        ColorRole::ClearText => p.clear.1,
        ColorRole::Tool => p.tool.0,
        ColorRole::ToolText => p.tool.1,
        ColorRole::Panel => p.panel,
        ColorRole::Field => p.field,
        ColorRole::Text => p.text,
        ColorRole::TextDim => p.dim,
        ColorRole::Lines => p.lines,
    }
}

/// Built-in themes (Settings -> Themes).
pub fn builtin_themes() -> Vec<ThemePreset> {
    let map = |pairs: &[(ColorRole, u32)]| pairs.iter().map(|(r, v)| (*r, Rgb::hex(*v))).collect::<ColorMap>();
    let accent = |v: u32| Accent::Color(Rgb::hex(v));
    use ColorRole::*;
    vec![
        ThemePreset { name: "BrowserCraft".into(), mode: ThemeMode::Dark, accent: Accent::Default, ..Default::default() },
        // BrowserCraft with outline tabs, glow and the yellow accent.
        ThemePreset {
            name: "BrowserCraft Outline".into(),
            mode: ThemeMode::Dark,
            accent: accent(0xffd43b),
            corners: Some(CornerStyle::new(CornerShape::Round, 10.0)),
            colors: map(&[(Toolbar, 0x161616)]),
            tab_style: Some(crate::settings::TabStyle::Outline),
            tab_names: Some(true),
            glow: Some(true),
            ..Default::default()
        },
        ThemePreset {
            name: "Graphite".into(),
            mode: ThemeMode::Darker,
            accent: accent(0xc8ccd2),
            corners: Some(CornerStyle::new(CornerShape::Round, 6.0)),
            ..Default::default()
        },
        ThemePreset {
            name: "Midnight".into(),
            mode: ThemeMode::Dark,
            accent: accent(0x5b9dff),
            colors: map(&[(WindowBg, 0x0d1117), (Toolbar, 0x161b22), (Tab, 0x21262d), (Display, 0x0b1220), (Digit, 0x1c2330), (Function, 0x141a24), (Field, 0x0d1117), (Panel, 0x161b22), (Lines, 0x30363d)]),
            ..Default::default()
        },
        ThemePreset {
            name: "Neon".into(),
            mode: ThemeMode::Oled,
            accent: accent(0xff2a6d),
            corners: Some(CornerStyle::new(CornerShape::Cut, 10.0)),
            colors: map(&[(Operator, 0x1a0a12), (OperatorText, 0xff2a6d), (Function, 0x061018), (FunctionText, 0x05d9e8), (Digit, 0x0d0d14), (DisplayText, 0x05d9e8), (Lines, 0x2a1a24)]),
            ..Default::default()
        },
        ThemePreset {
            name: "Nord".into(),
            mode: ThemeMode::Dark,
            accent: accent(0x88c0d0),
            corners: Some(CornerStyle::new(CornerShape::Squircle, 10.0)),
            colors: map(&[(WindowBg, 0x2e3440), (Toolbar, 0x3b4252), (Tab, 0x434c5e), (Display, 0x3b4252), (Digit, 0x434c5e), (Function, 0x3b4252), (Field, 0x3b4252), (Panel, 0x3b4252), (Text, 0xeceff4), (DigitText, 0xeceff4), (Lines, 0x4c566a)]),
            ..Default::default()
        },
        ThemePreset {
            name: "Forest".into(),
            mode: ThemeMode::Dark,
            accent: accent(0x8fd18f),
            colors: map(&[(WindowBg, 0x141a15), (Toolbar, 0x1b231c), (Tab, 0x243026), (Display, 0x1b231c), (Digit, 0x243026), (Function, 0x1b231c), (Panel, 0x1b231c), (Field, 0x1b231c), (Lines, 0x2f3d31)]),
            ..Default::default()
        },
        ThemePreset {
            name: "Sunset".into(),
            mode: ThemeMode::Dark,
            accent: accent(0xff9a3c),
            corners: Some(CornerStyle::new(CornerShape::Pill, 99.0)),
            colors: map(&[(WindowBg, 0x1d1418), (Toolbar, 0x261a1f), (Display, 0x2a1c22), (Digit, 0x33232a), (Function, 0x261a1f), (Panel, 0x261a1f), (Field, 0x261a1f), (Lines, 0x3e2c33)]),
            ..Default::default()
        },
        ThemePreset { name: "Paper".into(), mode: ThemeMode::Lighter, accent: accent(0x2f6fed), corners: Some(CornerStyle::new(CornerShape::Round, 8.0)), ..Default::default() },
        ThemePreset {
            name: "Solar light".into(),
            mode: ThemeMode::Light,
            accent: accent(0xcb4b16),
            colors: map(&[(WindowBg, 0xfdf6e3), (Toolbar, 0xeee8d5), (Tab, 0xe4dcc4), (Display, 0xeee8d5), (Digit, 0xeee8d5), (Function, 0xe4dcc4), (Panel, 0xeee8d5), (Field, 0xfdf6e3), (Text, 0x586e75), (DigitText, 0x586e75), (Lines, 0xd6ceb5)]),
            ..Default::default()
        },
        ThemePreset {
            name: "Retro LCD".into(),
            mode: ThemeMode::Light,
            accent: accent(0x3d5a3d),
            corners: Some(CornerStyle::new(CornerShape::Square, 0.0)),
            colors: map(&[(Display, 0x9bbc0f), (DisplayText, 0x0f380f), (ExprText, 0x306230), (WindowBg, 0xc4cfa1), (Digit, 0xd8e0b8), (Function, 0xb8c394), (Toolbar, 0xb0bb8c), (Tab, 0xc4cfa1)]),
            ..Default::default()
        },
    ]
}

pub fn apply_preset(s: &mut Settings, p: &ThemePreset, sys: &Sys) {
    s.theme = p.mode;
    s.accent = p.accent;
    s.on_accent = p.on_accent;
    let dark = is_dark(p.mode, sys.dark);
    *s.colors_mut(dark) = p.colors.clone();
    if let Some(c) = p.corners {
        s.corners = c;
        s.display_corners = CornerStyle { radius: (c.radius + 2.0).min(40.0), ..c };
    }
    if let Some(t) = p.tab_style {
        s.tab_style = t;
    }
    if let Some(n) = p.tab_names {
        s.tab_names = n;
    }
    if let Some(g) = p.glow {
        s.glow = g;
    }
}

pub fn preset_from_current(s: &Settings, name: &str, sys: &Sys) -> ThemePreset {
    let dark = is_dark(s.theme, sys.dark);
    ThemePreset {
        name: name.into(),
        mode: s.theme,
        accent: s.accent,
        on_accent: s.on_accent,
        colors: s.colors(dark).clone(),
        corners: Some(s.corners),
        tab_style: Some(s.tab_style),
        tab_names: Some(s.tab_names),
        glow: Some(s.glow),
    }
}

/// Build the egui style from the palette.
pub fn apply(ctx: &egui::Context, p: &Palette, s: &Settings) {
    let mut style = egui::Style::default();
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r = crate::shapes::widget_radius(s.ui_roundness);
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.lines);
    v.window_corner_radius = crate::shapes::widget_radius(s.ui_roundness + 4.0);
    v.menu_corner_radius = r;
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.faint_bg_color = mix(p.panel, p.button, 0.5);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.5, p.accent);
    v.override_text_color = None;
    v.warn_fg_color = Color32::from_rgb(0xff, 0xb0, 0x3c);
    v.error_fg_color = p.danger;
    v.slider_trailing_fill = true;
    let widget = |bg: Color32, fg: Color32, stroke: Color32| egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: r,
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    };
    v.widgets.noninteractive = widget(p.panel, p.text, p.lines);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.lines);
    v.widgets.inactive = widget(p.button, p.text, Color32::TRANSPARENT);
    v.widgets.hovered = widget(p.hover, p.text, mix(p.hover, p.text, 0.15));
    v.widgets.active = widget(mix(p.hover, p.accent, 0.35), p.text, p.accent);
    v.widgets.open = widget(p.hover, p.text, p.lines);
    style.visuals = v;

    let ts = s.fonts.text_scale;
    style.text_styles = [
        (TextStyle::Small, FontId::new(11.0 * ts, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0 * ts, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0 * ts, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(21.0 * ts, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0 * ts, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 26.0 * ts.max(0.8);
    style.spacing.combo_height = 320.0;
    // Scroll bars take their own room next to the content (never drawn over text).
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 6.0,
        bar_inner_margin: 8.0,
        bar_outer_margin: 2.0,
        handle_min_length: 24.0,
        dormant_handle_opacity: 0.35,
        ..egui::style::ScrollStyle::solid()
    };
    style.interaction.tooltip_delay = 0.4;
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(if p.dark { egui::Theme::Dark } else { egui::Theme::Light });
}
