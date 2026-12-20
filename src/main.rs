//! CalculatorCraft: an open source calculator with scientific, medical, unit, size,
//! currency and crypto tools, themes, fonts and a drag-and-drop layout editor.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backup;
mod calc;
mod editor;
mod engine;
mod fonts;
mod format;
mod history;
mod icon_art;
mod icon_list;
mod layout;
mod panels;
mod rates;
mod settings;
mod settings_ui;
mod shapes;
#[cfg(debug_assertions)]
mod shot;
mod storage;
mod theme;
mod updater;
mod view;
mod widgets;
mod window;

use eframe::egui;

/// The window and taskbar icon: BrowserCraft's badger with a calculator digit, white
/// on a dark taskbar and black on a light one.
pub fn app_icon(light_taskbar: bool) -> egui::IconData {
    egui::IconData { rgba: icon_art::rgba(128, light_taskbar), width: 128, height: 128 }
}

fn main() -> eframe::Result {
    let mut s: settings::Settings = storage::load(storage::SETTINGS_FILE).unwrap_or_default();
    #[cfg(debug_assertions)]
    shot::apply_look_settings(&mut s);
    s.sanitize();
    let size = s.tab(s.active_tab).and_then(|t| t.window).unwrap_or(settings::TabKind::Basic.default_window());
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("CalculatorCraft")
        .with_app_id("CalculatorCraft")
        .with_inner_size(size)
        .with_min_inner_size([240.0, 280.0])
        .with_decorations(!s.custom_title_bar)
        .with_icon(app_icon(theme::taskbar_light()));
    if let Some([x, y]) = s.window_pos {
        // Skip positions far off any reasonable screen (an unplugged monitor).
        if (-200.0..8000.0).contains(&x) && (-50.0..5000.0).contains(&y) {
            viewport = viewport.with_position([x, y]);
        }
    }
    if s.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    // OpenGL first (transparent window: corners in the chosen shape). If it can't start on
    // this PC, CalculatorCraft starts again with DirectX, and Windows rounds the corners.
    let fallback = std::env::var_os(window::FALLBACK_ENV).is_some();
    window::set_transparent(!fallback);
    let renderer = if fallback { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow };
    let options = eframe::NativeOptions { viewport: viewport.with_transparent(!fallback), renderer, ..Default::default() };
    let result = eframe::run_native("CalculatorCraft", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))));
    if result.is_err() && !fallback {
        if let Ok(me) = std::env::current_exe() {
            let _ = std::process::Command::new(me).args(std::env::args_os().skip(1)).env(window::FALLBACK_ENV, "1").spawn();
            return Ok(());
        }
    }
    result
}
