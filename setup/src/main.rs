//! ScreenCraft Setup: installs ScreenCraft into C:\Program Files (asks for administrator rights),
//! creates shortcuts and the "Apps & Features" entry; the same program uninstalls it again.
//!
//! Switches:  /S  silent install or uninstall,  /D=<folder>  target folder,
//!            /NODESKTOP  no desktop shortcut,  /NOSTARTMENU  no start menu entry.
#![windows_subsystem = "windows"]

#[path = "../../src/icon_px.rs"]
mod icon_px;
mod sys;

use egui::{vec2, Color32, RichText};
use std::path::PathBuf;
use std::sync::Arc;
use sys::*;

#[derive(PartialEq, Clone)]
enum Page {
    Welcome,
    Options,
    Working,
    Done(Option<PathBuf>),
    Failed(String),
    UninstallAsk,
    UninstallDone(Option<String>),
}

struct Setup {
    page: Page,
    payload: Option<Payload>,
    opts: Options,
    launch: bool,
    progress: f32,
    step: String,
    uninstall_dir: PathBuf,
    work_frames: u32,
    icon: Option<egui::TextureHandle>,
    update: bool,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |s: &str| args.iter().any(|a| a.eq_ignore_ascii_case(s));
    let silent = has("/S") || has("/SILENT") || has("/VERYSILENT") || has("/quiet");
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    let uninstall = has("--uninstall") || exe_name == "deinstallieren";
    let d_arg = args
        .iter()
        .find(|a| a.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("/D=")))
        .map(|a| PathBuf::from(a[3..].trim_matches('"')));

    if !is_admin() {
        if !silent {
            message("ScreenCraft Setup", "Für die Installation werden Administratorrechte benötigt.\nBitte das Setup mit „Als Administrator ausführen“ starten.", true);
        }
        std::process::exit(5);
    }

    if uninstall {
        let Some(dir) = installed_dir() else {
            if !silent {
                message(
                    "ScreenCraft deinstallieren",
                    "Keine registrierte Installation gefunden.",
                    true,
                );
            }
            std::process::exit(1);
        };
        if silent {
            let code = if uninstall_now(&dir).is_ok() { 0 } else { 1 };
            std::process::exit(code);
        }
        run_gui(Setup::new(None, Page::UninstallAsk, dir));
        return;
    }

    let payload = match Payload::read() {
        Ok(p) => p,
        Err(e) => {
            if !silent {
                message("ScreenCraft Setup", &e, true);
            }
            std::process::exit(2);
        }
    };
    if silent {
        let o = Options {
            dir: d_arg.unwrap_or_else(default_dir),
            desktop: !has("/NODESKTOP"),
            start_menu: !has("/NOSTARTMENU"),
        };
        let code = match install(&payload, &o, &mut |_, _| {}) {
            Ok(_) => 0,
            Err(_) => 1,
        };
        std::process::exit(code);
    }
    let mut s = Setup::new(Some(payload), Page::Welcome, PathBuf::new());
    if let Some(d) = d_arg {
        s.opts.dir = d;
    }
    run_gui(s);
}

fn uninstall_now(dir: &std::path::Path) -> Result<(), String> {
    uninstall(dir)
}

fn run_gui(s: Setup) {
    let icon = egui::IconData {
        rgba: icon_px::app_icon_rgba(64),
        width: 64,
        height: 64,
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(if s.payload.is_some() {
                "ScreenCraft Setup"
            } else {
                "ScreenCraft deinstallieren"
            })
            .with_inner_size([660.0, 430.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(Arc::new(icon)),
        centered: true,
        ..Default::default()
    };
    let _ = eframe::run_native(
        "ScreenCraft Setup",
        opts,
        Box::new(move |cc| {
            setup_look(&cc.egui_ctx);
            Ok(Box::new(s))
        }),
    );
}

fn setup_look(ctx: &egui::Context) {
    let windir = windows_dir();
    let mut fonts = egui::FontDefinitions::default();
    for (name, file) in [("segoe", "segoeui.ttf"), ("segoe_sym", "seguisym.ttf")] {
        if let Ok(b) = std::fs::read(windir.join("Fonts").join(file)) {
            fonts
                .font_data
                .insert(name.into(), Arc::new(egui::FontData::from_owned(b)));
            let list = fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap();
            if name == "segoe" {
                list.insert(0, name.into());
            } else {
                list.push(name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(0x2F, 0x33, 0x34);
    v.window_fill = v.panel_fill;
    v.extreme_bg_color = Color32::from_rgb(0x1A, 0x1C, 0x1D);
    v.selection.bg_fill = Color32::from_rgb(0x06, 0x99, 0xEF);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x3C, 0x42, 0x43);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x55, 0x5C, 0x5E);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        s.spacing.button_padding = vec2(14.0, 6.0);
    });
}

impl Setup {
    fn new(payload: Option<Payload>, page: Page, uninstall_dir: PathBuf) -> Setup {
        let update = installed_dir().is_some();
        Setup {
            page,
            payload,
            opts: Options {
                dir: default_dir(),
                desktop: true,
                start_menu: true,
            },
            launch: false,
            progress: 0.0,
            step: String::new(),
            uninstall_dir,
            work_frames: 0,
            icon: None,
            update,
        }
    }

    fn banner(&mut self, ui: &mut egui::Ui) {
        let tex = self.icon.get_or_insert_with(|| {
            let px = icon_px::app_icon_rgba(128);
            ui.ctx().load_texture(
                "icon",
                egui::ColorImage::from_rgba_unmultiplied([128, 128], &px),
                egui::TextureOptions::LINEAR,
            )
        });
        let r = ui.max_rect();
        let painter = ui.painter();
        // gradient banner
        let steps = 40;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let c = Color32::from_rgb(
                (0x06 as f32 * (1.0 - t) + 0x63 as f32 * t) as u8,
                (0x99 as f32 * (1.0 - t) + 0x22 as f32 * t) as u8,
                (0xEF as f32 * (1.0 - t) + 0x89 as f32 * t) as u8,
            );
            let y0 = r.top() + r.height() * t;
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(r.left(), y0),
                    egui::pos2(r.right(), y0 + r.height() / steps as f32 + 1.0),
                ),
                0.0,
                c,
            );
        }
        let ir = egui::Rect::from_center_size(
            egui::pos2(r.center().x, r.top() + 110.0),
            vec2(96.0, 96.0),
        );
        painter.image(
            tex.id(),
            ir,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.text(
            egui::pos2(r.center().x, r.top() + 186.0),
            egui::Align2::CENTER_CENTER,
            "ScreenCraft",
            egui::FontId::proportional(24.0),
            Color32::WHITE,
        );
        painter.text(
            egui::pos2(r.center().x, r.top() + 212.0),
            egui::Align2::CENTER_CENTER,
            format!("Version {}", VERSION),
            egui::FontId::proportional(13.0),
            Color32::from_white_alpha(210),
        );
        painter.text(
            egui::pos2(r.center().x, r.bottom() - 26.0),
            egui::Align2::CENTER_CENTER,
            "Freeware · ohne Konto",
            egui::FontId::proportional(12.0),
            Color32::from_white_alpha(200),
        );
    }
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("banner")
            .exact_width(200.0)
            .resizable(false)
            .frame(egui::Frame::new())
            .show(ctx, |ui| self.banner(ui));
        let mut next: Option<Page> = None;
        let mut close = false;
        egui::TopBottomPanel::bottom("buttons")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x21, 0x24, 0x25))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let primary = |ui: &mut egui::Ui, t: &str| {
                        ui.add(
                            egui::Button::new(RichText::new(t).color(Color32::WHITE))
                                .fill(Color32::from_rgb(0x06, 0x99, 0xEF))
                                .min_size(vec2(110.0, 30.0)),
                        )
                    };
                    match &self.page {
                        Page::Welcome => {
                            if ui
                                .add(egui::Button::new("Abbrechen").min_size(vec2(100.0, 30.0)))
                                .clicked()
                            {
                                close = true;
                            }
                            if primary(ui, "Weiter  ›").clicked() {
                                next = Some(Page::Options);
                            }
                        }
                        Page::Options => {
                            if ui
                                .add(egui::Button::new("Abbrechen").min_size(vec2(100.0, 30.0)))
                                .clicked()
                            {
                                close = true;
                            }
                            if primary(
                                ui,
                                if self.update {
                                    "Aktualisieren"
                                } else {
                                    "Installieren"
                                },
                            )
                            .clicked()
                            {
                                next = Some(Page::Working);
                            }
                            if ui
                                .add(egui::Button::new("‹  Zurück").min_size(vec2(100.0, 30.0)))
                                .clicked()
                            {
                                next = Some(Page::Welcome);
                            }
                        }
                        Page::Working => {
                            ui.add_enabled(
                                false,
                                egui::Button::new("Bitte warten …").min_size(vec2(110.0, 30.0)),
                            );
                        }
                        Page::Done(_) => {
                            if primary(ui, "Fertigstellen").clicked() {
                                if self.launch {
                                    launch_app(&self.opts.dir);
                                }
                                close = true;
                            }
                        }
                        Page::Failed(_) => {
                            if ui
                                .add(egui::Button::new("Schließen").min_size(vec2(100.0, 30.0)))
                                .clicked()
                            {
                                close = true;
                            }
                            if primary(ui, "Erneut versuchen").clicked() {
                                next = Some(Page::Working);
                            }
                            if ui.button("‹ Zurück").clicked() {
                                if self.update {
                                    self.opts.dir = default_dir();
                                }
                                next = Some(Page::Options);
                            }
                        }
                        Page::UninstallAsk => {
                            if ui
                                .add(egui::Button::new("Abbrechen").min_size(vec2(100.0, 30.0)))
                                .clicked()
                            {
                                close = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Deinstallieren").color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(0xE8, 0x3D, 0x30))
                                    .min_size(vec2(120.0, 30.0)),
                                )
                                .clicked()
                            {
                                next = Some(Page::UninstallDone(
                                    uninstall_now(&self.uninstall_dir).err(),
                                ));
                            }
                        }
                        Page::UninstallDone(_) => {
                            if primary(ui, "Schließen").clicked() {
                                close = true;
                            }
                        }
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0x2F, 0x33, 0x34)).inner_margin(egui::Margin::same(24))).show(ctx, |ui| {
            let dim = Color32::from_rgb(0xA3, 0xA9, 0xAA);
            match self.page.clone() {
                Page::Welcome => {
                    ui.label(RichText::new(if self.update { "ScreenCraft aktualisieren" } else { "Willkommen beim Setup von ScreenCraft" }).size(22.0).strong());
                    ui.add_space(12.0);
                    ui.label("Erstellen Sie Bildschirmfotos und animierte GIFs ohne Ton. Im Editor markieren Sie wichtige Stellen mit Pfeilen, Texten und weiteren Werkzeugen.");
                    ui.add_space(10.0);
                    ui.label(RichText::new("Kostenlos und ohne Konto, Werbung oder Testphase").color(Color32::from_rgb(0x4D, 0xDC, 0x8B)));
                    ui.add_space(10.0);
                    ui.label("ScreenCraft verarbeitet Aufnahmen lokal und speichert Einstellungen pro Windows-Benutzer in %LOCALAPPDATA%\\ScreenCraft.");
                    ui.add_space(14.0);
                    if self.update {
                        ui.label(RichText::new("Schließen Sie ScreenCraft vor dem Aktualisieren. Ihre Aufnahmen bleiben erhalten.").color(dim));
                    } else {
                        ui.label(RichText::new("Klicken Sie auf „Weiter“, um fortzufahren.").color(dim));
                    }
                }
                Page::Options => {
                    ui.label(RichText::new("Installationsort und Optionen").size(22.0).strong());
                    ui.add_space(12.0);
                    ui.label(if self.update { "Vorhandener Installationsordner" } else { "Leerer Installationsordner für alle Benutzer" });
                    ui.add_enabled_ui(!self.update, |ui| ui.horizontal(|ui| {
                        let mut s = self.opts.dir.display().to_string();
                        if ui.add(egui::TextEdit::singleline(&mut s).desired_width(255.0)).changed() {
                            self.opts.dir = PathBuf::from(s);
                        }
                        if ui.button("Durchsuchen …").clicked() {
                            if let Some(d) = rfd::FileDialog::new().set_directory(program_files()).pick_folder() {
                                self.opts.dir = if d.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("ScreenCraft")).unwrap_or(false) { d } else { d.join("ScreenCraft") };
                            }
                        }
                    }));
                    ui.label(RichText::new("Wählen Sie einen Ordner, den nur Administratoren ändern dürfen.").color(dim));
                    ui.label(RichText::new(format!("Benötigter Speicherplatz: ca. {} MB", self.payload.as_ref().map(|p| p.own.len() / (1024 * 1024) + 1).unwrap_or(20))).color(dim).size(12.0));
                    ui.add_space(14.0);
                    ui.checkbox(&mut self.opts.start_menu, "Eintrag im Startmenü (für alle Benutzer)");
                    ui.checkbox(&mut self.opts.desktop, "Verknüpfung auf dem Desktop (für alle Benutzer)");
                    ui.checkbox(&mut self.launch, "ScreenCraft nach der Installation starten");
                }
                Page::Working => {
                    ui.label(RichText::new("ScreenCraft wird installiert …").size(22.0).strong());
                    ui.add_space(16.0);
                    ui.add(egui::ProgressBar::new(self.progress).show_percentage().desired_width(380.0));
                    ui.label(RichText::new(&self.step).color(dim));
                    // install after the page has been drawn once
                    self.work_frames += 1;
                    if self.work_frames == 3 {
                        let res = {
                            let p = self.payload.as_ref().unwrap();
                            let mut prog = (0.0f32, String::new());
                            let r = install(p, &self.opts, &mut |f, s| prog = (f, s.to_string()));
                            self.progress = prog.0;
                            self.step = prog.1;
                            r
                        };
                        next = Some(match res {
                            Ok(backup) => Page::Done(backup),
                            Err(e) => Page::Failed(e),
                        });
                    }
                    ctx.request_repaint();
                }
                Page::Done(backup) => {
                    ui.label(RichText::new("Installation abgeschlossen").size(22.0).strong());
                    ui.add_space(12.0);
                    ui.label(format!("ScreenCraft wurde in {} installiert.", self.opts.dir.display()));
                    if let Some(dir) = backup {
                        ui.add_space(8.0);
                        ui.label(format!("Gesicherte Dateien der vorherigen Installation finden Sie in {}.", dir.display()));
                    }
                    ui.add_space(8.0);
                    ui.label("Starten Sie eine Aufnahme mit der Druck-Taste oder über den roten Knopf „Aufnahme“.");
                    ui.add_space(8.0);
                    ui.label(RichText::new("Entfernen: Windows-Einstellungen › Apps › ScreenCraft").color(dim));
                    ui.add_space(12.0);
                    ui.checkbox(&mut self.launch, "ScreenCraft jetzt starten");
                }
                Page::Failed(e) => {
                    ui.label(RichText::new("Installation fehlgeschlagen").size(22.0).strong().color(Color32::from_rgb(0xE8, 0x3D, 0x30)));
                    ui.add_space(12.0);
                    ui.label(e);
                    ui.add_space(8.0);
                    ui.label(RichText::new("Schließen Sie ScreenCraft, falls es noch läuft. Mit „Zurück“ können Sie die Optionen ändern.").color(dim));
                }
                Page::UninstallAsk => {
                    ui.label(RichText::new("ScreenCraft deinstallieren").size(22.0).strong());
                    ui.add_space(12.0);
                    ui.label(format!("ScreenCraft wird aus {} entfernt, ebenso die Verknüpfungen und der Eintrag unter „Apps“.", self.uninstall_dir.display()));
                    ui.add_space(8.0);
                    ui.label(RichText::new("Ihre Aufnahmen und Ihre Einstellungen in %LOCALAPPDATA%\\ScreenCraft bleiben erhalten.").color(dim));
                }
                Page::UninstallDone(err) => {
                    ui.label(RichText::new(if err.is_some() { "Entfernen fehlgeschlagen" } else { "ScreenCraft wurde entfernt" }).size(22.0).strong());
                    ui.add_space(12.0);
                    match err {
                        None => ui.label("Windows entfernt die letzte Setup-Datei beim nächsten Neustart."),
                        Some(e) => ui.label(e),
                    };
                }
            }
        });
        if let Some(p) = next {
            if p == Page::Working {
                self.work_frames = 0;
                self.progress = 0.0;
                self.step = "Vorbereitung …".into();
            }
            self.page = p;
        }
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
