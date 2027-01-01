//! Menu bar, toolbar, status bar and dialogs.

use crate::app::*;
use crate::capture::Hotkey;
use crate::doc::*;
use crate::effects;
use crate::icons;
use crate::settings::*;
use crate::style::pal;
use egui::{vec2, Align, Color32, Context, Layout, RichText, Sense};

impl App {
    pub fn top_bar(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        egui::TopBottomPanel::top("menu")
            .frame(
                egui::Frame::new()
                    .fill(p.bg0)
                    .inner_margin(egui::Margin::symmetric(6, 3)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    egui::menu::bar(ui, |ui| {
                        self.menus(ui, ctx);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cap = egui::Button::new(
                            RichText::new("●  Aufnahme").color(Color32::WHITE).strong(),
                        )
                        .fill(capture_red())
                        .corner_radius(12.0)
                        .min_size(vec2(110.0, 26.0));
                        if ui
                            .add(cap)
                            .on_hover_text("Aufnahmefenster öffnen (Strg+N)")
                            .clicked()
                        {
                            self.capture_open = true;
                        }
                        ui.add_space(8.0);
                        let lib_sel = self.page == Page::Library;
                        if ui.selectable_label(lib_sel, "▦  Bibliothek").clicked() {
                            self.page = if lib_sel { Page::Editor } else { Page::Library };
                            self.lib_dirty = true;
                        }
                        if ui.selectable_label(!lib_sel, "✎  Editor").clicked() {
                            self.page = Page::Editor;
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new("ScreenCraft").color(p.text_dim).size(12.0));
                    });
                });
            });
    }

    fn menus(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let has_doc = self.doc().is_some();
        let is_img = self
            .doc()
            .map(|d| d.kind == DocKind::Image)
            .unwrap_or(false);
        ui.menu_button("Datei", |ui| {
            if ui
                .add(egui::Button::new("Neue Aufnahme …").shortcut_text("Strg+N"))
                .clicked()
            {
                self.capture_open = true;
                ui.close_menu();
            }
            if ui.button("Neues Bild …").clicked() {
                self.dialogs.new_image = true;
                ui.close_menu();
            }
            if ui.button("Neu aus Zwischenablage").clicked() {
                match App::clipboard_image() {
                    Some(img) => {
                        self.add_doc(img, None);
                    }
                    None => self.set_status("Die Zwischenablage enthält kein Bild"),
                }
                ui.close_menu();
            }
            ui.separator();
            if ui
                .add(egui::Button::new("Öffnen …").shortcut_text("Strg+O"))
                .clicked()
            {
                ui.close_menu();
                self.open_dialog();
            }
            if ui
                .add_enabled(
                    has_doc,
                    egui::Button::new("Speichern").shortcut_text("Strg+S"),
                )
                .clicked()
            {
                ui.close_menu();
                self.save();
            }
            if ui
                .add_enabled(
                    has_doc,
                    egui::Button::new("Speichern unter …").shortcut_text("Strg+Umschalt+S"),
                )
                .clicked()
            {
                ui.close_menu();
                self.save_as();
            }
            if ui
                .add_enabled(has_doc, egui::Button::new("Alle in Bibliothek sichern"))
                .clicked()
            {
                self.save_all_to_library();
                ui.close_menu();
            }
            ui.separator();
            if ui
                .add_enabled(has_doc, egui::Button::new("Schließen"))
                .clicked()
            {
                if let Some(i) = self.cur {
                    self.close_doc(i);
                }
                ui.close_menu();
            }
            if ui.button("Bibliotheksordner öffnen").clicked() {
                crate::util::open_folder(&self.settings.library());
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Beenden").clicked() {
                if self.allow_exit() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.close_menu();
            }
        });
        ui.menu_button("Bearbeiten", |ui| {
            let can_undo = self.doc().map(|d| !d.undo.is_empty()).unwrap_or(false);
            let can_redo = self.doc().map(|d| !d.redo.is_empty()).unwrap_or(false);
            if ui
                .add_enabled(
                    can_undo,
                    egui::Button::new("Rückgängig").shortcut_text("Strg+Z"),
                )
                .clicked()
            {
                self.undo();
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    can_redo,
                    egui::Button::new("Wiederholen").shortcut_text("Strg+Y"),
                )
                .clicked()
            {
                self.redo();
                ui.close_menu();
            }
            ui.separator();
            if ui
                .add_enabled(
                    is_img,
                    egui::Button::new("Ausschneiden").shortcut_text("Strg+X"),
                )
                .clicked()
            {
                self.cut_selection();
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    has_doc,
                    egui::Button::new("Kopieren").shortcut_text("Strg+C"),
                )
                .clicked()
            {
                self.copy_selection_or_all();
                ui.close_menu();
            }
            if ui
                .add_enabled(has_doc, egui::Button::new("Alles kopieren"))
                .clicked()
            {
                self.copy_all();
                ui.close_menu();
            }
            if ui
                .add(egui::Button::new("Einfügen").shortcut_text("Strg+V"))
                .clicked()
            {
                self.paste();
                ui.close_menu();
            }
            if ui
                .add_enabled(is_img, egui::Button::new("Löschen").shortcut_text("Entf"))
                .clicked()
            {
                self.delete_selected();
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    is_img,
                    egui::Button::new("Alles auswählen").shortcut_text("Strg+A"),
                )
                .clicked()
            {
                self.select_all_pixels();
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Einstellungen …").clicked() {
                self.dialogs.settings = true;
                ui.close_menu();
            }
        });
        ui.menu_button("Bild", |ui| {
            ui.add_enabled_ui(is_img, |ui| {
                if ui.button("Zuschneiden").clicked() {
                    self.set_tool(Tool::Crop);
                    ui.close_menu();
                }
                if ui.button("Automatisch zuschneiden").clicked() {
                    self.apply_image_op(effects::trim);
                    ui.close_menu();
                }
                if ui.button("Leinwandgröße …").clicked() {
                    if let Some((w, h)) = self.doc().map(|d| (d.w(), d.h())) {
                        self.dialogs.canvas_w = w;
                        self.dialogs.canvas_h = h;
                    }
                    self.dialogs.canvas = true;
                    ui.close_menu();
                }
                if ui.button("Bildgröße ändern …").clicked() {
                    if let Some((w, h)) = self.doc().map(|d| (d.w(), d.h())) {
                        self.fx.scale_w = w;
                        self.fx.scale_h = h;
                    }
                    self.dialogs.resize = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("90° nach rechts drehen").clicked() {
                    self.apply_image_op(image::imageops::rotate90);
                    ui.close_menu();
                }
                if ui.button("90° nach links drehen").clicked() {
                    self.apply_image_op(image::imageops::rotate270);
                    ui.close_menu();
                }
                if ui.button("180° drehen").clicked() {
                    self.apply_image_op(image::imageops::rotate180);
                    ui.close_menu();
                }
                if ui.button("Horizontal spiegeln").clicked() {
                    self.apply_image_op(image::imageops::flip_horizontal);
                    ui.close_menu();
                }
                if ui.button("Vertikal spiegeln").clicked() {
                    self.apply_image_op(image::imageops::flip_vertical);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Alles reduzieren (Objekte ins Bild)").clicked() {
                    self.apply_image_op(|i| i.clone());
                    ui.close_menu();
                }
                if ui.button("Text erfassen (Texterkennung)").clicked() {
                    if let Some(img) = self.flattened() {
                        self.run_ocr(img);
                    }
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button("Effekte", |ui| {
                    for e in effects::Effect::all() {
                        if ui.button(e.label()).clicked() {
                            self.settings.show_side = true;
                            self.side_tab = SideTab::Effects;
                            self.effect = Some(*e);
                            ui.close_menu();
                        }
                    }
                });
            });
        });
        ui.menu_button("Aufnahme", |ui| {
            if ui.button("Aufnahmefenster …").clicked() {
                self.capture_open = true;
                ui.close_menu();
            }
            ui.separator();
            let quick = [
                ("Alles in einem", CapMode::AllInOne, SelMode::Region),
                ("Bereich", CapMode::Image, SelMode::Region),
                ("Fenster", CapMode::Image, SelMode::Window),
                ("Vollbild", CapMode::Image, SelMode::Fullscreen),
                ("Alle Bildschirme", CapMode::Image, SelMode::AllScreens),
                ("Bildlauffenster", CapMode::Image, SelMode::Scrolling),
                ("Freihand", CapMode::Image, SelMode::Freehand),
                ("Menü (mit Verzögerung)", CapMode::Image, SelMode::Menu),
                ("Text erfassen", CapMode::Image, SelMode::Ocr),
                ("Video als GIF", CapMode::Video, SelMode::Region),
            ];
            for (label, mode, sel) in quick {
                if ui.button(label).clicked() {
                    ui.close_menu();
                    let mut o = self.settings.capture.clone();
                    o.mode = mode;
                    o.selection = sel;
                    self.start_capture(ctx, o);
                }
            }
            ui.separator();
            if ui.button("Aus Zwischenablage").clicked() {
                ui.close_menu();
                match App::clipboard_image() {
                    Some(img) => {
                        self.add_doc(img, None);
                    }
                    None => self.set_status("Die Zwischenablage enthält kein Bild"),
                }
            }
            if ui.button("Aus Datei …").clicked() {
                ui.close_menu();
                self.open_dialog();
            }
        });
        ui.menu_button("Teilen", |ui| {
            if ui
                .add_enabled(has_doc, egui::Button::new("In die Zwischenablage kopieren"))
                .clicked()
            {
                self.copy_all();
                ui.close_menu();
            }
            if ui
                .add_enabled(has_doc, egui::Button::new("Als Datei speichern …"))
                .clicked()
            {
                ui.close_menu();
                self.save_as();
            }
            if ui
                .add_enabled(
                    has_doc,
                    egui::Button::new("Schnell speichern (Ausgabeordner)"),
                )
                .clicked()
            {
                ui.close_menu();
                self.quick_save();
            }
            if ui
                .add_enabled(has_doc, egui::Button::new("Im Explorer zeigen"))
                .clicked()
            {
                if let Some(d) = self.doc() {
                    let p = d.external_path.clone().unwrap_or_else(|| {
                        let ext = if d.kind == DocKind::Gif { "gif" } else { "png" };
                        crate::util::library_path(&d.lib_path, ext)
                    });
                    crate::util::open_in_explorer(&p);
                }
                ui.close_menu();
            }
            if ui.button("Ausgabeordner öffnen").clicked() {
                crate::util::open_folder(&self.settings.output_dir());
                ui.close_menu();
            }
        });
        ui.menu_button("Ansicht", |ui| {
            if ui.button("Editor").clicked() {
                self.page = Page::Editor;
                ui.close_menu();
            }
            if ui.button("Bibliothek").clicked() {
                self.page = Page::Library;
                self.lib_dirty = true;
                ui.close_menu();
            }
            ui.separator();
            if ui
                .add(egui::Button::new("Vergrößern").shortcut_text("Strg++"))
                .clicked()
            {
                self.zoom_by(1.25);
                ui.close_menu();
            }
            if ui
                .add(egui::Button::new("Verkleinern").shortcut_text("Strg+-"))
                .clicked()
            {
                self.zoom_by(0.8);
                ui.close_menu();
            }
            if ui
                .add(egui::Button::new("An Fenster anpassen").shortcut_text("Strg+0"))
                .clicked()
            {
                self.fit_pending = true;
                ui.close_menu();
            }
            if ui.button("Originalgröße (100 %)").clicked() {
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
                self.center_image();
                ui.close_menu();
            }
            ui.separator();
            if ui
                .checkbox(
                    &mut self.settings.show_tray,
                    "Ablage (zuletzt aufgenommen) anzeigen",
                )
                .changed()
            {
                self.settings_dirty = true;
            }
            if ui
                .checkbox(&mut self.settings.show_side, "Seitenleiste anzeigen")
                .changed()
            {
                self.settings_dirty = true;
            }
            ui.separator();
            ui.label("Design");
            for t in [UiTheme::Dark, UiTheme::Light, UiTheme::System] {
                if ui.radio(self.settings.theme == t, t.label()).clicked() {
                    self.settings.theme = t;
                    self.settings_dirty = true;
                    ui.close_menu();
                }
            }
        });
        ui.menu_button("Hilfe", |ui| {
            if ui.button("Tastenkürzel").clicked() {
                self.dialogs.shortcuts = true;
                ui.close_menu();
            }
            if ui.button("Datenschutz …").clicked() {
                self.dialogs.settings_tab = 4;
                self.dialogs.settings = true;
                ui.close_menu();
            }
            if ui.button("Über ScreenCraft").clicked() {
                self.dialogs.about = true;
                ui.close_menu();
            }
        });
    }

    pub fn quick_save(&mut self) {
        let fmt = self.settings.save_format;
        let ext = if self.doc().is_some_and(|d| d.kind == DocKind::Gif) {
            "gif"
        } else {
            fmt.ext()
        };
        let base =
            crate::util::unique_base(&self.settings.output_dir(), &self.settings.file_prefix);
        let path = crate::util::library_path(&base, ext);
        self.write_to(path);
    }

    pub fn tool_bar(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        let is_img = self
            .doc()
            .map(|d| d.kind == DocKind::Image)
            .unwrap_or(false);
        egui::TopBottomPanel::top("tools")
            .frame(
                egui::Frame::new()
                    .fill(p.bg1)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .stroke(egui::Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(is_img, |ui| {
                        let primary = Tool::main_tools();
                        let count = (((ui.available_width() - 500.0) / 64.0).floor() as usize)
                            .clamp(4, primary.len());
                        for t in &primary[..count] {
                            self.tool_button(ui, *t);
                        }
                        // "Mehr": the remaining tools
                        let more_active = !primary[..count].contains(&self.tool);
                        let (r, resp) = ui.allocate_exact_size(vec2(58.0, 50.0), Sense::click());
                        let bg = if more_active {
                            p.bg3
                        } else if resp.hovered() {
                            p.bg2
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(r, 6.0, bg);
                        let icon_r = egui::Rect::from_center_size(
                            egui::pos2(r.center().x, r.top() + 17.0),
                            vec2(22.0, 22.0),
                        );
                        if more_active {
                            icons::tool_icon(ui.painter(), icon_r, self.tool, p.text, accent());
                        } else {
                            for k in 0..3 {
                                ui.painter().circle_filled(
                                    egui::pos2(
                                        icon_r.center().x - 7.0 + k as f32 * 7.0,
                                        icon_r.center().y,
                                    ),
                                    2.2,
                                    p.text,
                                );
                            }
                        }
                        let label = if more_active {
                            self.tool.label()
                        } else {
                            "Mehr"
                        };
                        ui.painter().text(
                            egui::pos2(r.center().x, r.bottom() - 9.0),
                            egui::Align2::CENTER_CENTER,
                            format!("{} ▾", label),
                            egui::FontId::proportional(11.0),
                            p.text_dim,
                        );
                        let popup_id = ui.make_persistent_id("more_tools");
                        if resp.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(popup_id));
                        }
                        egui::popup::popup_below_widget(
                            ui,
                            popup_id,
                            &resp,
                            egui::PopupCloseBehavior::CloseOnClick,
                            |ui| {
                                ui.set_min_width(170.0);
                                for t in primary[count..].iter().chain(Tool::more_tools()) {
                                    ui.horizontal(|ui| {
                                        let (ir, _) = ui
                                            .allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                                        icons::tool_icon(
                                            ui.painter(),
                                            ir.shrink(1.0),
                                            *t,
                                            p.text,
                                            accent(),
                                        );
                                        if ui.selectable_label(self.tool == *t, t.label()).clicked()
                                        {
                                            self.set_tool(*t);
                                        }
                                    });
                                }
                            },
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let side = self.settings.show_side;
                        if ui
                            .selectable_label(
                                side && self.side_tab == SideTab::Effects,
                                RichText::new("✨ Effekte"),
                            )
                            .clicked()
                        {
                            if side && self.side_tab == SideTab::Effects {
                                self.settings.show_side = false;
                            } else {
                                self.settings.show_side = true;
                                self.side_tab = SideTab::Effects;
                            }
                            self.settings_dirty = true;
                        }
                        if ui
                            .selectable_label(
                                side && self.side_tab == SideTab::Properties,
                                RichText::new("☰ Eigenschaften"),
                            )
                            .clicked()
                        {
                            if side && self.side_tab == SideTab::Properties {
                                self.settings.show_side = false;
                            } else {
                                self.settings.show_side = true;
                                self.side_tab = SideTab::Properties;
                            }
                            self.settings_dirty = true;
                        }
                        ui.separator();
                        if ui
                            .add_enabled(self.doc().is_some(), egui::Button::new("⎘ Kopieren"))
                            .on_hover_text("Ganzes Bild in die Zwischenablage (Strg+C)")
                            .clicked()
                        {
                            self.copy_all();
                        }
                        if ui
                            .add_enabled(self.doc().is_some(), egui::Button::new("💾 Speichern"))
                            .on_hover_text("Speichern unter … (Strg+Umschalt+S)")
                            .clicked()
                        {
                            self.save_as();
                        }
                        let can_redo = self.doc().map(|d| !d.redo.is_empty()).unwrap_or(false);
                        let can_undo = self.doc().map(|d| !d.undo.is_empty()).unwrap_or(false);
                        if ui
                            .add_enabled(can_redo, egui::Button::new("↷"))
                            .on_hover_text("Wiederholen (Strg+Y)")
                            .clicked()
                        {
                            self.redo();
                        }
                        if ui
                            .add_enabled(can_undo, egui::Button::new("↶"))
                            .on_hover_text("Rückgängig (Strg+Z)")
                            .clicked()
                        {
                            self.undo();
                        }
                    });
                });
            });
    }

    fn tool_button(&mut self, ui: &mut egui::Ui, t: Tool) {
        let p = pal(self.dark);
        let (r, resp) = ui.allocate_exact_size(vec2(58.0, 50.0), Sense::click());
        let active = self.tool == t;
        let bg = if active {
            p.bg3
        } else if resp.hovered() {
            p.bg2
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(r, 6.0, bg);
        if active {
            ui.painter().rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(r.left() + 10.0, r.bottom() - 3.0),
                    egui::pos2(r.right() - 10.0, r.bottom() - 1.0),
                ),
                1.0,
                accent(),
            );
        }
        let icon_col = if ui.is_enabled() {
            p.text
        } else {
            p.text_dim.gamma_multiply(0.5)
        };
        let col_style = self
            .styles
            .get(&t)
            .map(|s| s.fg)
            .unwrap_or([0xFC, 0x42, 0x42, 255]);
        let acc = if col_style[3] > 0 {
            c32(col_style)
        } else {
            accent()
        };
        let icon_r = egui::Rect::from_center_size(
            egui::pos2(r.center().x, r.top() + 17.0),
            vec2(22.0, 22.0),
        );
        icons::tool_icon(ui.painter(), icon_r, t, icon_col, acc);
        ui.painter().text(
            egui::pos2(r.center().x, r.bottom() - 10.0),
            egui::Align2::CENTER_CENTER,
            t.label(),
            egui::FontId::proportional(11.0),
            if active { p.text } else { p.text_dim },
        );
        if resp.on_hover_text(t.hint()).clicked() {
            self.set_tool(t);
        }
    }

    pub fn status_bar(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(p.bg0)
                    .inner_margin(egui::Margin::symmetric(8, 2)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.status_time.elapsed() < std::time::Duration::from_secs(8)
                        && !self.status.is_empty()
                    {
                        ui.label(RichText::new(&self.status).color(p.text).size(12.0));
                    } else if self.page == Page::Editor && self.doc().is_none() {
                        ui.label(
                            RichText::new("Strg+O  Datei öffnen     ·     Strg+V  Bild einfügen")
                                .color(p.text_dim)
                                .size(12.0),
                        );
                    } else if self.page == Page::Editor {
                        ui.label(RichText::new(self.tool.hint()).color(p.text_dim).size(12.0));
                    } else {
                        ui.label(
                            RichText::new("Klick zum Öffnen · Rechtsklick für weitere Aktionen")
                                .color(p.text_dim)
                                .size(12.0),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let privacy = if self.settings.auto_library {
                            "Bibliothek aktiv"
                        } else {
                            "Automatische Ablage aus"
                        };
                        if ui
                            .small_button(privacy)
                            .on_hover_text("Datenschutz und Speicherung")
                            .clicked()
                        {
                            self.dialogs.settings = true;
                            self.dialogs.settings_tab = 4;
                        }
                        ui.separator();
                        if let Some((dw, dh)) = self.doc().map(|d| (d.w(), d.h())) {
                            if self.page == Page::Editor {
                                if ui.small_button("Anpassen").clicked() {
                                    self.fit_pending = true;
                                }
                                if ui.small_button("100 %").clicked() {
                                    self.zoom = 1.0;
                                    self.center_image();
                                }
                                let mut z = self.zoom * 100.0;
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut z)
                                            .range(0.1..=1600.0)
                                            .suffix(" %")
                                            .speed(1.0),
                                    )
                                    .changed()
                                {
                                    let k = (z / 100.0) / self.zoom;
                                    self.zoom_by(k);
                                }
                                ui.label(
                                    RichText::new(format!("{} × {} px", dw, dh))
                                        .color(p.text_dim)
                                        .size(12.0),
                                );
                            }
                        }
                    });
                });
            });
    }

    pub fn center_image(&mut self) {
        if let Some(d) = self.doc() {
            let size = egui::vec2(d.w() as f32, d.h() as f32) * self.zoom;
            self.pan = (self.canvas_rect.size() - size) / 2.0;
        }
    }

    pub fn dialogs(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        if self.dialogs.about {
            let mut open = true;
            egui::Window::new("Über ScreenCraft")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(concat!("ScreenCraft ", env!("CARGO_PKG_VERSION")));
                        ui.label("Bildschirmaufnahme und Bildbearbeitung");
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Vollversion · Freeware")
                                .strong()
                                .color(Color32::from_rgb(0x0C, 0xBB, 0x5B)),
                        );
                        ui.label(
                            "Kein Konto, keine Registrierung, keine Testphase, keine Werbung.",
                        );
                        ui.label("Alle Funktionen sind ohne Einschränkung freigeschaltet.");
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Bibliothek: {}",
                                self.settings.library().display()
                            ))
                            .color(p.text_dim)
                            .size(11.0),
                        );
                    });
                });
            self.dialogs.about = open;
        }
        if self.dialogs.shortcuts {
            let mut open = true;
            egui::Window::new("Tastenkürzel").collapsible(false).open(&mut open).show(ctx, |ui| {
                egui::Grid::new("keys").num_columns(2).striped(true).show(ui, |ui| {
                    let rows = [
                        (self.settings.hotkey.label(), if self.settings.hotkey == Hotkey::None { "Globales Tastenkürzel deaktiviert" } else if self.hotkey_ok { "Aufnahme starten (überall in Windows)" } else { "Tastenkürzel belegt" }),
                        ("Strg+Umschalt+C", "Aufnahme starten (im Programm)"),
                        ("Strg+N", "Aufnahmefenster öffnen"),
                        ("Strg+Z / Strg+Y", "Rückgängig / Wiederholen"),
                        ("Strg+C / Strg+X / Strg+V", "Kopieren / Ausschneiden / Einfügen"),
                        ("Strg+A", "Alles auswählen"),
                        ("Strg+S / Strg+Umschalt+S", "Speichern / Speichern unter"),
                        ("Strg+O", "Öffnen"),
                        ("Entf", "Auswahl löschen"),
                        ("Eingabe", "Zuschneiden anwenden / Vieleck beenden"),
                        ("Esc", "Abbrechen"),
                        ("Pfeiltasten", "Objekt verschieben (Umschalt: 10 px)"),
                        ("Strg+Mausrad", "Zoomen"),
                        ("Mittlere Maustaste / Leertaste", "Bild verschieben"),
                        ("A T L R S N H B C M V P E F W G", "Pfeil, Text, Legende, Form, Stempel, Schritt, Marker, Unschärfe, Zuschneiden, Auswahl, Verschieben, Stift, Radierer, Füllen, Zauberstab, Lupe"),
                    ];
                    for (k, d) in rows {
                        ui.label(RichText::new(k).strong());
                        ui.label(d);
                        ui.end_row();
                    }
                });
            });
            self.dialogs.shortcuts = open;
        }
        if self.dialogs.new_image {
            let mut open = true;
            let mut create = false;
            egui::Window::new("Neues Bild")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    egui::Grid::new("newimg").num_columns(2).show(ui, |ui| {
                        ui.label("Breite");
                        ui.add(
                            egui::DragValue::new(&mut self.dialogs.new_w)
                                .range(1..=12000)
                                .suffix(" px"),
                        );
                        ui.end_row();
                        ui.label("Höhe");
                        ui.add(
                            egui::DragValue::new(&mut self.dialogs.new_h)
                                .range(1..=12000)
                                .suffix(" px"),
                        );
                        ui.end_row();
                        ui.label("Hintergrund");
                        let mut c = c32(self.dialogs.new_col);
                        if egui::color_picker::color_edit_button_srgba(
                            ui,
                            &mut c,
                            egui::color_picker::Alpha::OnlyBlend,
                        )
                        .changed()
                        {
                            self.dialogs.new_col = col_of(c);
                        }
                        ui.end_row();
                    });
                    if ui.button("Erstellen").clicked() {
                        create = true;
                    }
                });
            if create {
                let img = image::RgbaImage::from_pixel(
                    self.dialogs.new_w,
                    self.dialogs.new_h,
                    image::Rgba(self.dialogs.new_col),
                );
                self.add_doc(img, Some("Neues Bild".into()));
                open = false;
            }
            self.dialogs.new_image = open;
        }
        if self.dialogs.canvas {
            let mut open = true;
            let mut apply = false;
            egui::Window::new("Leinwandgröße")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    egui::Grid::new("canvas").num_columns(2).show(ui, |ui| {
                        ui.label("Breite");
                        ui.add(
                            egui::DragValue::new(&mut self.dialogs.canvas_w)
                                .range(1..=16000)
                                .suffix(" px"),
                        );
                        ui.end_row();
                        ui.label("Höhe");
                        ui.add(
                            egui::DragValue::new(&mut self.dialogs.canvas_h)
                                .range(1..=16000)
                                .suffix(" px"),
                        );
                        ui.end_row();
                        ui.label("Füllfarbe");
                        let mut c = c32(self.dialogs.canvas_col);
                        if egui::color_picker::color_edit_button_srgba(
                            ui,
                            &mut c,
                            egui::color_picker::Alpha::OnlyBlend,
                        )
                        .changed()
                        {
                            self.dialogs.canvas_col = col_of(c);
                        }
                        ui.end_row();
                    });
                    ui.label(RichText::new("Das Bild bleibt mittig.").color(p.text_dim));
                    if ui.button("Anwenden").clicked() {
                        apply = true;
                    }
                });
            if apply {
                let (w, h, col) = (
                    self.dialogs.canvas_w,
                    self.dialogs.canvas_h,
                    self.dialogs.canvas_col,
                );
                if let Some(d) = self.doc_mut().filter(|d| d.kind == DocKind::Image) {
                    d.checkpoint();
                    let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba(col));
                    let dx = (w as i64 - d.w() as i64) / 2;
                    let dy = (h as i64 - d.h() as i64) / 2;
                    image::imageops::overlay(&mut out, &*d.base, dx, dy);
                    d.base = std::sync::Arc::new(out);
                    for o in d.objs.iter_mut() {
                        o.translate([dx as f32, dy as f32]);
                    }
                    d.touch_base();
                    self.clear_pixsel();
                    self.crop = (self.tool == Tool::Crop).then_some([0., 0., w as f32, h as f32]);
                }
                self.fit_pending = true;
                open = false;
            }
            self.dialogs.canvas = open;
        }
        if self.dialogs.resize {
            let mut open = true;
            let mut apply = false;
            let (dw, dh) = self.doc().map(|d| (d.w(), d.h())).unwrap_or((1, 1));
            egui::Window::new("Bildgröße ändern")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.fx.scale_by_pct, true, "Prozent");
                        ui.radio_value(&mut self.fx.scale_by_pct, false, "Pixel");
                    });
                    if self.fx.scale_by_pct {
                        ui.add(egui::Slider::new(&mut self.fx.scale_pct, 5.0..=400.0).suffix(" %"));
                        let (w, h) = effects::scaled_size(dw, dh, self.fx.scale_pct);
                        ui.label(format!("Neue Größe: {w} × {h} px"));
                    } else {
                        ui.checkbox(&mut self.fx.keep_ratio, "Seitenverhältnis beibehalten");
                        ui.horizontal(|ui| {
                            ui.label("Breite");
                            if ui
                                .add(egui::DragValue::new(&mut self.fx.scale_w).range(1..=16000))
                                .changed()
                                && self.fx.keep_ratio
                            {
                                (self.fx.scale_w, self.fx.scale_h) =
                                    effects::proportional_size(dw, dh, self.fx.scale_w);
                            }
                            ui.label("Höhe");
                            if ui
                                .add(egui::DragValue::new(&mut self.fx.scale_h).range(1..=16000))
                                .changed()
                                && self.fx.keep_ratio
                            {
                                (self.fx.scale_h, self.fx.scale_w) =
                                    effects::proportional_size(dh, dw, self.fx.scale_h);
                            }
                        });
                    }
                    if ui.button("Anwenden").clicked() {
                        apply = true;
                    }
                });
            if apply {
                let (w, h) = if self.fx.scale_by_pct {
                    effects::scaled_size(dw, dh, self.fx.scale_pct)
                } else {
                    (self.fx.scale_w, self.fx.scale_h)
                };
                if self.resize_image(w, h) {
                    open = false;
                }
            }
            self.dialogs.resize = open;
        }
        if self.dialogs.ocr.is_some() {
            let mut open = true;
            let busy = self.dialogs.ocr_busy;
            let mut copy = false;
            egui::Window::new("Text erfassen")
                .collapsible(false)
                .default_size([420.0, 300.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    if busy {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Text wird erkannt …");
                        });
                    } else if let Some(t) = &mut self.dialogs.ocr {
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(t)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(10),
                                );
                            });
                        if ui.button("⎘ Text kopieren").clicked() {
                            copy = true;
                        }
                    }
                });
            if copy {
                if let Some(t) = self.dialogs.ocr.clone() {
                    ctx.copy_text(t);
                    self.set_status("Text in die Zwischenablage kopiert");
                }
            }
            if !open {
                self.dialogs.ocr = None;
            }
        }
        if self.dialogs.settings {
            self.settings_window(ctx);
        }
    }

    pub(crate) fn resize_image(&mut self, w: u32, h: u32) -> bool {
        if !(1..=16000).contains(&w) || !(1..=16000).contains(&h) {
            self.set_status("Die Bildgröße muss je Seite zwischen 1 und 16.000 Pixeln liegen.");
            return false;
        }
        if self.doc().is_some_and(|d| d.base.dimensions() != (w, h)) {
            self.apply_image_op(|i| effects::resize(i, w, h));
        }
        true
    }

    fn settings_window(&mut self, ctx: &Context) {
        let mut open = true;
        let before_hotkey = self.settings.hotkey;
        let before_qt = self.settings.quick_theme;
        egui::Window::new("Einstellungen").collapsible(false).default_pos(ctx.screen_rect().center()-vec2(267.0,218.0)).default_size([520.0, 380.0]).open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, t) in ["Allgemein", "Aufnahme", "Ausgabe", "Bibliothek", "Datenschutz"].iter().enumerate() {
                    if ui.selectable_label(self.dialogs.settings_tab == i as u8, *t).clicked() {
                        self.dialogs.settings_tab = i as u8;
                    }
                }
            });
            ui.separator();
            let s = &mut self.settings;
            let mut changed = false;
            match self.dialogs.settings_tab {
                0 => {
                    egui::Grid::new("gen").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.label("Design");
                        egui::ComboBox::from_id_salt("theme").selected_text(s.theme.label()).show_ui(ui, |ui| {
                            for t in [UiTheme::Dark, UiTheme::Light, UiTheme::System] {
                                changed |= ui.selectable_value(&mut s.theme, t, t.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Beim Start");
                        changed |= ui.checkbox(&mut s.show_capture_on_start, "Aufnahmefenster öffnen").changed();
                        ui.end_row();
                        ui.label("Schnellstil-Design");
                        egui::ComboBox::from_id_salt("qtheme").selected_text(crate::themes::THEMES[s.quick_theme].name).show_ui(ui, |ui| {
                            for (i, t) in crate::themes::THEMES.iter().enumerate() {
                                changed |= ui.selectable_value(&mut s.quick_theme, i, t.name).changed();
                            }
                        });
                        ui.end_row();
                    });
                }
                1 => {
                    egui::Grid::new("cap").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.label("Tastenkürzel für Aufnahme");
                        egui::ComboBox::from_id_salt("hk").selected_text(s.hotkey.label()).show_ui(ui, |ui| {
                            for h in Hotkey::all() {
                                changed |= ui.selectable_value(&mut s.hotkey, *h, h.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        ui.label(if s.hotkey == Hotkey::None { RichText::new("Deaktiviert") }
                            else if self.hotkey_ok { RichText::new("✔ aktiv").color(Color32::from_rgb(0x0C, 0xBB, 0x5B)) }
                            else { RichText::new("✖ von anderem Programm belegt").color(capture_red()) });
                        ui.end_row();
                        if !self.hotkey_ok || s.hotkey == Hotkey::PrintScreen {
                            ui.label("Alternative");
                            ui.label("Im Editor mit Strg+Umschalt+C aufnehmen.");
                            ui.end_row();
                        }
                        ui.label("Auswahl");
                        changed |= ui.checkbox(&mut s.magnifier, "Vergrößerungsfenster anzeigen").changed();
                        ui.end_row();
                        ui.label("");
                        changed |= ui.checkbox(&mut s.crosshair, "Fadenkreuz anzeigen").changed();
                        ui.end_row();
                        ui.label("Video (GIF)");
                        changed |= ui.checkbox(&mut s.capture.countdown, "Countdown für Video anzeigen").changed();
                        ui.end_row();
                        ui.label("Maximale GIF-Breite");
                        changed |= ui.add(egui::DragValue::new(&mut s.gif_max_width).range(320..=3840).suffix(" px")).changed();
                        ui.end_row();
                        ui.label("Bildrate");
                        changed |= ui.add(egui::Slider::new(&mut s.capture.fps, 2..=30).suffix(" Bilder/s")).changed();
                        ui.end_row();
                    });
                }
                2 => {
                    egui::Grid::new("out").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.label("Standard-Dateiformat");
                        egui::ComboBox::from_id_salt("fmt").selected_text(s.save_format.label()).show_ui(ui, |ui| {
                            for f in SaveFormat::all() {
                                changed |= ui.selectable_value(&mut s.save_format, *f, f.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("JPEG-Qualität");
                        changed |= ui.add(egui::Slider::new(&mut s.jpeg_quality, 10..=100).suffix(" %")).changed();
                        ui.end_row();
                        ui.label("Dateiname (Vorsilbe)");
                        changed |= ui.text_edit_singleline(&mut s.file_prefix).changed();
                        ui.end_row();
                        ui.label("Ausgabeordner");
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(s.output_dir().display().to_string()).size(11.0));
                            if ui.button("Ändern …").clicked() {
                                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                    s.auto_dir = Some(d);
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();
                    });
                }
                3 => {
                    changed |= ui.checkbox(&mut s.auto_library, "Aufnahmen und Änderungen automatisch sichern").changed();
                    ui.label("Die Automatik gilt auch für offene, ungespeicherte Bilder.");
                    ui.label("Projekte enthalten Originalbilder und bearbeitbare Markierungen.");
                    ui.add_space(12.0);
                    egui::Grid::new("lib").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                        ui.label("Bibliotheksordner");
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(s.library().display().to_string()).size(11.0));
                            if ui.button("Ändern …").clicked() {
                                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                    s.library_dir = Some(d);
                                    changed = true;
                                    self.lib_dirty = true;
                                }
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        if ui.button("Ordner im Explorer öffnen").clicked() {
                            crate::util::open_folder(&s.library());
                        }
                        ui.end_row();
                    });
                }
                _ => {
                    ui.set_max_width(505.0);
                    ui.label(RichText::new("Lokale Verarbeitung").strong());
                    ui.label("Kein Konto, keine Telemetrie, keine Uploads. Die Texterkennung läuft unter Windows auf diesem Gerät.");
                    ui.add_space(5.0);
                    changed |= ui.checkbox(&mut s.auto_library, "Bilder und Änderungen automatisch in der Bibliothek sichern").changed();
                    ui.small("Gilt auch für ungespeicherte Bilder im Editor. Bereits gespeicherte Dateien bleiben beim Ausschalten erhalten.");
                    let mut copy = s.capture.clipboard || s.capture.share == ShareTo::Clipboard;
                    if ui.checkbox(&mut copy, "Bilder nach der Aufnahme in die Zwischenablage kopieren").changed() {
                        if !copy && s.capture.share == ShareTo::Clipboard {s.capture.share=ShareTo::None;}
                        s.capture.clipboard = copy;
                        changed = true;
                    }
                    ui.small("Voreinstellungen haben eigene Ausgabeziele. Windows kann Inhalte der Zwischenablage speichern oder synchronisieren.");
                    ui.add_space(6.0);
                    ui.label(RichText::new("Vertrauliche Inhalte").strong());
                    ui.label("Projekte enthalten auch verdeckte Bildbereiche. Schwärze sensible Stellen deckend und gib nur das geprüfte PNG weiter.");
                    ui.label("Löschen in der Bibliothek per Rechtsklick. Die Deinstallation lässt deine Daten bestehen.");
                    ui.horizontal(|ui| {
                        if ui.button("Einstellungen im Explorer").clicked() {crate::util::open_folder(&config_dir());}
                        if ui.button("Bibliotheksordner").clicked() {
                            crate::util::open_folder(&s.library());
                        }
                    });
                }
            }
            if changed {
                self.settings_dirty = true;
            }
        });
        if self.settings.hotkey != before_hotkey {
            if let Some(tx) = &self.hk_tx {
                let _ = tx.send(self.settings.hotkey);
            }
        }
        // the quick-style theme changes every tool's starting style
        if self.settings.quick_theme != before_qt {
            self.reset_styles_for_theme();
        }
        self.dialogs.settings = open;
    }

    pub fn reset_styles_for_theme(&mut self) {
        for t in Tool::main_tools().iter().chain(Tool::more_tools()) {
            self.styles.insert(
                *t,
                crate::themes::default_style(self.settings.quick_theme, *t),
            );
        }
    }
}
