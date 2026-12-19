//! The Settings page: a sidebar of sections and cards of options, like BrowserCraft.

use crate::app::{App, IconPicker, IconTarget, Section};
use crate::backup;
use crate::engine::AngleMode;
use crate::fonts::FamilyInfo;
use crate::format::{self, NumFormat, Precision};
use crate::layout;
use crate::settings::{Accent, ColorRole, FontChoice, IconStyle, OnAccent, Overflow, Rgb, Settings, TabConfig, TabKind, TabStyle, ThemeMode, ThemePreset};
use crate::shapes::{self, CornerStyle};
use crate::storage;
use crate::theme::{self, ACCENTS, Palette, mix};
use crate::updater::{self, UpState};
use crate::widgets::{self, card, chip, icon, icon_char, icon_family, row, segmented, swatch};
use eframe::egui::{self, Align, Align2, Color32, FontId, Frame, Margin, Response, RichText, Sense, Stroke, StrokeKind, TextFormat, Ui, text::LayoutJob, vec2};

/// Icon and text in one label.
fn icon_text(name: &str, style: IconStyle, text: &str, color: Color32, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let glyph = icon_char(name).map(String::from).unwrap_or_default();
    job.append(&glyph, 0.0, TextFormat { font_id: FontId::new(size + 2.0, icon_family(style)), color, valign: Align::Center, ..Default::default() });
    job.append(&format!("  {text}"), 0.0, TextFormat { font_id: FontId::proportional(size), color, valign: Align::Center, ..Default::default() });
    job
}

fn hint(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).small().color(p.dim));
}

fn nav_item(ui: &mut Ui, p: &Palette, style: IconStyle, name: &str, label: &str, on: bool, narrow: bool, radius: f32) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let (fill, ink) = if on {
        (p.accent, p.on_accent)
    } else if resp.hovered() {
        (p.hover, p.text)
    } else {
        (Color32::TRANSPARENT, p.text)
    };
    ui.painter().rect_filled(rect, radius, fill);
    if on && ui.data(|d| d.get_temp::<bool>(crate::widgets::glow_id())).unwrap_or(false) {
        crate::shapes::sheen(ui.painter(), rect, &crate::shapes::CornerStyle::new(crate::shapes::CornerShape::Round, radius));
    }
    let glyph = icon_char(name).map(String::from).unwrap_or_default();
    if narrow {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, FontId::new(17.0, icon_family(style)), ink);
        resp.on_hover_text(label)
    } else {
        ui.painter().text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, glyph, FontId::new(17.0, icon_family(style)), ink);
        ui.painter().text(rect.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, label, egui::TextStyle::Body.resolve(ui.style()), ink);
        resp
    }
}

/// A small picture of a theme: background, display and a few buttons.
fn theme_tile(ui: &mut Ui, preset: &ThemePreset, s: &Settings, sys: &theme::Sys, current: bool, ink: Color32) -> Response {
    let pal = theme::palette(preset.mode, preset.accent, preset.on_accent, &preset.colors, sys);
    let (rect, resp) = ui.allocate_exact_size(vec2(150.0, 104.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, &preset.name));
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, pal.bg);
    let stroke = if current { Stroke::new(2.0, pal.accent) } else if resp.hovered() { Stroke::new(1.5, ink) } else { Stroke::new(1.0, pal.lines) };
    painter.rect_stroke(rect, 10.0, stroke, StrokeKind::Inside);
    let inner = rect.shrink(9.0);
    let corners = preset.corners.unwrap_or(s.corners);
    let small = CornerStyle { radius: (corners.radius * 0.45).min(9.0), ..corners };
    let disp = egui::Rect::from_min_size(inner.min, vec2(inner.width(), 24.0));
    shapes::paint(painter, disp, &CornerStyle { radius: (s.display_corners.radius * 0.45).min(9.0), ..s.display_corners }, pal.display, Stroke::NONE);
    painter.text(disp.right_center() - vec2(6.0, 0.0), Align2::RIGHT_CENTER, format::format_number(1234.5, &s.display.num_format()), FontId::proportional(13.0), pal.display_text);
    let by = disp.bottom() + 6.0;
    let bw = (inner.width() - 3.0 * 5.0) / 4.0;
    let colors = [pal.digit.0, pal.digit.0, pal.operator.0, pal.equals.0];
    for (i, c) in colors.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(inner.left() + i as f32 * (bw + 5.0), by), vec2(bw, 22.0));
        shapes::paint(painter, r, &small, *c, Stroke::NONE);
    }
    painter.text(egui::pos2(inner.left(), inner.bottom()), Align2::LEFT_BOTTOM, &preset.name, FontId::proportional(12.5), pal.text);
    resp
}

fn font_picker(ui: &mut Ui, id: &str, choice: &mut FontChoice, list: &Option<Vec<FamilyInfo>>, p: &Palette) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let mut items: Vec<(String, String)> = vec![(String::new(), "Built-in (default)".to_string())];
        if let Some(l) = list {
            items.extend(l.iter().map(|f| (f.name.clone(), if f.monospace { format!("{}  (monospace)", f.name) } else { f.name.clone() })));
        }
        let mut sel = if choice.is_builtin() { String::new() } else { choice.family.clone() };
        if widgets::search_combo(ui, id, choice.label(), 240.0, &items, &mut sel) {
            if sel.is_empty() {
                *choice = FontChoice::default();
                changed = true;
            } else if let Some(f) = list.as_ref().and_then(|l| l.iter().find(|f| f.name == sel)) {
                *choice = FontChoice { family: f.name.clone(), path: f.path.clone(), index: f.index };
                changed = true;
            }
        }
        if list.is_none() {
            ui.spinner();
            ui.label(RichText::new("Finding fonts…").color(p.dim));
        }
        if ui.button("From file…").on_hover_text("Use a .ttf / .otf / .ttc file").clicked() {
            if let Some(path) = rfd::FileDialog::new().add_filter("Fonts", &["ttf", "otf", "ttc"]).pick_file() {
                let family = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Font".into());
                *choice = FontChoice { family, path: path.to_string_lossy().to_string(), index: 0 };
                changed = true;
            }
        }
    });
    changed
}

impl App {
    pub fn settings_page(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let icons = self.s.icon_style;
        let narrow = ui.available_width() < 620.0;
        let radius = self.s.ui_roundness.min(12.0);
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let window_shape = crate::window::shape(&self.s, maximized);
        egui::Panel::left("settings-nav")
            .exact_size(if narrow { 54.0 } else { 210.0 })
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin::symmetric(8, 10)))
            .show(ui, |ui| {
                // Its background takes the window's bottom-left corner.
                let outer = ui.max_rect().expand2(vec2(8.0, 10.0));
                crate::shapes::paint(
                    &ui.painter().with_clip_rect(outer),
                    outer,
                    &crate::shapes::only(&window_shape, [false, false, false, true]),
                    mix(p.bg, p.toolbar, 0.6),
                    Stroke::NONE,
                );
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if nav_item(ui, &p, icons, "arrow-left", "Back to the calculator", false, narrow, radius).clicked() {
                        self.close_settings(&ctx);
                    }
                    ui.add_space(8.0);
                    for sec in Section::ALL {
                        if nav_item(ui, &p, icons, sec.icon(), sec.label(), self.section == sec, narrow, radius).clicked() {
                            self.section = sec;
                        }
                    }
                });
            });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            if self.section == Section::Layout {
                Frame::new().inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| self.sec_layout(ui));
                return;
            }
            // The right margin sits outside the scroll area, so the bar goes into it.
            let full = ui.available_rect_before_wrap();
            let content = egui::Rect::from_min_max(full.min, egui::pos2(full.right() - 18.0, full.bottom()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            crate::widgets::scroll_area(ui, 18.0, egui::ScrollArea::vertical().id_salt(("settings", self.section as u8)), |ui| {
                Frame::new().inner_margin(Margin { left: 18, right: 0, top: 14, bottom: 24 }).show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(780.0));
                    ui.horizontal(|ui| {
                        ui.label(icon(self.section.icon(), icons, 22.0).color(p.accent));
                        ui.heading(self.section.label());
                    });
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    match self.section {
                        Section::Appearance => self.sec_appearance(ui),
                        Section::Themes => self.sec_themes(ui),
                        Section::Colors => self.sec_colors(ui),
                        Section::Corners => self.sec_corners(ui),
                        Section::Text => self.sec_text(ui),
                        Section::Layout => {}
                        Section::Tabs => self.sec_tabs(ui),
                        Section::Numbers => self.sec_numbers(ui),
                        Section::History => self.sec_history(ui),
                        Section::Backup => self.sec_backup(ui),
                        Section::Updates => self.sec_updates(ui),
                    }
                });
            });
            });
        });
    }

    // ------------------------------------------------------------ appearance

    fn sec_appearance(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        card(ui, &p, "Theme", |ui| {
            ui.horizontal_wrapped(|ui| {
                for m in ThemeMode::ALL {
                    if chip(ui, &p, m.label(), self.s.theme == m).clicked() {
                        self.s.theme = m;
                    }
                }
            });
            hint(ui, &p, "System follows the Windows light / dark setting. Ready-made looks are under Themes.");
        });

        card(ui, &p, "Accent colour", |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(w) = self.sys.accent {
                    if swatch(ui, w, self.s.accent == Accent::Windows, 28.0).on_hover_text("Windows accent colour").clicked() {
                        self.s.accent = Accent::Windows;
                    }
                }
                for (i, (name, c)) in ACCENTS.iter().enumerate() {
                    let col = Rgb::hex(*c);
                    let on = if i == 0 { self.s.accent == Accent::Default || self.s.accent == Accent::Color(col) } else { self.s.accent == Accent::Color(col) };
                    if swatch(ui, col.0, on, 28.0).on_hover_text(*name).clicked() {
                        self.s.accent = if i == 0 { Accent::Default } else { Accent::Color(col) };
                    }
                }
                let mut c = theme::accent_color(self.s.accent, &self.sys);
                let custom = matches!(self.s.accent, Accent::Color(col) if !ACCENTS.iter().any(|(_, a)| Rgb::hex(*a) == col));
                if widgets::custom_swatch(ui, &mut c, custom, 28.0) {
                    self.s.accent = Accent::Color(Rgb(c));
                }
            });
            row(ui, &p, "Text on accent", "Text on the = button, the selected tab and chips", |ui| {
                segmented(ui, &p, &mut self.s.on_accent, &[(OnAccent::Auto, "Auto"), (OnAccent::Black, "Black"), (OnAccent::White, "White")]);
            });
        });

        card(ui, &p, "Icons", |ui| {
            ui.horizontal_wrapped(|ui| {
                for st in IconStyle::ALL {
                    let on = self.s.icon_style == st;
                    let ink = if on { p.on_accent } else { p.text };
                    if chip(ui, &p, icon_text("calculator", st, st.label(), ink, 14.0), on).clicked() {
                        self.s.icon_style = st;
                    }
                }
            });
            hint(ui, &p, "1 500+ Phosphor icons. Any button, tab or saved number can get its own icon (double-click a button in the layout editor).");
        });

        card(ui, &p, "Size and effects", |ui| {
            row(ui, &p, "Interface size", "Everything below the title bar (it keeps Windows' own size). Ctrl + and Ctrl − work too, Ctrl 0 goes back to 85%", |ui| {
                let mut v = self.ui_scale_edit.unwrap_or(self.s.ui_scale);
                let r = crate::widgets::slider(ui, &p, &mut v, 0.6..=2.0, 0.05, |v| format!("{:.0}%", v * 100.0));
                if r.dragged() {
                    self.ui_scale_edit = Some(v);
                } else if r.changed() || self.ui_scale_edit.is_some() {
                    self.s.ui_scale = v;
                    self.ui_scale_edit = None;
                }
            });
            row(ui, &p, "Glow", "Like BrowserCraft: a light sheen on the selected tab and the = key, a soft halo around the field you type in", |ui| {
                ui.checkbox(&mut self.s.glow, "");
            });
            row(ui, &p, "Press animation", "Buttons shrink a little when pressed", |ui| {
                ui.checkbox(&mut self.s.press_animation, "");
            });
        });

        card(ui, &p, "Window", |ui| {
            row(ui, &p, "Tabs in the title bar", "Own title bar with tabs and window buttons; off = the normal Windows frame", |ui| {
                ui.checkbox(&mut self.s.custom_title_bar, "");
            });
            row(ui, &p, "Tab names", "Show names next to the icons when they fit; off = square icon tabs", |ui| {
                ui.checkbox(&mut self.s.tab_names, "");
            });
            row(ui, &p, "Tab style", "How the selected tab is marked, like BrowserCraft: filled, an outline or a line under it", |ui| {
                for t in TabStyle::ALL {
                    if chip(ui, &p, t.label(), self.s.tab_style == t).clicked() {
                        self.s.tab_style = t;
                    }
                }
            });
            row(ui, &p, "Always on top", "Keep the calculator above other windows (the pin in the title bar)", |ui| {
                ui.checkbox(&mut self.s.always_on_top, "");
            });
            row(ui, &p, "Window size per tab", "Each tab remembers its own window size: tall for the keypad, wide for scientific", |ui| {
                ui.checkbox(&mut self.s.remember_window_per_tab, "");
            });
        });
    }

    // ------------------------------------------------------------ themes

    fn sec_themes(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let current = theme::preset_from_current(&self.s, "", &self.sys);
        let same = |t: &ThemePreset| t.mode == current.mode && t.accent == current.accent && t.colors == current.colors;
        card(ui, &p, "Ready-made themes", |ui| {
            ui.horizontal_wrapped(|ui| {
                for t in theme::builtin_themes() {
                    if theme_tile(ui, &t, &self.s, &self.sys, same(&t), p.text).clicked() {
                        theme::apply_preset(&mut self.s, &t, &self.sys);
                    }
                }
            });
            hint(ui, &p, "A theme sets the light/dark base, the accent, the colours and the button corners. Change anything afterwards.");
        });
        card(ui, &p, "My themes", |ui| {
            let mut delete = None;
            if self.s.saved_themes.is_empty() {
                hint(ui, &p, "Save the current look to come back to it later. Saved themes are part of the profile backup.");
            }
            ui.horizontal_wrapped(|ui| {
                for (i, t) in self.s.saved_themes.clone().iter().enumerate() {
                    let r = theme_tile(ui, t, &self.s, &self.sys, same(t), p.text);
                    if r.clicked() {
                        theme::apply_preset(&mut self.s, t, &self.sys);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Update with the current look").clicked() {
                            let name = t.name.clone();
                            self.s.saved_themes[i] = theme::preset_from_current(&self.s, &name, &self.sys);
                            ui.close();
                        }
                        if ui.button(RichText::new("Delete").color(p.danger)).clicked() {
                            delete = Some(i);
                            ui.close();
                        }
                    });
                }
            });
            if let Some(i) = delete {
                self.s.saved_themes.remove(i);
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.new_theme_name).hint_text("Theme name").desired_width(180.0));
                let ok = !self.new_theme_name.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new("Save the current look")).clicked() {
                    let name = self.new_theme_name.trim().to_string();
                    let t = theme::preset_from_current(&self.s, &name, &self.sys);
                    if let Some(existing) = self.s.saved_themes.iter_mut().find(|x| x.name == name) {
                        *existing = t;
                    } else {
                        self.s.saved_themes.push(t);
                    }
                    self.new_theme_name.clear();
                    self.toast("Theme saved");
                }
            });
            hint(ui, &p, "Right-click a saved theme to update or delete it.");
        });
    }

    // ------------------------------------------------------------ colours

    fn sec_colors(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let dark = p.dark;
        hint(ui, &p, &format!("You are editing the colours of the {} look. Switch the theme (Appearance) to edit the other one.", if dark { "dark" } else { "light" }));
        card(ui, &p, "Colours", |ui| {
            for role in ColorRole::ALL {
                let (title, h) = role.label();
                row(ui, &p, title, h, |ui| {
                    let mut c = theme::role_value(&p, role);
                    if ui.color_edit_button_srgba(&mut c).changed() {
                        self.s.colors_mut(dark).insert(role, Rgb(c));
                    }
                    if self.s.colors(dark).contains_key(&role) && ui.small_button("Reset").clicked() {
                        self.s.colors_mut(dark).remove(&role);
                    }
                });
            }
            ui.add_space(4.0);
            if ui.button("Reset all colours").clicked() {
                self.s.colors_mut(dark).clear();
            }
        });
        hint(ui, &p, "A single button can have its own colours too: select it in the layout editor.");
    }

    // ------------------------------------------------------------ corners

    fn sec_corners(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        card(ui, &p, "Buttons", |ui| {
            ui.horizontal(|ui| {
                for (fill, text) in [(p.digit.0, "7"), (p.operator.0, "×"), (p.equals.0, "=")] {
                    let (r, _) = ui.allocate_exact_size(vec2(64.0, 52.0), Sense::hover());
                    shapes::paint(ui.painter(), r, &self.s.corners, fill, Stroke::NONE);
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(20.0), theme::ink_on(fill, self.s.on_accent));
                }
            });
            crate::editor::corner_editor(ui, &p, &mut self.s.corners, "buttons");
        });
        card(ui, &p, "Display", |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(220.0, 56.0), Sense::hover());
            shapes::paint(ui.painter(), r, &self.s.display_corners, p.display, Stroke::new(1.0, p.lines));
            ui.painter().text(r.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, "1 234.5", FontId::proportional(24.0), p.display_text);
            crate::editor::corner_editor(ui, &p, &mut self.s.display_corners, "display");
        });
        card(ui, &p, "Spacing and the rest", |ui| {
            row(ui, &p, "Gap between buttons", "Space between elements on every tab", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.button_gap, 0.0..=24.0, 1.0, |v| format!("{v:.0} px"));
            });
            row(ui, &p, "Space at the window edges", "Between the sides of the window and the buttons, panels and title bar", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.edge_margin, 0.0..=32.0, 1.0, |v| format!("{v:.0} px"));
            });
            row(ui, &p, "Interface roundness", "Menus, cards, fields, tabs", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.ui_roundness, 0.0..=20.0, 1.0, |v| format!("{v:.0} px"));
            });
            row(ui, &p, "Own corners", "Buttons can have their own corners (layout editor)", |ui| {
                if ui.button("Remove them from all buttons").clicked() {
                    for t in &mut self.s.tabs {
                        for e in &mut t.layout.elements {
                            e.style.corners = None;
                        }
                    }
                    self.toast("All buttons use these corners now");
                }
            });
        });
    }

    // ------------------------------------------------------------ fonts

    fn sec_text(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let ctx = ui.ctx().clone();
        self.fonts_list.start(move || ctx.request_repaint());
        let list = self.fonts_list.get();
        card(ui, &p, "Interface font", |ui| {
            font_picker(ui, "font-ui", &mut self.s.fonts.ui, &list, &p);
            hint(ui, &p, "Used for every menu, label and panel.");
        });
        card(ui, &p, "Number font", |ui| {
            font_picker(ui, "font-display", &mut self.s.fonts.display, &list, &p);
            hint(ui, &p, "Used on the display and the buttons. Built-in = the interface font.");
        });
        if let Some(e) = &self.font_error {
            ui.label(RichText::new(format!("Font problem: {e}")).color(p.danger));
        }
        card(ui, &p, "Text size", |ui| {
            row(ui, &p, "Text", "Menus, panels and settings", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.fonts.text_scale, 0.7..=1.8, 0.05, |v| format!("{:.0}%", v * 100.0));
            });
            row(ui, &p, "Button labels", "Text on calculator buttons (each button can change it too)", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.fonts.button_text_scale, 0.5..=2.0, 0.05, |v| format!("{:.0}%", v * 100.0));
            });
            row(ui, &p, "Button label position", "Centred by itself for every font; move it up or down from there", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.fonts.button_text_y, -0.3..=0.3, 0.01, |v| {
                    let pct = (v * 100.0).round();
                    if pct == 0.0 { "Centred".into() } else if pct < 0.0 { format!("{:.0}% up", -pct) } else { format!("{pct:.0}% down") }
                });
            });
            row(ui, &p, "Smallest display text", "Before a long number is cut with …", |ui| {
                crate::widgets::slider(ui, &p, &mut self.s.display.min_text, 10.0..=48.0, 1.0, |v| format!("{v:.0} pt"));
            });
        });
        card(ui, &p, "Preview", |ui| {
            ui.label("The quick brown fox jumps over the lazy dog.");
            ui.label(RichText::new("1 234 567.89 + 12% = 1 382 716.04").size(26.0).family(crate::fonts::display_family()));
        });
    }

    // ------------------------------------------------------------ layout

    fn sec_layout(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let icons = self.s.icon_style;
        ui.horizontal(|ui| {
            ui.label(icon("layout", icons, 22.0).color(p.accent));
            ui.heading("Layout editor");
        });
        hint(
            ui,
            &p,
            "Pick a tab, then drag elements to move them and drag their edges to resize (X and Y separately). Edges snap to the grid and to other elements. The layout stretches with the window.",
        );
        if self.s.tab(self.editor.tab).is_none() {
            self.editor.tab = self.s.active_tab;
        }
        ui.horizontal_wrapped(|ui| {
            for t in self.s.tabs.clone() {
                let on = self.editor.tab == t.id;
                let ink = if on { p.on_accent } else if t.visible { p.text } else { p.dim };
                let r = chip(ui, &p, icon_text(&t.icon, icons, &t.title, ink, 13.5), on);
                if r.clicked() && !on {
                    self.editor.reset_history();
                    self.editor.tab = t.id;
                }
            }
        });
        let tab_id = self.editor.tab;
        if let Some(t) = self.s.tab_mut(tab_id) {
            let mut win = t.window.unwrap_or(t.kind.default_window());
            let before = win;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Window for this tab").color(p.dim));
                ui.add(egui::DragValue::new(&mut win[0]).range(240.0..=4000.0).suffix(" w"));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut win[1]).range(240.0..=4000.0).suffix(" h"));
                if ui.button("Tall ⇄ wide").on_hover_text("Swap the window's width and height and turn the layout with it").clicked() {
                    win = [win[1], win[0]];
                    t.layout.transpose();
                }
            });
            if win != before {
                t.window = Some(win);
            }
        }
        ui.add_space(4.0);
        let h = ui.available_height();
        let wide = ui.available_width() > 560.0;
        self.layout_editor(ui, tab_id, wide, h, false);
    }

    // ------------------------------------------------------------ tabs

    fn sec_tabs(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let icons = self.s.icon_style;
        let ctx = ui.ctx().clone();
        let confirm_id = egui::Id::unique("confirm-delete-tab");
        let confirm: Option<u64> = ctx.data(|d| d.get_temp(confirm_id));
        let mut new_confirm = confirm;
        card(ui, &p, "Your tabs", |ui| {
            let n = self.s.tabs.len();
            let visible = self.s.tabs.iter().filter(|t| t.visible).count();
            // Sorting.
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Sort").color(p.dim));
                if ui.button("A–Z").on_hover_text("By name").clicked() {
                    self.s.tabs.sort_by_key(|t| t.title.to_lowercase());
                }
                if ui.button("Default order").on_hover_text("Basic, Scientific, Quick, Medical, Units, Sizes, Currency, History, then your own").clicked() {
                    let order = |k: TabKind| crate::settings::default_tabs().iter().position(|t| t.kind == k).unwrap_or(usize::MAX);
                    self.s.tabs.sort_by_key(|t| order(t.kind));
                }
                if ui.button("Switched on first").clicked() {
                    self.s.tabs.sort_by_key(|t| !t.visible);
                }
                if ui.button("Switch all on").clicked() {
                    for t in &mut self.s.tabs {
                        t.visible = true;
                    }
                }
            });
            ui.add_space(4.0);
            let drag_id = egui::Id::unique("tabs-list-drag");
            let dragging: Option<usize> = ctx.data(|d| d.get_temp(drag_id));
            let mut rows: Vec<egui::Rect> = Vec::new();
            let mut move_up = None;
            let mut move_down = None;
            let mut delete = None;
            let mut reset: Option<(u64, bool)> = None;
            let mut pick = None;
            let mut edit = None;
            for (i, t) in self.s.tabs.iter_mut().enumerate() {
                let row = ui.horizontal(|ui| {
                    if dragging == Some(i) {
                        ui.set_opacity(0.45);
                    } else if !t.visible {
                        ui.set_opacity(0.6);
                    }
                    // Drag handle.
                    let (hr, handle) = ui.allocate_exact_size(vec2(18.0, 30.0), egui::Sense::drag());
                    let handle = handle.on_hover_text("Drag to move").on_hover_cursor(egui::CursorIcon::Grab);
                    ui.painter().text(hr.center(), Align2::CENTER_CENTER, icon_char("dots-six-vertical").map(String::from).unwrap_or_default(), FontId::new(16.0, icon_family(icons)), p.dim);
                    if handle.drag_started() {
                        ctx.data_mut(|d| d.insert_temp(drag_id, i));
                    }
                    // On / off (at least one tab stays on).
                    let can_switch = !t.visible || visible > 1;
                    crate::widgets::toggle(ui, &p, &mut t.visible, can_switch).on_hover_text(if t.visible { "Switch this tab off (hide it)" } else { "Switch this tab on" });
                    if ui.add(egui::Button::new(icon(&t.icon, icons, 18.0)).min_size(vec2(34.0, 30.0))).on_hover_text("Choose an icon").clicked() {
                        pick = Some(t.id);
                    }
                    ui.add(egui::TextEdit::singleline(&mut t.title).desired_width(140.0));
                    ui.label(RichText::new(t.kind.default_title()).small().color(p.dim));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if confirm == Some(t.id) {
                            if ui.button(RichText::new("Delete").color(p.danger)).clicked() {
                                delete = Some(t.id);
                                new_confirm = None;
                            }
                            if ui.button("Keep").clicked() {
                                new_confirm = None;
                            }
                        } else if n > 1 && ui.add(egui::Button::new(icon("trash", icons, 14.0)).frame(false)).on_hover_text("Delete this tab").clicked() {
                            new_confirm = Some(t.id);
                        }
                        ui.menu_button(icon("arrow-counter-clockwise", icons, 14.0), |ui| {
                            ui.label(RichText::new("Start this tab's layout again").small().color(p.dim));
                            if ui.button("Tall (portrait)").clicked() {
                                reset = Some((t.id, false));
                                ui.close();
                            }
                            if ui.button("Wide (landscape)").clicked() {
                                reset = Some((t.id, true));
                                ui.close();
                            }
                        })
                        .response
                        .on_hover_text("Reset the layout");
                        if ui.add(egui::Button::new(icon("pencil-simple", icons, 14.0)).frame(false)).on_hover_text("Edit the layout").clicked() {
                            edit = Some(t.id);
                        }
                        if ui.add_enabled(i + 1 < n, egui::Button::new(icon("arrow-down", icons, 14.0)).frame(false)).on_hover_text("Move down").clicked() {
                            move_down = Some(i);
                        }
                        if ui.add_enabled(i > 0, egui::Button::new(icon("arrow-up", icons, 14.0)).frame(false)).on_hover_text("Move up").clicked() {
                            move_up = Some(i);
                        }
                    });
                });
                rows.push(row.response.rect);
            }
            // Dropping a dragged row: a line shows where it goes.
            if let Some(from) = dragging {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                let pos = ctx.input(|i| i.pointer.latest_pos());
                let to = pos.map(|pos| rows.iter().position(|r| pos.y < r.center().y).unwrap_or(rows.len())).unwrap_or(from);
                if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
                    let y = if to < rows.len() { rows[to].top() - 2.0 } else { last.bottom() + 2.0 };
                    ui.painter().line_segment([egui::pos2(first.left(), y), egui::pos2(first.right(), y)], Stroke::new(2.0, p.accent));
                }
                if ctx.input(|i| !i.pointer.any_down()) {
                    let to = if to > from { to - 1 } else { to };
                    if to != from && from < self.s.tabs.len() {
                        let t = self.s.tabs.remove(from);
                        self.s.tabs.insert(to.min(self.s.tabs.len()), t);
                    }
                    ctx.data_mut(|d| d.remove::<usize>(drag_id));
                }
            }
            if let Some(i) = move_down {
                self.s.tabs.swap(i, i + 1);
            }
            if let Some(i) = move_up {
                self.s.tabs.swap(i, i - 1);
            }
            if let Some(id) = delete {
                self.s.tabs.retain(|t| t.id != id);
                self.s.sanitize();
            }
            if let Some((id, wide)) = reset {
                if let Some(t) = self.s.tab_mut(id) {
                    t.layout = layout::default_layout(t.kind, wide);
                    let w = t.kind.default_window();
                    t.window = Some(if wide == (w[0] > w[1]) { w } else { [w[1], w[0]] });
                }
                self.editor.reset_history();
            }
            if let Some(id) = pick {
                self.icon_picker = Some(IconPicker::new(IconTarget::Tab(id)));
            }
            if let Some(id) = edit {
                self.editor.reset_history();
                self.editor.tab = id;
                self.section = Section::Layout;
            }
            ui.add_space(6.0);
            ui.menu_button(RichText::new(format!("{} Add a tab", icon_char("plus").map(String::from).unwrap_or_default())).color(p.accent), |ui| {
                for kind in [TabKind::Custom, TabKind::Basic, TabKind::Scientific, TabKind::Quick, TabKind::Medical, TabKind::Converter, TabKind::Sizes, TabKind::Currency, TabKind::History] {
                    let label = if kind == TabKind::Custom { "Empty-ish tab (keypad to start from)".to_string() } else { kind.default_title().to_string() };
                    if ui.button(label).clicked() {
                        let id = self.s.next_tab_id();
                        self.s.tabs.push(TabConfig::new(id, kind));
                        ui.close();
                    }
                }
            });
        });
        ctx.data_mut(|d| match new_confirm {
            Some(v) => {
                d.insert_temp(confirm_id, v);
            }
            None => d.remove::<u64>(confirm_id),
        });
        hint(ui, &p, "Any panel can go on any tab: open the layout editor and use Add → Panels (history, saved numbers, converters…).");
    }

    // ------------------------------------------------------------ numbers

    fn sec_numbers(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        card(ui, &p, "Answer rounding", |ui| {
            ui.horizontal_wrapped(|ui| {
                for pr in Precision::ALL {
                    if chip(ui, &p, format!("{}  {}", pr.label(), pr.describe()), self.s.display.precision == pr).clicked() {
                        self.s.display.precision = pr;
                    }
                }
            });
            hint(ui, &p, "The 0.### switch on the display (and its button) goes through these. The full value is kept: copy and history use every digit.");
        });
        card(ui, &p, "Separators", |ui| {
            row(ui, &p, "Decimal mark", "", |ui| {
                if segmented(ui, &p, &mut self.s.display.decimal, &[('.', "1.5"), (',', "1,5")]) && self.s.display.group == self.s.display.decimal {
                    self.s.display.group = if self.s.display.decimal == ',' { ' ' } else { ',' };
                }
            });
            row(ui, &p, "Digit groups", "", |ui| {
                let dec = self.s.display.decimal;
                let mut opts: Vec<(char, &str)> = vec![('\0', "1000000"), (' ', "1 000 000"), ('\'', "1'000'000")];
                if dec != ',' {
                    opts.push((',', "1,000,000"));
                }
                if dec != '.' {
                    opts.push(('.', "1.000.000"));
                }
                segmented(ui, &p, &mut self.s.display.group, &opts);
            });
        });
        card(ui, &p, "Long numbers", |ui| {
            row(ui, &p, "When an answer does not fit", "The text shrinks first, down to the smallest size (Fonts and text)", |ui| {
                segmented(ui, &p, &mut self.s.display.overflow, &[(Overflow::Ellipsis, "Cut with …"), (Overflow::Scientific, "1.23E+20")]);
            });
        });
        card(ui, &p, "Display", |ui| {
            row(ui, &p, "Live result", "Show the answer while you type", |ui| {
                ui.checkbox(&mut self.s.display.live_preview, "");
            });
            row(ui, &p, "Indicators", "Angle unit, rounding and memory at the top of the display", |ui| {
                ui.checkbox(&mut self.s.display.show_indicators, "");
            });
            row(ui, &p, "Angle unit", "For sin, cos, tan and their inverses", |ui| {
                segmented(ui, &p, &mut self.calc.angle, &[(AngleMode::Deg, "Degrees"), (AngleMode::Rad, "Radians"), (AngleMode::Grad, "Grads")]);
            });
        });
        let fmt: NumFormat = self.s.display.num_format();
        card(ui, &p, "Preview", |ui| {
            for v in [1234567.891, 2.0 / 3.0, -0.000125, 1.5e20] {
                ui.label(RichText::new(format::format_number(v, &fmt)).size(18.0).family(crate::fonts::display_family()));
            }
        });
    }

    // ------------------------------------------------------------ history

    fn sec_history(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let ctx = ui.ctx().clone();
        let confirm_id = egui::Id::unique("confirm-clear");
        let confirm: u8 = ctx.data(|d| d.get_temp(confirm_id)).unwrap_or(0);
        let mut new_confirm = confirm;
        card(ui, &p, "History", |ui| {
            row(ui, &p, "Keep the history", "Off = the history is forgotten when you close the app (saved numbers are always kept)", |ui| {
                ui.checkbox(&mut self.s.save_history, "");
            });
            row(ui, &p, "Keep at most", "Older entries go first; pinned, coloured and commented ones stay", |ui| {
                ui.add(egui::DragValue::new(&mut self.s.history_limit).range(10..=100_000).suffix(" entries"));
            });
            let marked = self.store.history.iter().filter(|h| h.pinned || h.color.is_some() || !h.comment.is_empty()).count();
            hint(ui, &p, &format!("{} entries now, {} of them marked.", self.store.history.len(), marked));
            ui.horizontal(|ui| {
                if confirm == 1 {
                    if ui.button(RichText::new("Yes, clear the history").color(p.danger)).clicked() {
                        self.store.clear_history(false);
                        new_confirm = 0;
                    }
                    if ui.button("Cancel").clicked() {
                        new_confirm = 0;
                    }
                } else {
                    if ui.button("Clear, keep marked").clicked() {
                        self.store.clear_history(true);
                        self.toast("History cleared (marked entries kept)");
                    }
                    if ui.button("Clear everything…").clicked() {
                        new_confirm = 1;
                    }
                }
            });
        });
        card(ui, &p, "Saved numbers", |ui| {
            hint(ui, &p, &format!("{} saved numbers. Add them from the keypad (bookmark button, Ctrl+S), the history, the converters, or type any number.", self.store.saved.len()));
            if !self.store.saved.is_empty() {
                if confirm == 2 {
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("Yes, delete them all").color(p.danger)).clicked() {
                            self.store.saved.clear();
                            new_confirm = 0;
                        }
                        if ui.button("Cancel").clicked() {
                            new_confirm = 0;
                        }
                    });
                } else if ui.button("Delete all saved numbers…").clicked() {
                    new_confirm = 2;
                }
            }
        });
        ctx.data_mut(|d| d.insert_temp(confirm_id, new_confirm));
    }

    // ------------------------------------------------------------ backup

    fn sec_backup(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        card(ui, &p, "Move your profile to another computer", |ui| {
            hint(ui, &p, "A profile file holds your settings, themes, tabs and layouts, and (if ticked) more. Import it on the other computer.");
            ui.checkbox(&mut self.backup_opts.history, "History and saved numbers");
            ui.checkbox(&mut self.backup_opts.rates, "Currency rates");
            ui.checkbox(&mut self.backup_opts.fonts, "Font files you picked (so they work without installing)");
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Export profile…").color(p.on_accent)).fill(p.accent)).clicked() {
                    let name = format!("CalculatorCraft-{}.{}", chrono::Local::now().format("%Y-%m-%d"), backup::EXTENSION);
                    if let Some(path) = rfd::FileDialog::new().add_filter("CalculatorCraft profile", &[backup::EXTENSION]).set_file_name(&name).save_file() {
                        let prof = backup::build(&self.s, &self.store, &self.rates, self.backup_opts);
                        match backup::write(&path, &prof) {
                            Ok(()) => self.toast(format!("Profile saved to {}", path.display())),
                            Err(e) => self.toast(format!("Could not save: {e}")),
                        }
                    }
                }
                if ui.button("Import profile…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter("CalculatorCraft profile", &[backup::EXTENSION, "json"]).pick_file() {
                        self.start_import(path);
                    }
                }
            });
        });
        card(ui, &p, "Automatic backups", |ui| {
            hint(ui, &p, "Made before every import, reset and update. The last 10 are kept.");
            let list = backup::list_backups();
            if list.is_empty() {
                hint(ui, &p, "None yet.");
            }
            for path in list.iter().take(10) {
                ui.horizontal(|ui| {
                    ui.label(path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Restore…").clicked() {
                            self.start_import(path.clone());
                        }
                    });
                });
            }
            if ui.button("Open the backups folder").clicked() {
                crate::app::open_folder(&backup::backups_dir());
            }
        });
        card(ui, &p, "Where your data is", |ui| {
            let dir = storage::data_dir();
            ui.label(RichText::new(dir.display().to_string()).monospace());
            if storage::is_portable() {
                hint(ui, &p, "Portable mode: a file named \"portable\" is next to the program, so the data stays in its folder.");
            } else {
                hint(ui, &p, "Put an empty file named \"portable\" next to CalculatorCraft.exe to keep the data next to the program (USB stick).");
            }
            if ui.button("Open the data folder").clicked() {
                crate::app::open_folder(dir);
            }
        });
        card(ui, &p, "Start over", |ui| {
            hint(ui, &p, "Puts every setting, theme, tab and layout back to the start. History and saved numbers stay. A backup is made first.");
            ui.horizontal(|ui| {
                if self.confirm_reset {
                    if ui.button(RichText::new("Yes, reset all settings").color(p.danger)).clicked() {
                        match backup::auto_backup(&self.s, &self.store, &self.rates, "before-reset") {
                            Ok(_) => {
                                let keep_version = self.s.last_run_version.clone();
                                let keep_check = self.s.last_update_check;
                                self.s = Settings::default();
                                self.s.last_run_version = keep_version;
                                self.s.last_update_check = keep_check;
                                self.calc.angle = self.s.angle;
                                self.editor.reset_history();
                                self.toast("Settings reset");
                            }
                            Err(e) => self.toast(format!("Backup failed, nothing reset: {e}")),
                        }
                        self.confirm_reset = false;
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm_reset = false;
                    }
                } else if ui.button("Reset all settings…").clicked() {
                    self.confirm_reset = true;
                }
            });
        });
    }

    // ------------------------------------------------------------ updates

    fn sec_updates(&mut self, ui: &mut Ui) {
        let p = self.p.clone();
        let ctx = ui.ctx().clone();
        card(ui, &p, "Version", |ui| {
            ui.label(RichText::new(format!("CalculatorCraft {}", updater::VERSION)).size(18.0).strong());
            hint(ui, &p, if updater::is_installed() { "Installed copy: updates install themselves." } else { "Portable copy: updates open the download page." });
            ui.horizontal(|ui| {
                let busy = self.updater.busy();
                if ui.add_enabled(!busy, egui::Button::new("Check for updates")).clicked() {
                    self.updater.dismissed = false;
                    self.updater.check(&ctx, true);
                    self.s.last_update_check = storage::unix_now();
                }
                match self.updater.state.clone() {
                    UpState::Idle => {}
                    UpState::Checking => {
                        ui.spinner();
                        ui.label("Checking…");
                    }
                    UpState::UpToDate => {
                        ui.label(RichText::new("You have the newest version").color(p.good));
                    }
                    UpState::Available(rel) => {
                        ui.label(RichText::new(format!("Version {} is available", rel.version)).color(p.accent));
                        let label = if updater::is_installed() { "Update now" } else { "Download" };
                        if ui.add(egui::Button::new(RichText::new(label).color(p.on_accent)).fill(p.accent)).clicked() {
                            self.updater.install(&ctx, rel);
                        }
                    }
                    UpState::Downloading(rel) => {
                        ui.spinner();
                        ui.label(format!("Downloading {}…", rel.version));
                    }
                    UpState::Installing => {
                        ui.spinner();
                        ui.label("Starting the setup…");
                    }
                    UpState::Error(e) => {
                        ui.label(RichText::new(e).color(p.danger));
                    }
                }
            });
            if let UpState::Available(rel) = &self.updater.state {
                if !rel.notes.trim().is_empty() {
                    egui::CollapsingHeader::new(format!("What's new in {}", rel.version)).show(ui, |ui| {
                        ui.label(RichText::new(rel.notes.trim()).color(p.dim));
                    });
                }
            }
            row(ui, &p, "Check automatically", "Ask GitHub for a new version when the app starts (at most every 6 hours)", |ui| {
                ui.checkbox(&mut self.s.auto_update_check, "");
            });
            if !self.s.skipped_version.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Skipped version: {}", self.s.skipped_version)).color(p.dim));
                    if ui.small_button("Don't skip").clicked() {
                        self.s.skipped_version.clear();
                    }
                });
            }
        });
        card(ui, &p, "About", |ui| {
            ui.label("Open source calculator: scientific, medical, units, sizes, currency and crypto. Free, MIT licence.");
            ui.horizontal_wrapped(|ui| {
                if ui.link("Source code on GitHub").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(updater::repo_page()));
                }
                if ui.link("All releases").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(updater::releases_page()));
                }
                if ui.link("Report a problem").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(format!("{}/issues", updater::repo_page())));
                }
            });
            ui.add_space(4.0);
            hint(ui, &p, "Made with Rust and egui. Icons: Phosphor (MIT). Rates: ExchangeRate-API (open.er-api.com), Frankfurter (ECB), CoinGecko.");
            hint(ui, &p, "Medical calculators are for reference only and do not replace a clinician's judgement.");
        });
    }
}
