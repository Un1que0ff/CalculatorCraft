//! The window: title bar with tabs, the active tab, live layout editing, dialogs,
//! keyboard input, window resizing and autosave.

use crate::backup::{self, ExportOptions, Profile};
use crate::calc::{Calc, Done};
use crate::editor::{self, Editor, EditorOut};
use crate::fonts::{self, FontList};
use crate::format::plain_number;
use crate::history::{SavedNumber, Store};
use crate::layout::{Action, ButtonRole, Element, ElementKind};
use crate::panels::{self, Out, PanelCx};
use crate::rates::Rates;
use crate::settings::{FontChoice, IconStyle, Rgb, Settings, TabStyle};
use crate::shapes::{self, CornerShape, CornerStyle};
use crate::storage;
use crate::theme::{self, MARK_COLORS, Palette, Sys, mix};
use crate::updater::{self, UpState, Updater};
use crate::view::{self, ButtonLook, DisplayAct};
use crate::widgets::{self, icon, icon_char, icon_family};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Event, FontId, Frame, Id, Key, Margin, Modifiers, PointerButton, Rect, ResizeDirection, RichText, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, ViewportCommand, pos2, vec2,
};
use std::path::PathBuf;
use std::time::Duration;

pub const TITLE_H: f32 = 38.0;
const CLOSE_RED: Color32 = Color32::from_rgb(0xe8, 0x11, 0x23);
/// Size of the invisible border used to resize a window without a system frame.
const EDGE: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Tab(u64),
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Themes,
    Colors,
    Corners,
    Text,
    Layout,
    Tabs,
    Numbers,
    History,
    Backup,
    Updates,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::Appearance,
        Section::Themes,
        Section::Colors,
        Section::Corners,
        Section::Text,
        Section::Layout,
        Section::Tabs,
        Section::Numbers,
        Section::History,
        Section::Backup,
        Section::Updates,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Section::Appearance => "Appearance",
            Section::Themes => "Themes",
            Section::Colors => "Custom colours",
            Section::Corners => "Corners",
            Section::Text => "Fonts and text",
            Section::Layout => "Layout editor",
            Section::Tabs => "Tabs",
            Section::Numbers => "Numbers",
            Section::History => "History",
            Section::Backup => "Backup and restore",
            Section::Updates => "Updates and about",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Section::Appearance => "paint-brush",
            Section::Themes => "palette",
            Section::Colors => "eyedropper",
            Section::Corners => "bounding-box",
            Section::Text => "text-aa",
            Section::Layout => "layout",
            Section::Tabs => "tabs",
            Section::Numbers => "hash",
            Section::History => "clock-counter-clockwise",
            Section::Backup => "cloud-arrow-up",
            Section::Updates => "info",
        }
    }
}

/// The "save a number" dialog (new or existing saved number).
pub struct SaveDialog {
    pub id: Option<u64>,
    /// The number, or a calculation that gives it.
    pub text: String,
    pub name: String,
    pub comment: String,
    pub color: Rgb,
    pub icon: String,
    pub expr: String,
    pub time: i64,
    focus: bool,
}

pub struct ImportDialog {
    pub path: PathBuf,
    pub profile: Box<Profile>,
    pub settings: bool,
    pub history: bool,
    pub merge_history: bool,
    pub rates: bool,
}

pub enum Modal {
    SaveNumber(SaveDialog),
    EditHistory { id: u64, comment: String, color: Option<Rgb>, pinned: bool },
    WhatsNew,
    Import(ImportDialog),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconTarget {
    Element { tab: u64, id: u64 },
    Tab(u64),
    SaveDialog,
}

pub struct IconPicker {
    pub target: IconTarget,
    pub search: String,
    focus: bool,
}

impl IconPicker {
    pub fn new(target: IconTarget) -> Self {
        Self { target, search: String::new(), focus: true }
    }
}

pub struct App {
    pub s: Settings,
    saved_s: Settings,
    pub store: Store,
    saved_store: Store,
    pub rates: Rates,
    saved_rates: Rates,
    pub calc: Calc,
    pub page: Page,
    pub section: Section,
    pub editor: Editor,
    pub live_edit: bool,
    pub fonts_list: FontList,
    pub font_error: Option<String>,
    pub medical: panels::medical::MedicalState,
    pub quick: panels::quick::QuickState,
    pub units: panels::units::UnitsState,
    pub sizes: panels::sizes::SizesState,
    pub currency: panels::currency::CurrencyState,
    pub history: panels::history::HistoryState,
    pub updater: Updater,
    toast: Option<(String, f64)>,
    /// What Windows was last told about the window corners (own outline or not).
    sys_corners: Option<u8>,
    pub modal: Option<Modal>,
    pub icon_picker: Option<IconPicker>,
    /// Keys pressed on the keyboard, to light up the matching button.
    flash: Vec<(String, f64)>,
    pub sys: Sys,
    sys_checked: f64,
    style_key: Option<(Palette, f32, f32)>,
    applied_fonts: Option<(FontChoice, FontChoice)>,
    applied_scale: f32,
    applied_on_top: Option<bool>,
    applied_decor: Option<bool>,
    last_save_check: f64,
    /// After a tab switch the window is resized; don't record sizes until it is done.
    pending_resize: Option<(u64, f64)>,
    /// After an interface-size change: (new zoom, window size in screen points), sent once
    /// the new zoom is in effect.
    zoom_resize: Option<(f32, [f32; 2])>,
    /// The taskbar is light (the window icon is then black, like BrowserCraft's).
    icon_light: Option<bool>,
    /// Debug builds: a picture for the README (see shot.rs).
    #[cfg(debug_assertions)]
    shot: Option<crate::shot::Shot>,
    edge_dir: Option<ResizeDirection>,
    drag_tab: Option<u64>,
    pub now: f64,
    pub p: Palette,
    pub backup_opts: ExportOptions,
    pub new_theme_name: String,
    pub confirm_reset: bool,
    pub ui_scale_edit: Option<f32>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        let ctx = &cc.egui_ctx;
        let loaded: Option<Settings> = storage::load(storage::SETTINGS_FILE);
        let first_run = loaded.is_none();
        let mut s = loaded.unwrap_or_default();
        #[allow(unused_mut)]
        let mut store = Store::load();
        #[allow(unused_mut)]
        let mut rates = Rates::load();
        #[cfg(debug_assertions)]
        crate::shot::apply_look(&mut s, &mut store, &mut rates);
        s.sanitize();
        let saved_s = s.clone();
        let mut calc = Calc::default();
        calc.angle = s.angle;
        let sys = theme::sys();
        let font_error = fonts::apply(ctx, &s.fonts);
        ctx.set_zoom_factor(s.ui_scale);
        // Ctrl + / − / 0 are handled in `keyboard` (Ctrl 0 goes back to the app's default).
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let p = theme::palette_for(&s, &sys);
        theme::apply(ctx, &p, &s);

        let mut modal = None;
        if !first_run && !s.last_run_version.is_empty() && s.last_run_version != updater::VERSION {
            let _ = backup::auto_backup(&s, &store, &rates, "before-update");
            modal = Some(Modal::WhatsNew);
        }
        s.last_run_version = updater::VERSION.into();

        let page = Page::Tab(s.active_tab);
        let mut app = Self {
            applied_scale: s.ui_scale,
            applied_fonts: Some((s.fonts.ui.clone(), s.fonts.display.clone())),
            saved_s,
            saved_store: store.clone(),
            saved_rates: rates.clone(),
            store,
            rates,
            calc,
            page,
            section: Section::Appearance,
            editor: Editor::default(),
            live_edit: false,
            fonts_list: FontList::default(),
            font_error,
            medical: Default::default(),
            quick: Default::default(),
            units: Default::default(),
            sizes: Default::default(),
            currency: panels::currency::CurrencyState::new(),
            history: Default::default(),
            updater: Updater::default(),
            toast: None,
            sys_corners: None,
            modal,
            icon_picker: None,
            flash: Vec::new(),
            sys,
            sys_checked: 0.0,
            style_key: None,
            applied_on_top: None,
            applied_decor: None,
            last_save_check: 0.0,
            pending_resize: None,
            zoom_resize: None,
            icon_light: None,
            #[cfg(debug_assertions)]
            shot: crate::shot::Shot::from_env(),
            edge_dir: None,
            drag_tab: None,
            now: 0.0,
            p,
            backup_opts: ExportOptions::default(),
            new_theme_name: String::new(),
            confirm_reset: false,
            ui_scale_edit: None,
            s,
        };
        let now = storage::unix_now();
        if app.s.auto_update_check && now - app.s.last_update_check > 6 * 3600 {
            app.updater.check(ctx, false);
            app.s.last_update_check = now;
        }
        app
    }

    // ------------------------------------------------------------ helpers

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), self.now));
    }

    fn add_history(&mut self, d: Done) {
        self.store.add_history(&d.expr, d.value, self.s.history_limit);
    }

    /// Text of a number for the clipboard: plain digits with the user's decimal mark.
    pub fn clip_number(&self, v: f64) -> String {
        let t = plain_number(v);
        if self.s.display.decimal == ',' { t.replace('.', ",") } else { t }
    }

    fn copy_value(&mut self, ctx: &egui::Context) {
        match self.calc.current_value() {
            Some(v) => {
                let t = self.clip_number(v);
                ctx.copy_text(t.clone());
                self.toast(format!("Copied {t}"));
            }
            None => self.toast("Nothing to copy"),
        }
    }

    pub fn open_save(&mut self, value: Option<f64>, name: String) {
        let text = match value {
            Some(v) if v != 0.0 || !self.calc.expr.is_empty() || self.calc.showing_result() => self.clip_number(v),
            _ => String::new(),
        };
        let expr = if self.calc.showing_result() { self.calc.last_expr.clone() } else { String::new() };
        self.modal = Some(Modal::SaveNumber(SaveDialog {
            id: None,
            text,
            name,
            comment: String::new(),
            color: Rgb::hex(MARK_COLORS[5].1),
            icon: "star".into(),
            expr,
            time: 0,
            focus: true,
        }));
    }

    fn edit_saved(&mut self, id: u64) {
        let Some(n) = self.store.saved.iter().find(|n| n.id == id).cloned() else { return };
        self.modal = Some(Modal::SaveNumber(SaveDialog {
            id: Some(n.id),
            text: self.clip_number(n.value),
            name: n.name,
            comment: n.comment,
            color: n.color,
            icon: n.icon,
            expr: n.expr,
            time: n.time,
            focus: false,
        }));
    }

    /// Switch to a tab and give the window that tab's size.
    pub fn switch_tab(&mut self, ctx: &egui::Context, id: u64) {
        if self.s.tab(id).is_none() {
            return;
        }
        let was = self.page;
        self.page = Page::Tab(id);
        self.s.active_tab = id;
        if was != Page::Tab(id) {
            self.editor.reset_history();
            self.editor.tab = id;
            self.apply_tab_window(ctx, id);
        }
    }

    fn apply_tab_window(&mut self, ctx: &egui::Context, id: u64) {
        if !self.s.remember_window_per_tab {
            return;
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if maximized {
            return;
        }
        if let Some([w, h]) = self.s.tab(id).and_then(|t| t.window) {
            let z = ctx.zoom_factor();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w / z, h / z)));
            self.pending_resize = Some((id, self.now));
        }
    }

    pub fn open_settings(&mut self, ctx: &egui::Context, section: Option<Section>) {
        if let Some(sec) = section {
            self.section = sec;
        }
        if self.page == Page::Settings {
            return;
        }
        self.page = Page::Settings;
        self.live_edit = false;
        // The settings need some room.
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
            let want = vec2(r.width().max(720.0), r.height().max(620.0));
            if !maximized && want != r.size() {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(want));
            }
        }
    }

    pub fn close_settings(&mut self, ctx: &egui::Context) {
        let id = if self.s.tab(self.s.active_tab).is_some_and(|t| t.visible) {
            self.s.active_tab
        } else {
            self.s.tabs.iter().find(|t| t.visible).map(|t| t.id).unwrap_or(1)
        };
        self.page = Page::Tab(id);
        self.s.active_tab = id;
        self.apply_tab_window(ctx, id);
    }

    fn visible_tabs(&self) -> Vec<(u64, String, String)> {
        self.s.tabs.iter().filter(|t| t.visible).map(|t| (t.id, t.title.clone(), t.icon.clone())).collect()
    }

    /// The first visible tab that has a display (to show a number taken from a panel).
    fn calculator_tab(&self) -> Option<u64> {
        self.s.tabs.iter().filter(|t| t.visible).find(|t| t.layout.elements.iter().any(|e| e.kind == ElementKind::Display)).map(|t| t.id)
    }

    fn current_tab_has_display(&self) -> bool {
        match self.page {
            Page::Tab(id) => self.s.tab(id).is_some_and(|t| t.layout.elements.iter().any(|e| e.kind == ElementKind::Display)),
            Page::Settings => false,
        }
    }

    /// Make the store as it is written to disk (history left out when not kept).
    fn store_for_disk(&self) -> Store {
        let mut st = self.store.clone();
        if !self.s.save_history {
            st.history.clear();
        }
        st
    }

    fn dirty(&self) -> bool {
        self.s != self.saved_s || self.store != self.saved_store || self.rates != self.saved_rates
    }

    pub fn autosave(&mut self, force: bool) {
        if !force && self.now - self.last_save_check < 1.0 {
            return;
        }
        self.last_save_check = self.now;
        if self.s != self.saved_s {
            if let Err(e) = storage::save(storage::SETTINGS_FILE, &self.s) {
                self.toast(format!("Could not save settings: {e}"));
            }
            self.saved_s = self.s.clone();
        }
        if self.store != self.saved_store {
            if let Err(e) = self.store_for_disk().save() {
                self.toast(format!("Could not save history: {e}"));
            }
            self.saved_store = self.store.clone();
        }
        if self.rates != self.saved_rates {
            if let Err(e) = self.rates.save() {
                self.toast(format!("Could not save rates: {e}"));
            }
            self.saved_rates = self.rates.clone();
        }
    }

    // ------------------------------------------------------------ per frame setup

    fn frame_setup(&mut self, ctx: &egui::Context) {
        if self.now - self.sys_checked > 2.0 || self.sys_checked == 0.0 {
            self.sys = theme::sys();
            self.sys_checked = self.now.max(0.001);
        }
        self.s.angle = self.calc.angle;
        let p = theme::palette_for(&self.s, &self.sys);
        let key = (p.clone(), self.s.ui_roundness, self.s.fonts.text_scale);
        if self.style_key.as_ref() != Some(&key) {
            theme::apply(ctx, &p, &self.s);
            self.style_key = Some(key);
        }
        self.p = p;
        ctx.data_mut(|d| d.insert_temp(widgets::glow_id(), self.s.glow));

        let fk = (self.s.fonts.ui.clone(), self.s.fonts.display.clone());
        if self.applied_fonts.as_ref() != Some(&fk) {
            self.font_error = fonts::apply(ctx, &self.s.fonts);
            self.applied_fonts = Some(fk);
        }

        // Interface size. Ctrl + / Ctrl − / Ctrl 0 change it too.
        let z = ctx.zoom_factor();
        if let Some((target, size)) = self.zoom_resize {
            // egui uses a new zoom from the next frame on: resize once it is in effect.
            if (z - target).abs() < 0.001 {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(size[0] / z, size[1] / z)));
                if let Page::Tab(id) = self.page {
                    if let Some(t) = self.s.tab_mut(id) {
                        t.window = Some(size);
                    }
                    self.pending_resize = Some((id, self.now));
                }
                self.zoom_resize = None;
            } else {
                ctx.request_repaint();
            }
        }
        if (self.s.ui_scale - self.applied_scale).abs() > 0.001 {
            let (old, new) = (self.applied_scale, self.s.ui_scale);
            ctx.set_zoom_factor(new);
            self.applied_scale = new;
            // The window grows or shrinks with what is inside; the title bar keeps
            // Windows' size. Every tab's remembered size follows.
            let r = new / old;
            let scaled = |w: [f32; 2]| [(w[0] * r).round().max(200.0), (TITLE_H + (w[1] - TITLE_H) * r).round().max(200.0)];
            for t in &mut self.s.tabs {
                if let Some(w) = &mut t.window {
                    *w = scaled(*w);
                }
            }
            let (inner, maximized) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().maximized.unwrap_or(false)));
            if let (Some(inner), false) = (inner, maximized) {
                self.zoom_resize = Some((new, scaled([inner.width() * old, inner.height() * old])));
            }
        }
        // The window icon follows the taskbar: white on a dark one, black on a light one.
        let light = theme::taskbar_light();
        if self.icon_light != Some(light) {
            if self.icon_light.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::Icon(Some(std::sync::Arc::new(crate::app_icon(light)))));
            }
            self.icon_light = Some(light);
        }

        if self.applied_on_top != Some(self.s.always_on_top) {
            let level = if self.s.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            self.applied_on_top = Some(self.s.always_on_top);
        }
        if self.applied_decor != Some(self.s.custom_title_bar) {
            if self.applied_decor.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::Decorations(!self.s.custom_title_bar));
            }
            self.applied_decor = Some(self.s.custom_title_bar);
        }
        if let Page::Tab(id) = self.page {
            if self.s.tab(id).is_none_or(|t| !t.visible) {
                self.close_settings(ctx);
            }
        }
    }

    // ------------------------------------------------------------ title bar

    fn title_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let p = self.p.clone();
        let icons = self.s.icon_style;
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let custom = self.s.custom_title_bar;
        // The whole top row stays at Windows' own size: everything in it is multiplied by
        // `k`, which cancels the interface size (zoom) used for the rest of the window.
        let k = 1.0 / ctx.zoom_factor();
        let radius = self.s.ui_roundness.min(12.0) * k;
        let shape = crate::window::shape(&self.s, maximized);
        egui::Panel::top("title-bar").exact_size(TITLE_H * k).show_separator_line(false).frame(Frame::new()).show(ui, |ui| {
            let bar = ui.max_rect();
            // The bar's background takes the window's top corners.
            shapes::paint(ui.painter(), bar, &shapes::only(&shape, [true, true, false, false]), p.toolbar, Stroke::NONE);
            // Same colour as the window (like BrowserCraft's tab row): a line marks the bar's edge.
            if p.toolbar == p.bg {
                ui.painter().hline(bar.x_range(), bar.bottom() - 0.5 * k, Stroke::new(k, p.lines));
            }
            let drag = ui.interact(bar, Id::unique("title-drag"), Sense::click_and_drag());
            if custom {
                if drag.drag_started_by(PointerButton::Primary) && self.edge_dir.is_none() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                }
            }

            // Right side: window buttons, then tools. Narrow windows get smaller buttons,
            // no logo, and the pin moves into the tabs menu.
            let narrow = bar.width() < 470.0 * k;
            let mut x = bar.right();
            if custom {
                x = self.window_buttons(ui, bar, &p, maximized, narrow, k);
            } else {
                x -= 4.0 * k;
            }
            let tw = if narrow { 30.0 } else { 34.0 } * k;
            let tool = |x: f32| Rect::from_min_max(pos2(x - tw, bar.top() + 4.0 * k), pos2(x, bar.bottom() - 4.0 * k));
            let in_settings = self.page == Page::Settings;
            if bar_button(ui, tool(x), "tb-settings", "gear-six", &p, icons, None, in_settings, radius, "Settings (Ctrl+,)", k).clicked() {
                if in_settings { self.close_settings(&ctx) } else { self.open_settings(&ctx, None) }
            }
            x -= tw + 2.0 * k;
            if !in_settings {
                let (g, tip) = if self.live_edit { ("check", "Done editing (Ctrl+E)") } else { ("pencil-simple", "Edit this tab: move and resize buttons (Ctrl+E)") };
                if bar_button(ui, tool(x), "tb-edit", g, &p, icons, None, self.live_edit, radius, tip, k).clicked() {
                    self.live_edit = !self.live_edit;
                    self.editor.reset_history();
                }
                x -= tw + 2.0 * k;
            }
            if !narrow {
                let (g, tip) = if self.s.always_on_top { ("push-pin-slash", "Stop keeping on top") } else { ("push-pin", "Keep the window on top") };
                if bar_button(ui, tool(x), "tb-pin", g, &p, icons, None, self.s.always_on_top, radius, tip, k).clicked() {
                    self.s.always_on_top = !self.s.always_on_top;
                }
                x -= tw;
            }
            x -= 8.0 * k;

            // Left side: logo and tabs.
            let mut left = bar.left() + self.s.edge_margin.clamp(4.0, 24.0) * k;
            if !narrow {
                if let Some(g) = icon_char("calculator") {
                    ui.painter().text(pos2(left + 12.0 * k, bar.center().y), Align2::CENTER_CENTER, g, FontId::new(18.0 * k, icon_family(IconStyle::Fill)), p.accent);
                    left += 28.0 * k;
                }
            }
            let area = Rect::from_min_max(pos2(left, bar.top()), pos2(x.max(left), bar.bottom()));
            self.tabs_strip(ui, area, &p, radius, narrow, k);
        });
    }

    /// Minimize / maximize / close as one island at the right end of the bar, like
    /// BrowserCraft: thin drawn icons, the close button turns red. Returns the free x.
    fn window_buttons(&mut self, ui: &mut Ui, bar: Rect, p: &Palette, maximized: bool, narrow: bool, k: f32) -> f32 {
        let ctx = ui.ctx().clone();
        let bw = if narrow { 34.0 } else { 40.0 } * k;
        let bh = (TITLE_H - 8.0).min(30.0) * k;
        let m = self.s.edge_margin.clamp(4.0, 24.0) * k;
        let island = Rect::from_min_size(pos2(bar.right() - m - bw * 3.0, bar.center().y - bh / 2.0), vec2(bw * 3.0, bh));
        let style = CornerStyle { radius: (self.s.ui_roundness - 1.0).max(0.0) * k, corners: [true; 4], ..self.s.corners };
        let style = if style.shape == CornerShape::Pill { CornerStyle { shape: CornerShape::Round, ..style } } else { style };
        let painter = ui.painter();
        shapes::paint(painter, island, &style, p.button, Stroke::new(k, p.lines));
        let line = k * match self.s.icon_style {
            IconStyle::Bold => 1.5,
            IconStyle::Fill => 1.3,
            IconStyle::Thin => 0.8,
            _ => 1.0,
        };
        let names = ["Minimize", if maximized { "Restore" } else { "Maximize" }, "Close"];
        for i in 0..3 {
            let r = Rect::from_min_size(pos2(island.left() + bw * i as f32, island.top()), vec2(bw, bh));
            let resp = ui.interact(r, Id::unique(("win-btn", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, names[i]));
            let hot = resp.hovered() || resp.is_pointer_button_down_on();
            let mut ink = p.text;
            if hot {
                let fill = if i == 2 { CLOSE_RED } else { p.hover };
                let corners = match i {
                    0 => [true, false, false, true],
                    1 => [false; 4],
                    _ => [false, true, true, false],
                };
                shapes::paint(painter, r.shrink(k), &shapes::only(&CornerStyle { radius: (style.radius - k).max(0.0), ..style }, corners), fill, Stroke::NONE);
                if i == 2 {
                    ink = Color32::WHITE;
                }
            }
            // 10 x 10 icons, like Windows' own.
            let o = r.center() - vec2(5.0, 5.0) * k;
            let pt = |x: f32, y: f32| o + vec2(x, y) * k;
            let st = Stroke::new(line, ink);
            match i {
                0 => {
                    painter.line_segment([pt(0.0, 5.5), pt(10.0, 5.5)], st);
                }
                1 if maximized => {
                    painter.rect_stroke(Rect::from_min_max(pt(0.5, 2.5), pt(7.5, 9.5)), 0.0, st, StrokeKind::Middle);
                    painter.add(egui::Shape::line(vec![pt(2.5, 2.5), pt(2.5, 0.5), pt(9.5, 0.5), pt(9.5, 7.5), pt(7.5, 7.5)], st));
                }
                1 => {
                    painter.rect_stroke(Rect::from_min_max(pt(0.5, 0.5), pt(9.5, 9.5)), 0.0, st, StrokeKind::Middle);
                }
                _ => {
                    painter.line_segment([pt(0.5, 0.5), pt(9.5, 9.5)], st);
                    painter.line_segment([pt(9.5, 0.5), pt(0.5, 9.5)], st);
                }
            }
            if resp.on_hover_text(names[i]).clicked() {
                match i {
                    0 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    1 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                    _ => ctx.send_viewport_cmd(ViewportCommand::Close),
                }
            }
        }
        island.left() - 8.0 * k
    }

    fn tabs_strip(&mut self, ui: &mut Ui, area: Rect, p: &Palette, radius: f32, pin_in_menu: bool, k: f32) {
        let ctx = ui.ctx().clone();
        let all_tabs = self.visible_tabs();
        if all_tabs.is_empty() || area.width() < 10.0 {
            return;
        }
        let font = FontId::proportional(13.5 * k);
        let icon_font = FontId::new(15.0 * k, icon_family(self.s.icon_style));
        let gap = 4.0 * k;
        let width_of = |title: &str| ui.painter().layout_no_wrap(title.to_string(), font.clone(), p.text).size().x + (15.0 + 6.0 + 22.0) * k;
        let more_w = 24.0 * k;
        let total: f32 = all_tabs.iter().map(|t| width_of(&t.1) + gap).sum::<f32>() + more_w;
        // Square tabs with an icon; names only when switched on and there is room.
        let icon_only = !self.s.tab_names || total > area.width();
        let side = (area.height() - 8.0 * k).max(16.0 * k);
        let icon_w = side;
        let shape = CornerStyle { radius, corners: [true; 4], ..self.s.corners };
        let shape = if shape.shape == CornerShape::Pill { CornerStyle { shape: CornerShape::Round, ..shape } } else { shape };
        // Tabs that do not fit go into the ▾ menu (the selected tab always stays visible).
        let fit = |room: f32| ((room + gap) / (icon_w + gap)).floor().max(0.0) as usize;
        let mut tabs = all_tabs.clone();
        // The ▾ menu is always there: every tab, the switched-off ones, "Manage tabs…".
        let overflow = true;
        let _ = pin_in_menu;
        if icon_only && fit(area.width() - more_w - gap) < all_tabs.len() {
            let n = fit(area.width() - more_w - gap).min(all_tabs.len());
            tabs.truncate(n);
            let sel = match self.page {
                Page::Tab(id) => all_tabs.iter().find(|t| t.0 == id).cloned(),
                Page::Settings => None,
            };
            if let Some(sel) = sel {
                if n > 0 && !tabs.iter().any(|t| t.0 == sel.0) {
                    tabs[n - 1] = sel;
                }
            }
        }
        let full: Vec<f32> = tabs.iter().map(|t| width_of(&t.1)).collect();
        let painter = ui.painter_at(area);
        let mut x = area.left();
        let mut rects = Vec::new();
        for (i, (id, title, icon_name)) in tabs.iter().enumerate() {
            let w = if icon_only { icon_w } else { full[i] };
            let r = Rect::from_min_size(pos2(x, area.center().y - side / 2.0), vec2(w, side));
            x += w + gap;
            rects.push((*id, r));
            let resp = ui.interact(r.intersect(area), Id::unique(("tab", *id)), Sense::click_and_drag());
            let selected = self.page == Page::Tab(*id);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, title));
            let ink = paint_tab(&painter, r, &shape, p, self.s.tab_style, selected, resp.hovered(), self.s.glow, k);
            let glyph = icon_char(icon_name).map(String::from).unwrap_or_default();
            if icon_only {
                painter.text(r.center(), Align2::CENTER_CENTER, glyph, icon_font.clone(), ink);
            } else {
                painter.text(pos2(r.left() + 11.0 * k, r.center().y), Align2::LEFT_CENTER, glyph, icon_font.clone(), ink);
                painter.text(pos2(r.left() + (11.0 + 15.0 + 6.0) * k, r.center().y), Align2::LEFT_CENTER, title, font.clone(), ink);
            }
            let resp = if icon_only { resp.on_hover_text(title) } else { resp };
            if resp.clicked() {
                self.switch_tab(&ctx, *id);
            }
            if resp.drag_started() {
                self.drag_tab = Some(*id);
            }
            let id = *id;
            resp.context_menu(|ui| {
                widgets::scale_ui(ui, k);
                if ui.button("Edit layout").clicked() {
                    self.switch_tab(&ctx, id);
                    self.live_edit = true;
                    ui.close();
                }
                if ui.button("Tab settings…").clicked() {
                    self.open_settings(&ctx, Some(Section::Tabs));
                    ui.close();
                }
                if self.s.tabs.iter().filter(|t| t.visible).count() > 1 && ui.button("Hide this tab").clicked() {
                    if let Some(t) = self.s.tab_mut(id) {
                        t.visible = false;
                    }
                    ui.close();
                }
            });
        }
        // The ▾ menu: every tab (and the pin in a narrow window).
        if overflow {
            let r = Rect::from_min_size(pos2(x, area.center().y - side / 2.0), vec2(more_w, side));
            let resp = bar_button(ui, r, "tb-more", "caret-down", p, self.s.icon_style, None, false, radius, "All tabs", k);
            egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
                widgets::scale_ui(ui, k);
                ui.set_min_width(190.0 * k);
                for (id, title, icon_name) in &all_tabs {
                    let glyph = icon_char(icon_name).map(String::from).unwrap_or_default();
                    let on = self.page == Page::Tab(*id);
                    if ui.selectable_label(on, format!("{glyph}   {title}")).clicked() {
                        self.switch_tab(&ctx, *id);
                    }
                }
                // Switched-off tabs: a click switches one on again.
                let hidden: Vec<(u64, String, String)> = self.s.tabs.iter().filter(|t| !t.visible).map(|t| (t.id, t.title.clone(), t.icon.clone())).collect();
                if !hidden.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Switched off").small().color(self.p.dim));
                    for (id, title, icon_name) in hidden {
                        let glyph = icon_char(&icon_name).map(String::from).unwrap_or_default();
                        if ui.selectable_label(false, RichText::new(format!("{glyph}   {title}")).color(self.p.dim)).on_hover_text("Switch this tab on").clicked() {
                            if let Some(t) = self.s.tab_mut(id) {
                                t.visible = true;
                            }
                            self.switch_tab(&ctx, id);
                        }
                    }
                }
                ui.separator();
                let glyph = icon_char("sliders-horizontal").map(String::from).unwrap_or_default();
                if ui.selectable_label(false, format!("{glyph}   Manage tabs…")).on_hover_text("Sort tabs, switch the ones you don't need off").clicked() {
                    self.open_settings(&ctx, Some(Section::Tabs));
                }
                if pin_in_menu {
                    let (g, label) = if self.s.always_on_top { ("push-pin-slash", "Stop keeping on top") } else { ("push-pin", "Keep on top") };
                    let glyph = icon_char(g).map(String::from).unwrap_or_default();
                    if ui.selectable_label(self.s.always_on_top, format!("{glyph}   {label}")).clicked() {
                        self.s.always_on_top = !self.s.always_on_top;
                    }
                }
            });
        }
        // Drag a tab to reorder the tabs.
        if let Some(dragged) = self.drag_tab {
            if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
                self.drag_tab = None;
            } else if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                ctx.set_cursor_icon(CursorIcon::Grabbing);
                if let Some((over, _)) = rects.iter().find(|(id, r)| *id != dragged && pos.x >= r.left() && pos.x <= r.right()) {
                    let a = self.s.tabs.iter().position(|t| t.id == dragged);
                    let b = self.s.tabs.iter().position(|t| t.id == *over);
                    if let (Some(a), Some(b)) = (a, b) {
                        let t = self.s.tabs.remove(a);
                        self.s.tabs.insert(b, t);
                    }
                }
            }
        }
    }

    fn update_banner(&mut self, ui: &mut Ui) {
        let show = match &self.updater.state {
            UpState::Available(rel) => !self.updater.dismissed && (self.updater.manual || rel.version != self.s.skipped_version),
            UpState::Downloading(_) | UpState::Installing => true,
            _ => false,
        };
        if !show {
            return;
        }
        let ctx = ui.ctx().clone();
        let p = self.p.clone();
        let icons = self.s.icon_style;
        let state = self.updater.state.clone();
        egui::Panel::top("update-banner")
            .show_separator_line(false)
            .frame(Frame::new().fill(mix(p.toolbar, p.accent, 0.16)).inner_margin(Margin::symmetric(10, 6)))
            .show(ui, |ui| {
                ui.horizontal(|ui| match state {
                    UpState::Available(rel) => {
                        ui.label(icon("arrow-circle-up", icons, 16.0).color(p.accent));
                        ui.label(RichText::new(format!("CalculatorCraft {} is available", rel.version)).strong());
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(egui::Button::new(icon("x", icons, 13.0)).frame(false)).on_hover_text("Hide until next start").clicked() {
                                self.updater.dismissed = true;
                            }
                            if ui.button("Skip this version").clicked() {
                                self.s.skipped_version = rel.version.clone();
                                self.updater.dismissed = true;
                            }
                            if ui.button("What's new").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(rel.page.clone()));
                            }
                            let label = if updater::is_installed() { "Update now" } else { "Download" };
                            if ui.add(egui::Button::new(RichText::new(label).color(p.on_accent)).fill(p.accent)).clicked() {
                                self.updater.install(&ctx, rel.clone());
                            }
                        });
                    }
                    UpState::Downloading(rel) => {
                        ui.spinner();
                        ui.label(format!("Downloading CalculatorCraft {}…", rel.version));
                    }
                    _ => {
                        ui.spinner();
                        ui.label("Starting the setup…");
                    }
                });
            });
    }

    // ------------------------------------------------------------ the tab

    fn tab_page(&mut self, ui: &mut Ui, tab_id: u64) {
        if self.live_edit {
            self.live_editor(ui, tab_id);
            return;
        }
        let Some(tab) = self.s.tab(tab_id) else { return };
        let layout = tab.layout.clone();
        let gap = self.s.button_gap;
        // The layout already leaves half a gap twice at the edges; the rest of the edge space here.
        let area = ui.available_rect_before_wrap().shrink((self.s.edge_margin - gap).max(0.0));
        let lc = view::label_ctx(&self.s, &self.calc);
        let now = self.now;
        let mut presses: Vec<Action> = Vec::new();
        let mut outs: Vec<Out> = Vec::new();
        let mut acts: Vec<DisplayAct> = Vec::new();
        if layout.elements.is_empty() {
            let p = self.p.clone();
            ui.scope_builder(UiBuilder::new().max_rect(area.shrink(20.0)), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(RichText::new("This tab is empty.").color(p.dim));
                    if ui.button("Add buttons and panels").clicked() {
                        self.live_edit = true;
                    }
                });
            });
            return;
        }
        let mut flashing = false;
        for e in &layout.elements {
            let r = view::element_rect(area, &layout, e.rect, gap);
            match &e.kind {
                ElementKind::Display => acts.extend(view::display(ui, r, e, &self.s, &self.p, &self.calc, true)),
                ElementKind::Button(a) => {
                    let resp = ui.interact(r, Id::unique(("btn", tab_id, e.id)), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.describe()));
                    let flash = self.flash_amount(a, now);
                    flashing |= flash > 0.0;
                    let look = ButtonLook { hovered: resp.hovered(), pressed: resp.is_pointer_button_down_on(), flash };
                    view::paint_button(ui.painter(), r, e, a, &self.s, &self.p, &lc, &look);
                    let resp = if matches!(a.role(), ButtonRole::Digit | ButtonRole::Operator | ButtonRole::Equals) { resp } else { resp.on_hover_text(a.describe()) };
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        presses.push(a.clone());
                    }
                }
                kind => {
                    let full = layout.elements.len() == 1 || (e.rect[0] <= 0.0 && e.rect[1] <= 0.0 && e.rect[2] >= layout.cols && e.rect[3] >= layout.rows);
                    // Free space right of the element: up to the window edge, or the gap to the next element.
                    let right = if e.rect[0] + e.rect[2] >= layout.cols - 0.01 { (ui.ctx().viewport_rect().right() - r.right()).max(0.0) } else { gap };
                    outs.extend(self.panel_ui(ui, r, e, kind, full, right))
                }
            }
        }
        if flashing {
            ui.ctx().request_repaint();
        }
        let ctx = ui.ctx().clone();
        for a in presses {
            self.press(&a, &ctx);
        }
        for a in acts {
            self.display_act(a, &ctx);
        }
        self.handle_outs(outs, &ctx);
    }

    /// A panel. `full`: it fills the tab, so it gets no box of its own (no window in a window).
    fn panel_ui(&mut self, ui: &mut Ui, r: Rect, e: &Element, kind: &ElementKind, full: bool, right: f32) -> Vec<Out> {
        let p = self.p.clone();
        let corners = e.style.corners.unwrap_or(CornerStyle::new(CornerShape::Round, self.s.ui_roundness + 4.0));
        let frameless = full && e.style.fill.is_none();
        let pad = if frameless {
            4.0
        } else {
            // Next to buttons: a plain tile like the buttons (no outline).
            let fill = e.style.fill.map(|c| c.0).unwrap_or(p.panel);
            shapes::paint(ui.painter(), r, &corners, fill, Stroke::NONE);
            (corners.radius * 0.3).clamp(8.0, 14.0)
        };
        let inner = r.shrink(pad);
        if inner.width() < 20.0 || inner.height() < 20.0 {
            return Vec::new();
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner).id_salt(("panel", e.id)).layout(egui::Layout::top_down(Align::Min)));
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        // A scroll bar goes into the padding (and, without a tile, the space up to the window edge).
        let room = if frameless { pad + right } else { pad };
        let picks = if matches!(kind, ElementKind::Quick) { self.number_picks() } else { Vec::new() };
        let cx = PanelCx { p: &p, icons: self.s.icon_style, decimal: self.s.display.decimal, fmt: self.s.display.num_format(), display_value: self.calc.current_value(), picks: &picks, room };
        match kind {
            ElementKind::Quick => panels::quick::ui(&mut child, &mut self.quick, &cx),
            ElementKind::Medical => panels::medical::ui(&mut child, &mut self.medical, &cx),
            ElementKind::Converter => panels::units::ui(&mut child, &mut self.units, &cx),
            ElementKind::Sizes => panels::sizes::ui(&mut child, &mut self.sizes, &cx),
            ElementKind::Currency => panels::currency::ui(
                &mut child,
                &mut self.currency,
                &mut self.rates,
                &mut self.s.currency_from,
                &mut self.s.currency_to,
                &mut self.s.currency_favorites,
                &cx,
            ),
            ElementKind::History => panels::history::history_ui(&mut child, &mut self.history, &mut self.store, &cx),
            ElementKind::Bookmarks => panels::history::saved_ui(&mut child, &mut self.history, &mut self.store, &cx),
            _ => Vec::new(),
        }
    }

    /// The display number, the last answers and the saved numbers, for the ▾ menus of Quick answers.
    fn number_picks(&self) -> Vec<(String, f64)> {
        let mut v = Vec::new();
        if let Some(d) = self.calc.current_value() {
            v.push(("On the display".to_string(), d));
        }
        let mut recent: Vec<_> = self.store.history.iter().collect();
        recent.sort_by_key(|h| std::cmp::Reverse(h.time));
        for h in recent.into_iter().take(5) {
            let mut e = h.expr.trim_end_matches(['=', ' ']).to_string();
            if e.chars().count() > 18 {
                e = e.chars().take(17).collect::<String>() + "…";
            }
            v.push((e, h.value));
        }
        for s in self.store.saved.iter().take(12) {
            let name = if s.name.is_empty() { "Saved number".to_string() } else { s.name.clone() };
            v.push((name, s.value));
        }
        v
    }

    fn flash_amount(&self, a: &Action, now: f64) -> f32 {
        let Some(k) = a.key() else { return 0.0 };
        self.flash.iter().filter(|(key, _)| key == k).map(|(_, t)| (1.0 - (now - t) / 0.2).clamp(0.0, 1.0) as f32).fold(0.0, f32::max)
    }

    fn flash_key(&mut self, key: &str) {
        self.flash.retain(|(_, t)| self.now - t < 0.3);
        self.flash.push((key.to_string(), self.now));
    }

    pub fn press(&mut self, a: &Action, ctx: &egui::Context) {
        match a {
            Action::PrecisionCycle => {
                self.s.display.precision = self.s.display.precision.next();
                self.toast(format!("Answers: {}", self.s.display.precision.describe()));
            }
            Action::SaveNumber => self.open_save(self.calc.current_value(), String::new()),
            Action::Copy => self.copy_value(ctx),
            Action::Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            _ => {
                if let Some(d) = self.calc.press(a) {
                    self.add_history(d);
                }
            }
        }
    }

    fn display_act(&mut self, a: DisplayAct, ctx: &egui::Context) {
        match a {
            DisplayAct::Precision(pr) => self.s.display.precision = pr,
            DisplayAct::CyclePrecision => self.press(&Action::PrecisionCycle, ctx),
            DisplayAct::CycleAngle => self.press(&Action::AngleCycle, ctx),
            DisplayAct::Copy => self.copy_value(ctx),
            DisplayAct::Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            DisplayAct::Save => self.open_save(self.calc.current_value(), String::new()),
        }
    }

    fn handle_outs(&mut self, outs: Vec<Out>, ctx: &egui::Context) {
        for o in outs {
            match o {
                Out::Use(v) | Out::Insert(v) => {
                    let insert = matches!(o, Out::Insert(_));
                    if insert { self.calc.insert_value(v) } else { self.calc.set_value(v) }
                    if !self.current_tab_has_display() {
                        if let Some(id) = self.calculator_tab() {
                            self.switch_tab(ctx, id);
                        }
                    }
                    self.toast(format!("{} {}", if insert { "Inserted" } else { "On the display:" }, self.clip_number(v)));
                }
                Out::Save(v, name) => self.open_save(Some(v), name),
                Out::EditSaved(id) => self.edit_saved(id),
                Out::EditHistory(id) => {
                    if let Some(h) = self.store.history.iter().find(|h| h.id == id) {
                        self.modal = Some(Modal::EditHistory { id, comment: h.comment.clone(), color: h.color, pinned: h.pinned });
                    }
                }
                Out::Toast(t) => self.toast(t),
            }
        }
    }

    // ------------------------------------------------------------ live layout editing

    fn live_editor(&mut self, ui: &mut Ui, tab_id: u64) {
        if self.editor.tab != tab_id {
            self.editor.reset_history();
            self.editor.tab = tab_id;
        }
        let p = self.p.clone();
        let wide = ui.available_width() > 640.0;
        let mut done = false;
        egui::Panel::top("live-edit-tools").show_separator_line(false).frame(Frame::new().fill(p.toolbar).inner_margin(Margin::symmetric(8, 5))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(format!("{} Done", icon_char("check").map(String::from).unwrap_or_default())).color(p.on_accent)).fill(p.accent)).clicked() {
                    done = true;
                }
                ui.label(RichText::new("Drag to move, drag edges to resize").small().color(p.dim));
            });
        });
        if done {
            self.live_edit = false;
            return;
        }
        let area_h = ui.available_height();
        self.layout_editor(ui, tab_id, wide, area_h, true);
    }

    /// Toolbar, canvas and properties for one tab's layout (live editing and Settings -> Layout).
    pub fn layout_editor(&mut self, ui: &mut Ui, tab_id: u64, wide: bool, height: f32, live: bool) {
        let Some(tab) = self.s.tab(tab_id) else { return };
        let kind = tab.kind;
        let window = tab.window.unwrap_or(kind.default_window());
        let mut layout = tab.layout.clone();
        let before = layout.clone();
        let p = self.p.clone();
        let mut out = EditorOut::default();
        let mut merge = |o: EditorOut| {
            out.changed |= o.changed;
            if o.pick_icon.is_some() {
                out.pick_icon = o.pick_icon;
            }
        };

        ui.scope(|ui| {
            ui.set_max_height(height);
            let s = &self.s;
            let calc = &self.calc;
            let ed = &mut self.editor;
            egui::Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
                merge(editor::toolbar(ui, &mut layout, kind, ed, &p, s));
            });
            let props_w = 280.0;
            let full = ui.available_rect_before_wrap();
            let full = Rect::from_min_size(full.min, vec2(full.width(), full.height().min(height)));
            let selected = ed.selected.is_some();
            let (canvas_slot, props_rect) = if !selected {
                (full, None)
            } else if wide {
                let split = (full.right() - props_w).max(full.left() + 120.0);
                (Rect::from_min_max(full.min, pos2(split - 6.0, full.bottom())), Some(Rect::from_min_max(pos2(split, full.top()), full.max)))
            } else {
                let ph = (full.height() * 0.42).clamp(150.0, 300.0);
                let split = full.bottom() - ph;
                (Rect::from_min_max(full.min, pos2(full.right(), split - 6.0)), Some(Rect::from_min_max(pos2(full.left(), split), full.max)))
            };
            // Live: the canvas is the window. In settings: keep the tab's window shape.
            let canvas = if live {
                canvas_slot
            } else {
                let aspect = (window[0] / window[1].max(1.0)).clamp(0.2, 5.0);
                let (mut w, mut h) = (canvas_slot.width(), canvas_slot.width() / aspect);
                if h > canvas_slot.height() {
                    h = canvas_slot.height();
                    w = h * aspect;
                }
                Rect::from_center_size(canvas_slot.center(), vec2(w, h))
            };
            if !live {
                ui.painter().rect_stroke(canvas.expand(1.0), 6.0, Stroke::new(1.0, p.lines), StrokeKind::Outside);
            }
            let mut paint = |ui: &mut Ui, r: Rect, e: &Element| paint_preview(ui, r, e, s, &p, calc);
            merge(editor::canvas(ui, canvas, &mut layout, ed, s, &p, &mut paint));
            if let Some(pr) = props_rect {
                ui.painter().rect_filled(pr, 8.0, p.panel);
                let mut child = ui.new_child(UiBuilder::new().max_rect(pr.shrink(10.0)).id_salt(("props", tab_id)).layout(egui::Layout::top_down(Align::Min)));
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut child, |ui| {
                    merge(editor::properties(ui, &mut layout, ed, &p, s));
                });
            }
            ui.allocate_rect(full, Sense::hover());
        });

        if let Some(id) = out.pick_icon {
            self.icon_picker = Some(IconPicker::new(IconTarget::Element { tab: tab_id, id }));
        }
        if layout != before {
            if let Some(t) = self.s.tab_mut(tab_id) {
                t.layout = layout;
            }
        }
    }

    // ------------------------------------------------------------ dialogs

    fn modals(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else { return };
        let keep = match &mut modal {
            Modal::SaveNumber(d) => self.save_dialog(ctx, d),
            Modal::EditHistory { id, comment, color, pinned } => self.history_dialog(ctx, *id, comment, color, pinned),
            Modal::WhatsNew => self.whats_new(ctx),
            Modal::Import(d) => self.import_dialog(ctx, d),
        };
        if keep && self.modal.is_none() {
            self.modal = Some(modal);
        }
    }

    fn save_dialog(&mut self, ctx: &egui::Context, d: &mut SaveDialog) -> bool {
        let p = self.p.clone();
        let icons = self.s.icon_style;
        let decimal = self.s.display.decimal;
        let fmt = self.s.display.full_format();
        let mut keep = true;
        let mut save = false;
        let mut delete = false;
        let resp = egui::Modal::new(Id::unique("save-number")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.horizontal(|ui| {
                ui.label(icon("bookmark-simple", icons, 20.0).color(p.accent));
                ui.heading(if d.id.is_some() { "Edit saved number" } else { "Save a number" });
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Number (you can also type a calculation)").small().color(p.dim));
            let te = ui.add(egui::TextEdit::singleline(&mut d.text).desired_width(f32::INFINITY).font(FontId::new(22.0, fonts::display_family())).hint_text("0"));
            if d.focus {
                te.request_focus();
                d.focus = false;
            }
            let value = widgets::parse_input(&d.text, decimal);
            match value {
                Some(v) => {
                    let plain = self.clip_number(v);
                    if plain != d.text.trim() {
                        ui.label(RichText::new(format!("= {}", crate::format::format_number(v, &fmt))).color(p.accent));
                    }
                }
                None if !d.text.trim().is_empty() => {
                    ui.label(RichText::new("This is not a number").color(p.danger));
                }
                None => {}
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Name").small().color(p.dim));
            ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY).hint_text("e.g. Rent, VAT rate, Room width"));
            ui.label(RichText::new("Comment").small().color(p.dim));
            let comment = ui.add(egui::TextEdit::multiline(&mut d.comment).desired_rows(3).desired_width(f32::INFINITY).hint_text("Anything you want to remember about it"));
            ui.add_space(4.0);
            ui.label(RichText::new("Colour").small().color(p.dim));
            ui.horizontal_wrapped(|ui| {
                for (name, c) in MARK_COLORS {
                    let rgb = Rgb::hex(c);
                    if widgets::swatch(ui, rgb.0, d.color == rgb, 22.0).on_hover_text(name).clicked() {
                        d.color = rgb;
                    }
                }
                let mut c = d.color.0;
                let custom = !MARK_COLORS.iter().any(|(_, m)| Rgb::hex(*m) == d.color);
                if widgets::custom_swatch(ui, &mut c, custom, 22.0) {
                    d.color = Rgb(c);
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Icon").small().color(p.dim));
                let b = ui.add(egui::Button::new(icon(&d.icon, icons, 20.0).color(d.color.0)).min_size(vec2(40.0, 32.0))).on_hover_text("Choose an icon");
                if b.clicked() {
                    self.icon_picker = Some(IconPicker::new(IconTarget::SaveDialog));
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                let ok = ui.add_enabled(value.is_some(), egui::Button::new(RichText::new("Save").color(p.on_accent)).fill(p.accent).min_size(vec2(80.0, 0.0)));
                if ok.clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
                if d.id.is_some() {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("Delete").color(p.danger)).clicked() {
                            delete = true;
                        }
                    });
                }
            });
            if value.is_some() && !comment.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && self.icon_picker.is_none() {
                save = true;
            }
            value
        });
        if resp.should_close() && self.icon_picker.is_none() {
            keep = false;
        }
        if save {
            if let Some(v) = resp.inner {
                let is_calc = widgets::parse_input(&d.text, decimal).is_some() && d.text.trim() != self.clip_number(v);
                let n = SavedNumber {
                    id: d.id.unwrap_or(0),
                    value: v,
                    name: d.name.trim().to_string(),
                    comment: d.comment.trim().to_string(),
                    color: d.color,
                    icon: d.icon.clone(),
                    expr: if is_calc { d.text.trim().to_string() } else { d.expr.clone() },
                    time: d.time,
                };
                self.store.upsert_saved(n);
                self.toast(if d.id.is_some() { "Saved number updated" } else { "Number saved" });
                keep = false;
            }
        }
        if delete {
            if let Some(id) = d.id {
                self.store.saved.retain(|n| n.id != id);
                self.toast("Saved number deleted");
            }
            keep = false;
        }
        keep
    }

    fn history_dialog(&mut self, ctx: &egui::Context, id: u64, comment: &mut String, color: &mut Option<Rgb>, pinned: &mut bool) -> bool {
        let p = self.p.clone();
        let icons = self.s.icon_style;
        let fmt = self.s.display.full_format();
        let Some(entry) = self.store.history.iter().find(|h| h.id == id).cloned() else { return false };
        let mut keep = true;
        let mut apply = false;
        let mut save_as = false;
        let resp = egui::Modal::new(Id::unique("edit-history")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.horizontal(|ui| {
                ui.label(icon("note-pencil", icons, 20.0).color(p.accent));
                ui.heading("History entry");
            });
            ui.label(RichText::new(format!("{} =", crate::format::pretty_expr(&entry.expr, &fmt))).color(p.dim));
            ui.label(RichText::new(crate::format::format_number(entry.value, &fmt)).size(22.0).strong().family(fonts::display_family()));
            ui.add_space(6.0);
            ui.label(RichText::new("Comment").small().color(p.dim));
            ui.add(egui::TextEdit::multiline(comment).desired_rows(3).desired_width(f32::INFINITY).hint_text("What was this calculation for?"));
            ui.label(RichText::new("Colour mark").small().color(p.dim));
            ui.horizontal_wrapped(|ui| {
                if widgets::chip(ui, &p, "None", color.is_none()).clicked() {
                    *color = None;
                }
                for (name, c) in MARK_COLORS {
                    let rgb = Rgb::hex(c);
                    if widgets::swatch(ui, rgb.0, *color == Some(rgb), 22.0).on_hover_text(name).clicked() {
                        *color = Some(rgb);
                    }
                }
            });
            ui.checkbox(pinned, "Pin (kept when the history is cleared)");
            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Save").color(p.on_accent)).fill(p.accent).min_size(vec2(80.0, 0.0))).clicked() {
                    apply = true;
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Save as number…").clicked() {
                        save_as = true;
                    }
                });
            });
        });
        if resp.should_close() {
            keep = false;
        }
        if apply || save_as {
            if let Some(h) = self.store.entry_mut(id) {
                h.comment = comment.trim().to_string();
                h.color = *color;
                h.pinned = *pinned;
            }
            keep = false;
        }
        if save_as {
            self.modal = Some(Modal::SaveNumber(SaveDialog {
                id: None,
                text: self.clip_number(entry.value),
                name: String::new(),
                comment: comment.trim().to_string(),
                color: color.unwrap_or(Rgb::hex(MARK_COLORS[5].1)),
                icon: "star".into(),
                expr: entry.expr.clone(),
                time: 0,
                focus: false,
            }));
        }
        keep
    }

    fn whats_new(&mut self, ctx: &egui::Context) -> bool {
        let p = self.p.clone();
        let mut keep = true;
        let resp = egui::Modal::new(Id::unique("whats-new")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading(format!("CalculatorCraft {}", updater::VERSION));
            ui.add_space(4.0);
            ui.label(RichText::new("The update is installed. Your settings, history and saved numbers were kept (a backup was made first).").color(p.dim));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("OK").color(p.on_accent)).fill(p.accent).min_size(vec2(80.0, 0.0))).clicked() {
                    keep = false;
                }
                if ui.button("Release notes").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(updater::releases_page()));
                }
            });
        });
        if resp.should_close() {
            keep = false;
        }
        keep
    }

    fn import_dialog(&mut self, ctx: &egui::Context, d: &mut ImportDialog) -> bool {
        let p = self.p.clone();
        let mut keep = true;
        let mut go = false;
        let resp = egui::Modal::new(Id::unique("import-profile")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading("Import a profile");
            ui.label(RichText::new(d.path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()).color(p.dim));
            ui.add_space(4.0);
            ui.label(backup::summary(&d.profile));
            ui.add_space(8.0);
            if d.profile.settings.is_some() {
                ui.checkbox(&mut d.settings, "Settings, themes, tabs and layouts");
            }
            if d.profile.history.is_some() {
                ui.checkbox(&mut d.history, "History and saved numbers");
                if d.history {
                    ui.indent("merge", |ui| {
                        ui.radio_value(&mut d.merge_history, true, "Add to what I have");
                        ui.radio_value(&mut d.merge_history, false, "Replace what I have");
                    });
                }
            }
            if d.profile.rates.as_ref().is_some_and(|r| !r.is_empty()) {
                ui.checkbox(&mut d.rates, "Currency rates");
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Your current profile is backed up first (Settings → Backup and restore → Automatic backups).").small().color(p.dim));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Import").color(p.on_accent)).fill(p.accent).min_size(vec2(80.0, 0.0))).clicked() {
                    go = true;
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });
        if resp.should_close() {
            keep = false;
        }
        if go {
            self.apply_import(ctx, d);
            keep = false;
        }
        keep
    }

    fn apply_import(&mut self, ctx: &egui::Context, d: &ImportDialog) {
        if let Err(e) = backup::auto_backup(&self.s, &self.store, &self.rates, "before-import") {
            self.toast(format!("Backup failed, nothing imported: {e}"));
            return;
        }
        let prof = &d.profile;
        if d.settings {
            if let Some(mut s) = prof.settings.clone() {
                backup::unpack_fonts(prof, &mut s);
                s.sanitize();
                s.last_run_version = updater::VERSION.into();
                s.last_update_check = self.s.last_update_check;
                self.s = s;
                self.calc.angle = self.s.angle;
                self.editor.reset_history();
                self.applied_on_top = None;
                if self.page != Page::Settings {
                    self.page = Page::Tab(self.s.active_tab);
                    self.apply_tab_window(ctx, self.s.active_tab);
                }
            }
        }
        if d.history {
            if let Some(st) = prof.history.clone() {
                if d.merge_history { self.store.merge(st) } else { self.store = st }
            }
        }
        if d.rates {
            if let Some(r) = prof.rates.clone() {
                self.rates = r;
            }
        }
        self.toast("Profile imported");
    }

    /// Read a profile file and ask what to import from it.
    pub fn start_import(&mut self, path: PathBuf) {
        match backup::read(&path) {
            Ok(profile) => {
                let has_settings = profile.settings.is_some();
                let has_history = profile.history.is_some();
                let has_rates = profile.rates.as_ref().is_some_and(|r| !r.is_empty());
                self.modal = Some(Modal::Import(ImportDialog { path, profile: Box::new(profile), settings: has_settings, history: has_history, merge_history: true, rates: has_rates }));
            }
            Err(e) => self.toast(format!("Could not read the profile: {e}")),
        }
    }

    fn icon_picker_ui(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.icon_picker.take() else { return };
        let p = self.p.clone();
        let style = self.s.icon_style;
        let mut chosen: Option<Option<String>> = None;
        let mut keep = true;
        let allow_default = !matches!(picker.target, IconTarget::SaveDialog);
        let resp = egui::Modal::new(Id::unique("icon-picker")).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.horizontal(|ui| {
                ui.heading("Choose an icon");
                ui.label(RichText::new(format!("{} icons", crate::icon_list::ICONS.len())).color(p.dim));
            });
            let te = ui.add(egui::TextEdit::singleline(&mut picker.search).hint_text("Search: star, heart, money, arrow…").desired_width(f32::INFINITY));
            if picker.focus {
                te.request_focus();
                picker.focus = false;
            }
            let q = picker.search.trim().to_lowercase().replace(' ', "-");
            let list: Vec<(&str, char)> = crate::icon_list::ICONS.iter().copied().filter(|(n, _)| q.is_empty() || n.contains(&q)).collect();
            let cell = 42.0;
            let cols = (ui.available_width() / cell).floor().max(1.0) as usize;
            let rows = list.len().div_ceil(cols);
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show_rows(ui, cell, rows, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (name, ch) in list.iter().skip(row * cols).take(cols) {
                            let (r, resp) = ui.allocate_exact_size(vec2(cell, cell), Sense::click());
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
                            if resp.hovered() {
                                ui.painter().rect_filled(r.shrink(2.0), 6.0, p.hover);
                            }
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, ch.to_string(), FontId::new(22.0, icon_family(style)), p.text);
                            if resp.on_hover_text(*name).clicked() {
                                chosen = Some(Some(name.to_string()));
                            }
                        }
                    });
                }
            });
            if list.is_empty() {
                ui.label(RichText::new("No icon has that name.").color(p.dim));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if allow_default && ui.button("Use the default").clicked() {
                    chosen = Some(None);
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        });
        if resp.should_close() {
            keep = false;
        }
        if let Some(choice) = chosen {
            match picker.target {
                IconTarget::Element { tab, id } => {
                    if let Some(t) = self.s.tab_mut(tab) {
                        let snapshot = t.layout.clone();
                        if let Some(e) = t.layout.get_mut(id) {
                            e.style.icon = choice.unwrap_or_default();
                            if !e.style.icon.is_empty() {
                                e.style.icon_only = true;
                            }
                            self.editor.push_undo(&snapshot);
                        }
                    }
                }
                IconTarget::Tab(id) => {
                    if let Some(t) = self.s.tab_mut(id) {
                        t.icon = choice.unwrap_or_else(|| t.kind.default_icon().to_string());
                    }
                }
                IconTarget::SaveDialog => {
                    if let (Some(Modal::SaveNumber(d)), Some(name)) = (&mut self.modal, choice) {
                        d.icon = name;
                    }
                }
            }
            keep = false;
        }
        if keep {
            self.icon_picker = Some(picker);
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((text, at)) = self.toast.clone() else { return };
        if self.now - at > 2.6 {
            self.toast = None;
            return;
        }
        let p = &self.p;
        egui::Area::new(Id::unique("toast")).order(egui::Order::Tooltip).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).interactable(false).show(ctx, |ui| {
            Frame::new()
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.lines))
                .corner_radius(shapes::widget_radius(self.s.ui_roundness + 4.0))
                .inner_margin(Margin::symmetric(14, 8))
                .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(90) })
                .show(ui, |ui| {
                    ui.label(RichText::new(text).color(p.text));
                });
        });
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    // ------------------------------------------------------------ keyboard

    fn keyboard(&mut self, ctx: &egui::Context) {
        // Shortcuts that work everywhere.
        let mut switch: Option<i32> = None;
        let mut nth: Option<usize> = None;
        let mut settings = false;
        let mut edit = false;
        let mut zoom: Option<f32> = None;
        ctx.input_mut(|i| {
            // Every press counts, even several in one frame.
            let up = i.count_and_consume_key(Modifiers::COMMAND, Key::Plus) + i.count_and_consume_key(Modifiers::COMMAND, Key::Equals);
            let down = i.count_and_consume_key(Modifiers::COMMAND, Key::Minus);
            if i.count_and_consume_key(Modifiers::COMMAND, Key::Num0) > 0 {
                zoom = Some(0.0);
            } else if up != down {
                zoom = Some(0.05 * (up as f32 - down as f32));
            }
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
                switch = Some(-1);
            } else if i.consume_key(Modifiers::CTRL, Key::Tab) {
                switch = Some(1);
            }
            let nums = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
            for (n, k) in nums.iter().enumerate() {
                if i.consume_key(Modifiers::CTRL, *k) {
                    nth = Some(n);
                }
            }
            if i.consume_key(Modifiers::CTRL, Key::Comma) {
                settings = true;
            }
            if i.consume_key(Modifiers::CTRL, Key::E) {
                edit = true;
            }
        });
        // Interface size (the title bar keeps Windows' size).
        if let Some(d) = zoom {
            let v = if d == 0.0 { crate::settings::default_scale() } else { self.s.ui_scale + d };
            self.s.ui_scale = ((v * 20.0).round() / 20.0).clamp(0.6, 2.0);
        }
        let tabs = self.visible_tabs();
        if let Some(dir) = switch {
            if !tabs.is_empty() {
                let cur = match self.page {
                    Page::Tab(id) => tabs.iter().position(|t| t.0 == id).unwrap_or(0) as i32,
                    Page::Settings => -1,
                };
                let next = (cur + dir).rem_euclid(tabs.len() as i32) as usize;
                self.switch_tab(ctx, tabs[next].0);
            }
        }
        if let Some(n) = nth {
            if let Some(t) = tabs.get(n) {
                self.switch_tab(ctx, t.0);
            }
        }
        if settings {
            if self.page == Page::Settings { self.close_settings(ctx) } else { self.open_settings(ctx, None) }
        }
        if edit && matches!(self.page, Page::Tab(_)) {
            self.live_edit = !self.live_edit;
            self.editor.reset_history();
        }

        // Typing into the calculator.
        if self.modal.is_some() || self.icon_picker.is_some() || self.live_edit || ctx.egui_wants_keyboard_input() {
            return;
        }
        let Page::Tab(_) = self.page else { return };
        if !self.current_tab_has_display() {
            return;
        }
        let decimal = self.s.display.decimal;
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                Event::Text(t) => {
                    for c in t.chars() {
                        if let Some(d) = self.calc.type_char(c, decimal) {
                            self.add_history(d);
                        }
                        let key = match c {
                            'x' | 'X' | '×' => "*".to_string(),
                            '÷' | ':' => "/".to_string(),
                            '−' => "-".to_string(),
                            ',' if decimal == ',' => ".".to_string(),
                            c => c.to_string(),
                        };
                        self.flash_key(&key);
                    }
                }
                Event::Key { key, pressed: true, modifiers, .. } => {
                    if modifiers.command {
                        match key {
                            Key::Z => self.calc.undo(),
                            Key::S => self.open_save(self.calc.current_value(), String::new()),
                            _ => {}
                        }
                        continue;
                    }
                    let (a, k) = match key {
                        Key::Enter => (Action::Equals, "="),
                        Key::Backspace => (Action::Backspace, "\u{8}"),
                        Key::Escape => (Action::Clear, "\u{1b}"),
                        Key::Delete => (Action::ClearEntry, ""),
                        _ => continue,
                    };
                    self.press(&a, ctx);
                    if !k.is_empty() {
                        self.flash_key(k);
                    }
                }
                Event::Copy | Event::Cut => self.copy_value(ctx),
                Event::Paste(text) => self.calc.paste(&text, decimal),
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------ window

    /// Which window edge the pointer is on (window without a system frame).
    fn find_edge(&self, ctx: &egui::Context) -> Option<ResizeDirection> {
        if !self.s.custom_title_bar {
            return None;
        }
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false));
        if maximized {
            return None;
        }
        let pos = ctx.input(|i| i.pointer.latest_pos())?;
        let r = ctx.viewport_rect();
        if !r.expand(1.0).contains(pos) {
            return None;
        }
        let (l, rt, t, b) = (pos.x - r.left() <= EDGE, r.right() - pos.x <= EDGE, pos.y - r.top() <= EDGE, r.bottom() - pos.y <= EDGE);
        Some(match (l, rt, t, b) {
            (true, _, true, _) => ResizeDirection::NorthWest,
            (_, true, true, _) => ResizeDirection::NorthEast,
            (true, _, _, true) => ResizeDirection::SouthWest,
            (_, true, _, true) => ResizeDirection::SouthEast,
            (true, _, _, _) => ResizeDirection::West,
            (_, true, _, _) => ResizeDirection::East,
            (_, _, true, _) => ResizeDirection::North,
            (_, _, _, true) => ResizeDirection::South,
            _ => return None,
        })
    }

    fn window_edges(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.edge_dir else { return };
        let icon = match dir {
            ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(icon);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }

    /// Remember the window size for the tab (and the window position).
    fn track_window(&mut self, ctx: &egui::Context) {
        let (inner, outer, maximized, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.outer_rect, v.maximized.unwrap_or(false), v.minimized.unwrap_or(false))
        });
        if maximized || minimized {
            return;
        }
        let z = ctx.zoom_factor();
        if let Some(o) = outer {
            let pos = [(o.min.x * z).round(), (o.min.y * z).round()];
            if self.s.window_pos != Some(pos) && pos[0] > -10_000.0 {
                self.s.window_pos = Some(pos);
            }
        }
        let Some(inner) = inner else { return };
        let size = [(inner.width() * z).round(), (inner.height() * z).round()];
        if let Some((tab, at)) = self.pending_resize {
            let target = self.s.tab(tab).and_then(|t| t.window);
            let reached = target.is_none_or(|w| (w[0] - size[0]).abs() <= 2.0 && (w[1] - size[1]).abs() <= 2.0);
            if !reached && self.now - at < 0.8 {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            self.pending_resize = None;
        }
        if !self.s.remember_window_per_tab {
            return;
        }
        if let Page::Tab(id) = self.page {
            if let Some(t) = self.s.tab_mut(id) {
                if t.window != Some(size) {
                    t.window = Some(size);
                }
            }
        }
    }
}

/// One tab in the title bar, in the chosen style (BrowserCraft's Filled / Outline /
/// Underline, with its glow). Returns the colour for the icon and name.
#[allow(clippy::too_many_arguments)]
fn paint_tab(painter: &egui::Painter, r: Rect, shape: &CornerStyle, p: &Palette, style: TabStyle, selected: bool, hovered: bool, glow: bool, k: f32) -> Color32 {
    match style {
        TabStyle::Filled => {
            let (fill, ink) = if selected {
                (p.accent, p.on_accent)
            } else if hovered {
                (mix(p.tab, p.hover, 0.8), p.text)
            } else {
                (p.tab, p.tab_text)
            };
            shapes::paint(painter, r, shape, fill, Stroke::NONE);
            if selected && glow {
                shapes::sheen(painter, r, shape);
            }
            ink
        }
        TabStyle::Outline => {
            if selected {
                if glow {
                    shapes::fade(painter, r, shape, p.accent.gamma_multiply(0.28), true, 0.7);
                    shapes::inner_glow(painter, r, shape, p.accent.gamma_multiply(0.55), 7.0 * k);
                }
                shapes::paint(painter, r.shrink(k), &CornerStyle { radius: (shape.radius - k).max(0.0), ..*shape }, Color32::TRANSPARENT, Stroke::new(2.0 * k, p.accent));
                p.text
            } else {
                let fill = if hovered { p.button } else { Color32::TRANSPARENT };
                shapes::paint(painter, r.shrink(0.5 * k), shape, fill, Stroke::new(k, p.lines));
                if hovered { p.text } else { p.tab_text }
            }
        }
        TabStyle::Underline => {
            if selected {
                shapes::paint(painter, r, shape, p.accent.gamma_multiply(0.12), Stroke::NONE);
                if glow {
                    shapes::fade(painter, r, shape, p.accent.gamma_multiply(0.55), true, 0.75);
                }
                // The line: the tab's own shape, cut to its bottom 3 px.
                let line = Rect::from_min_max(pos2(r.left(), r.bottom() - 3.0 * k), r.max);
                shapes::paint(&painter.with_clip_rect(line.intersect(painter.clip_rect())), r, shape, p.accent, Stroke::NONE);
                p.text
            } else {
                if hovered {
                    shapes::paint(painter, r, shape, p.button, Stroke::NONE);
                }
                if hovered { p.text } else { p.tab_text }
            }
        }
    }
}

/// A flat title-bar button with an icon.
#[allow(clippy::too_many_arguments)]
fn bar_button(ui: &mut Ui, rect: Rect, id: &str, glyph: &str, p: &Palette, icons: IconStyle, hover: Option<Color32>, active: bool, radius: f32, tip: &str, k: f32) -> egui::Response {
    let resp = ui.interact(rect, Id::unique(id), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, tip));
    let (fill, ink) = if active {
        (p.accent, p.on_accent)
    } else if resp.hovered() {
        match hover {
            Some(c) => (c, Color32::WHITE),
            None => (p.hover, p.text),
        }
    } else {
        (Color32::TRANSPARENT, p.tab_text)
    };
    ui.painter().rect_filled(rect, radius, fill);
    let glow = ui.data(|d| d.get_temp::<bool>(widgets::glow_id())).unwrap_or(false);
    if active && glow {
        shapes::sheen(ui.painter(), rect, &CornerStyle::new(CornerShape::Round, radius));
    }
    // With the glow on, icons light up in the accent colour under the mouse (like BrowserCraft).
    let ink = if glow && !active && hover.is_none() && resp.hovered() { p.accent } else { ink };
    if let Some(g) = icon_char(glyph) {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, g, FontId::new(15.0 * k, icon_family(icons)), ink);
    }
    resp.on_hover_text(tip)
}

/// One element drawn as a preview (layout editor).
pub fn paint_preview(ui: &mut Ui, r: Rect, e: &Element, s: &Settings, p: &Palette, calc: &Calc) {
    match &e.kind {
        ElementKind::Display => {
            view::display(ui, r, e, s, p, calc, false);
        }
        ElementKind::Button(a) => {
            let lc = view::label_ctx(s, calc);
            view::paint_button(ui.painter(), r, e, a, s, p, &lc, &ButtonLook { hovered: false, pressed: false, flash: 0.0 });
        }
        k => view::paint_panel_placeholder(ui.painter(), r, k, s, p),
    }
}

/// Open a folder in the file manager.
pub fn open_folder(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        let before = (self.page, self.section, self.live_edit, self.modal.is_some(), self.icon_picker.is_some(), self.editor.tab, self.editor.selected);
        self.frame_setup(&ctx);
        #[cfg(debug_assertions)]
        if let Some((input, page)) = self.shot.as_mut().map(|s| (s.frame(&ctx), s.take_page())) {
            if let Some(input) = input {
                self.calc.paste(&input, self.s.display.decimal);
                self.press(&Action::Equals, &ctx);
            }
            if let Some(sec) = page.and_then(|name| Section::ALL.into_iter().find(|s| s.label().eq_ignore_ascii_case(&name) || format!("{s:?}").eq_ignore_ascii_case(&name))) {
                self.open_settings(&ctx, Some(sec));
            }
        }
        if self.updater.poll() {
            self.autosave(true);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        // Pick up a finished rates download even when the currency panel is hidden.
        self.currency.poll(&mut self.rates);
        self.edge_dir = self.find_edge(&ctx);

        self.title_bar(ui);
        self.update_banner(ui);
        let page = self.page;
        let bg = self.p.bg;
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let shape = crate::window::shape(&self.s, maximized);
        egui::CentralPanel::no_frame().frame(Frame::new()).show(ui, |ui| {
            // The background takes the window's bottom corners.
            shapes::paint(ui.painter(), ui.max_rect(), &shapes::only(&shape, [false, false, true, true]), bg, Stroke::NONE);
            match page {
                Page::Settings => self.settings_page(ui),
                Page::Tab(id) => self.tab_page(ui, id),
            }
        });
        self.modals(&ctx);
        self.icon_picker_ui(&ctx);
        self.toast_ui(&ctx);
        self.keyboard(&ctx);
        self.window_edges(&ctx);
        self.track_window(&ctx);

        // A thin edge around a window without a system frame, in the window's corner shape.
        if self.s.custom_title_bar && !maximized {
            shapes::paint(ui.painter(), ctx.viewport_rect().shrink(0.5), &shape, Color32::TRANSPARENT, Stroke::new(1.0, self.p.lines));
        }
        // Windows rounds and outlines borderless windows itself: not when the app draws its own.
        let mode = crate::window::system_corners(&self.s);
        if self.sys_corners != Some(mode) && crate::window::set_system_corners(_frame, mode) {
            self.sys_corners = Some(mode);
        }

        // Things painted before a click changed them (sidebar, tabs) need one more frame.
        if before != (self.page, self.section, self.live_edit, self.modal.is_some(), self.icon_picker.is_some(), self.editor.tab, self.editor.selected) {
            ctx.request_repaint();
        }
        self.autosave(false);
        if self.dirty() {
            ctx.request_repaint_after(Duration::from_millis(1100));
        }
    }

    /// Transparent, so the window's corners can take any shape.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosave(true);
    }
}
