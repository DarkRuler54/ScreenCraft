//! Capture window, the full-screen selection overlay, scrolling capture and the GIF
//! recording bar.

use crate::app::*;
use crate::capture::{self, Grab, ScreenRect};
use crate::doc::*;
use crate::settings::*;
use crate::style::pal;
use crate::util;
use egui::{pos2, vec2, Color32, Context, Rect, RichText, Sense, Stroke};
use image::RgbaImage;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

enum OverlayAction {
    None,
    Cancel,
    Image([i32; 4]),
    Freehand(Vec<P>),
    Video([i32; 4]),
    Scroll([i32; 4]),
    Ocr([i32; 4]),
}

fn recording_bar(r: ScreenRect, mon: ScreenRect, ppp: f32) -> Rect {
    let left = mon.x as f32 / ppp;
    let top = mon.y as f32 / ppp;
    let width = (mon.w as f32 / ppp).clamp(1.0, 480.0);
    let right = left + mon.w as f32 / ppp;
    let bottom = top + mon.h as f32 / ppp;
    let center = (r.x as f32 + r.w as f32 / 2.0) / ppp;
    let above = r.y as f32 / ppp - 58.0;
    let below = (r.y + r.h) as f32 / ppp + 8.0;
    let x = (center - width / 2.0).min(right - width).max(left);
    let y = if above >= top { above } else { below };
    Rect::from_min_size(pos2(x, y.min(bottom - 60.0).max(top)), vec2(width, 48.0))
}

impl App {
    pub fn capture_window(&mut self, ctx: &Context) {
        if !self.capture_open {
            return;
        }
        let p = pal(self.dark);
        let mut open = true;
        let mut go: Option<CaptureOpts> = None;
        egui::Window::new("ScreenCraft Aufnahme")
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.screen_rect().center() - vec2(350.0, 170.0))
            .open(&mut open)
            .show(ctx, |ui| {
                let o = &mut self.settings.capture;
                let before = o.clone();
                ui.horizontal(|ui| {
                    // presets
                    ui.vertical(|ui| {
                        ui.set_width(225.0);
                        ui.label(RichText::new("Voreinstellungen").strong());
                        egui::ScrollArea::vertical().min_scrolled_height(200.0).max_height(214.0).id_salt("presets").show(ui, |ui| {
                            let mut remove = None;
                            for (i, pr) in self.settings.presets.iter().enumerate() {
                                let r = ui.add_sized([214.0, 26.0], egui::Button::new(RichText::new(&pr.name).size(12.5)).wrap());
                                if r.clicked() {
                                    go = Some(pr.opts.clone());
                                }
                                r.context_menu(|ui| {
                                    if ui.button("Entfernen").clicked() {
                                        remove = Some(i);
                                        ui.close_menu();
                                    }
                                });
                            }
                            if let Some(i) = remove {
                                self.settings.presets.remove(i);
                                self.settings_dirty = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.dialogs.preset_name).hint_text("Name …").desired_width(120.0));
                            if ui.button("+ Speichern").on_hover_text("Aktuelle Einstellungen als Voreinstellung speichern").clicked() {
                                let name = if self.dialogs.preset_name.trim().is_empty() { format!("Voreinstellung {}", self.settings.presets.len() + 1) } else { self.dialogs.preset_name.trim().to_string() };
                                self.settings.presets.push(Preset { name, opts: self.settings.capture.clone() });
                                self.dialogs.preset_name.clear();
                                self.settings_dirty = true;
                            }
                        });
                    });
                    ui.separator();
                    let o = &mut self.settings.capture;
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        ui.horizontal(|ui| {
                            for m in [CapMode::AllInOne, CapMode::Image, CapMode::Video] {
                                if ui.selectable_label(o.mode == m, RichText::new(m.label()).size(14.0)).clicked() {
                                    o.mode = m;
                                    if !SelMode::for_mode(m).contains(&o.selection) {
                                        o.selection = SelMode::Region;
                                    }
                                }
                            }
                        });
                        ui.add_space(6.0);
                        egui::Grid::new("capopts").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Auswahl");
                            egui::ComboBox::from_id_salt("sel").selected_text(o.selection.label()).width(160.0).show_ui(ui, |ui| {
                                for s in SelMode::for_mode(o.mode) {
                                    ui.selectable_value(&mut o.selection, *s, s.label());
                                }
                            });
                            ui.end_row();
                            if o.mode != CapMode::Video && o.selection != SelMode::Ocr {
                                ui.label("Bildausgabe");
                                egui::ComboBox::from_id_salt("share").selected_text(o.share.label()).width(160.0).show_ui(ui, |ui| {
                                    for s in [ShareTo::None, ShareTo::Clipboard, ShareTo::File] {
                                        ui.selectable_value(&mut o.share, s, s.label());
                                    }
                                });
                                ui.end_row();
                            }
                        });
                        ui.add_space(4.0);
                        if o.mode != CapMode::Video && o.selection != SelMode::Ocr {
                            ui.checkbox(&mut o.preview, "Bild im Editor anzeigen");
                            if o.share != ShareTo::Clipboard {
                                ui.checkbox(&mut o.clipboard, "In die Zwischenablage kopieren");
                            }
                        }
                        ui.checkbox(&mut o.cursor, "Mauszeiger aufnehmen");
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut o.delay_on, "Verzögerung");
                            ui.add_enabled(o.delay_on, egui::DragValue::new(&mut o.delay).range(1..=60).suffix(" s"));
                        });
                        if o.mode == CapMode::Video {
                            ui.horizontal(|ui| {
                                ui.label("Bildrate");
                                ui.add(egui::Slider::new(&mut o.fps, 2..=30).suffix(" /s"));
                            });
                            ui.checkbox(&mut o.countdown, "Countdown anzeigen");
                            ui.label(RichText::new("Animiertes GIF ohne Ton. Automatischer Stopp bei 512 MiB oder 3.000 Einzelbildern.").size(11.5).color(p.text_dim));
                        }
                        let note = if o.selection == SelMode::Ocr {
                            "Texterkennung auf diesem Gerät. Nur der erkannte Text wird angezeigt."
                        } else if o.mode != CapMode::Video && !o.preview && (o.share != ShareTo::None || o.clipboard) {
                            "Bilder gehen nur an die gewählte Ausgabe. Bei einem Fehler öffnet sich der Editor."
                        } else if self.settings.auto_library {
                            "Bibliothek aktiv. Bilder und GIFs werden automatisch gespeichert."
                        } else if o.mode != CapMode::Video && o.share == ShareTo::File {
                            "Bilder werden im Ausgabeordner gespeichert. Die Bibliothek ist aus."
                        } else if o.mode != CapMode::Video && (o.share == ShareTo::Clipboard || o.clipboard) {
                            "Bilder gelangen in die Windows-Zwischenablage. Die Bibliothek ist aus."
                        } else {
                            "Keine automatische Speicherung. Aufnahmen bleiben bis zum Speichern im Editor."
                        };
                        ui.add_space(5.0);
                        ui.label(RichText::new(note).size(12.0).color(p.text_dim));
                    });
                    ui.separator();
                    ui.vertical_centered(|ui| {
                        ui.set_width(120.0);
                        ui.add_space(40.0);
                        let (r, resp) = ui.allocate_exact_size(vec2(84.0, 84.0), Sense::click());
                        let col = if resp.hovered() { Color32::from_rgb(0xF0, 0x55, 0x48) } else { capture_red() };
                        ui.painter().circle_filled(r.center(), 40.0, col);
                        ui.painter().circle_stroke(r.center(), 40.0, Stroke::new(3.0_f32, Color32::from_white_alpha(60)));
                        if resp.on_hover_text("Aufnahme starten").clicked() {
                            go = Some(self.settings.capture.clone());
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new("Aufnahme").strong());
                        ui.label(RichText::new(self.settings.hotkey.label()).color(p.text_dim).size(12.0));
                    });
                });
                if self.settings.capture != before {
                    self.settings_dirty = true;
                }
            });
        self.capture_open = open;
        if let Some(o) = go {
            self.capture_open = false;
            self.start_capture(ctx, o);
        }
    }

    pub fn start_capture(&mut self, ctx: &Context, opts: CaptureOpts) {
        if self.shot.is_some() || self.cap_busy || self.overlay.is_some() || self.rec.is_some() {
            return;
        }
        self.capture_open = false;
        self.focus_after_capture = false;
        match opts.selection {
            SelMode::Clipboard => {
                match App::clipboard_image() {
                    Some(img) => self.finish_image(img, &opts),
                    None => self.set_status("Die Zwischenablage enthält kein Bild"),
                }
                return;
            }
            SelMode::File => {
                if let Some(f) = rfd::FileDialog::new()
                    .add_filter(
                        "Bilder",
                        &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"],
                    )
                    .pick_file()
                {
                    match image::open(&f) {
                        Ok(img) => self.finish_image(img.to_rgba8(), &opts),
                        Err(e) => {
                            self.set_status(format!("Datei konnte nicht geöffnet werden: {}", e))
                        }
                    }
                }
                return;
            }
            _ => {}
        }
        self.cap_busy = true;
        let mut delay = if opts.delay_on { opts.delay } else { 0 };
        if opts.selection == SelMode::Menu && delay == 0 {
            delay = 3; // time to open the menu
        }
        let hwnd = self.hwnd;
        let tx = self.tx.clone();
        let wake = ctx.clone();
        capture::hide_window(hwnd);
        if delay > 0 {
            self.set_status(format!("Aufnahme in {} Sekunden …", delay));
        }
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(280) + Duration::from_secs(delay as u64));
            let all = opts.selection == SelMode::AllScreens;
            let g = capture::grab_screen(all, opts.cursor);
            if tx.send(Msg::Grabbed(g, opts)).is_ok() {
                capture::wake_window(hwnd);
                wake.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
    }

    pub fn on_grabbed(&mut self, ctx: &Context, g: Grab, opts: CaptureOpts) {
        self.cap_busy = false;
        if g.img.width() < 2 || g.img.height() < 2 {
            self.focus_after_capture = true;
            self.set_status(
                "Bildschirm konnte nicht aufgenommen werden. Bitte einen anderen Bereich wählen.",
            );
            return;
        }
        if matches!(opts.selection, SelMode::Fullscreen | SelMode::AllScreens) {
            if opts.mode == CapMode::Video {
                let r = g.origin;
                self.start_recording(ctx, r, &opts);
            } else {
                self.finish_image(g.img, &opts);
            }
            return;
        }
        // Respect the graphics backend's texture limit. Selection geometry,
        // the colour picker and exported pixels still use the original grab.
        let max_side = ctx.input(|i| i.max_texture_side) as u32;
        let preview = if g.img.width().max(g.img.height()) > max_side {
            util::to_color_image(&util::thumb(&g.img, max_side))
        } else {
            util::to_color_image(&g.img)
        };
        let tex = ctx.load_texture("overlay", preview, egui::TextureOptions::NEAREST);
        self.overlay = Some(Overlay {
            grab: g,
            tex,
            opts,
            start: None,
            cur: [0.0, 0.0],
            sel: None,
            lasso: Vec::new(),
            frames: 0,
            dragging: false,
        });
    }

    pub fn overlay_viewport(&mut self, ctx: &Context) {
        let Some(mut ov) = self.overlay.take() else {
            return;
        };
        let ppp = ctx
            .input(|i| i.viewport().native_pixels_per_point)
            .unwrap_or(1.0)
            .max(0.5);
        let o = ov.grab.origin;
        let vb = egui::ViewportBuilder::default()
            .with_title("ScreenCraft Auswahl")
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_position(pos2(o.x as f32 / ppp + 20.0, o.y as f32 / ppp + 20.0))
            .with_inner_size(vec2(o.w as f32 / ppp, o.h as f32 / ppp))
            .with_fullscreen(true);
        let magnifier = self.settings.magnifier;
        let crosshair = self.settings.crosshair;
        let action = ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("sc_overlay"),
            vb,
            |child, class| {
                let action = overlay_ui(child, &mut ov, magnifier, crosshair);
                if !matches!(action, OverlayAction::None) && class == egui::ViewportClass::Immediate
                {
                    // This topmost child lives until the next root frame. Hide it now,
                    // before handing focus back, without affecting the root window.
                    child.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    child.request_repaint_of(egui::ViewportId::ROOT);
                }
                action
            },
        );
        match action {
            OverlayAction::None => self.overlay = Some(ov),
            OverlayAction::Cancel => {
                self.focus_after_capture = true;
                self.set_status("Aufnahme abgebrochen");
            }
            OverlayAction::Image(r) => {
                let img = crop_px(&ov.grab.img, r);
                let opts = ov.opts.clone();
                self.finish_image(img, &opts);
            }
            OverlayAction::Freehand(pts) => {
                let img = lasso_crop(&ov.grab.img, &pts);
                let opts = ov.opts.clone();
                self.finish_image(img, &opts);
            }
            OverlayAction::Ocr(r) => {
                let img = crop_px(&ov.grab.img, r);
                self.focus_after_capture = true;
                self.run_ocr(img);
            }
            OverlayAction::Video(r) => {
                let sr = ScreenRect {
                    x: o.x + r[0],
                    y: o.y + r[1],
                    w: r[2] - r[0],
                    h: r[3] - r[1],
                };
                let opts = ov.opts.clone();
                self.start_recording(ctx, sr, &opts);
            }
            OverlayAction::Scroll(r) => {
                let sr = ScreenRect {
                    x: o.x + r[0],
                    y: o.y + r[1],
                    w: r[2] - r[0],
                    h: r[3] - r[1],
                };
                let opts = ov.opts.clone();
                self.start_scrolling(ctx, sr, opts);
            }
        }
    }

    fn start_scrolling(&mut self, ctx: &Context, r: ScreenRect, opts: CaptureOpts) {
        self.cap_busy = true;
        self.set_status(
            "Bildlaufaufnahme läuft … Zum Stoppen den Mauszeiger aus dem Bereich bewegen.",
        );
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.scroll_cancel = Some(cancel.clone());
        let hwnd = self.hwnd;
        let tx = self.tx.clone();
        let wake = ctx.clone();
        capture::hide_window(hwnd);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let img = capture::scroll_capture(r, cancel);
            if tx.send(Msg::ScrollDone(img, opts)).is_ok() {
                capture::wake_window(hwnd);
                wake.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
    }

    /// One handoff for a completed capture, never on a preview render or
    /// while a scrolling capture, selection or recording is still in progress.
    pub(crate) fn restore_after_capture(&mut self, ctx: &Context) {
        if !self.focus_after_capture
            || self.cap_busy
            || self.overlay.is_some()
            || self.rec.is_some()
        {
            return;
        }
        self.focus_after_capture = false;
        if self.shot.is_some() {
            return;
        }
        let root = egui::ViewportId::ROOT;
        ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Minimized(false));
        if !capture::activate_editor(self.hwnd) {
            ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Focus);
        }
    }

    /// What happens with a finished image capture: library, clipboard, file, editor.
    pub fn finish_image(&mut self, img: RgbaImage, opts: &CaptureOpts) {
        self.focus_after_capture = true;
        if img.width() < 2 || img.height() < 2 {
            self.set_status("Die Aufnahme ist leer");
            return;
        }
        let clipboard = opts.clipboard || opts.share == ShareTo::Clipboard;
        let copy_failed = clipboard && !self.copy_image(&img);
        let mut failed = copy_failed;
        if opts.share == ShareTo::File {
            let fmt = self.settings.save_format;
            let path = util::unique_base(&self.settings.output_dir(), &self.settings.file_prefix)
                .with_extension(fmt.ext());
            let result = if fmt == SaveFormat::Scraft {
                util::save_project(&path, &img, &[])
            } else {
                util::save_image(&img, &path, fmt, self.settings.jpeg_quality)
            };
            let mut message = match result {
                Ok(()) => format!("Gespeichert: {}", path.display()),
                Err(e) => {
                    failed = true;
                    format!("Speichern fehlgeschlagen: {e}")
                }
            };
            if copy_failed {
                message = format!("{} · {message}", self.status);
            }
            self.set_status(message);
        }
        if !failed && !opts.preview {
            // A clipboard-only or file-only preset must not generate a second
            // on-disk copy in the library, even when autosave is enabled.
            if clipboard || opts.share == ShareTo::File {
                return;
            }
            if self.settings.auto_library {
                let lib = self.settings.library();
                let base = util::unique_base(&lib, &self.settings.file_prefix);
                match util::save_library_image(&base, &img, &[]) {
                    Ok(_) => {
                        self.lib_dirty = true;
                        self.set_status("Aufnahme in der Bibliothek gespeichert");
                        return;
                    }
                    Err(e) => self.set_status(format!("Bibliothek nicht verfügbar: {}", e)),
                }
            }
        }
        // Keep the result accessible even when there was no usable output.
        self.add_doc(img, None);
        self.page = Page::Editor;
    }

    // ------------------------------------------------------------------ GIF recording

    fn start_recording(&mut self, ctx: &Context, r: ScreenRect, opts: &CaptureOpts) {
        if r.w < 8 || r.h < 8 {
            self.focus_after_capture = true;
            self.set_status("Bereich zu klein für eine Videoaufnahme");
            return;
        }
        let (restore, maximized) = ctx.input(|i| {
            let vp = i.viewport();
            let restore = vp
                .outer_rect
                .zip(vp.inner_rect)
                .map(|(outer, inner)| Rect::from_min_size(outer.min, inner.size()));
            (restore, vp.maximized.unwrap_or(false))
        });
        let path = self
            .settings
            .auto_library
            .then(|| util::unique_base(&self.settings.library(), "Video").with_extension("gif"));
        self.rec = Some(RecUi {
            rec: None,
            countdown_until: if opts.countdown {
                Some(Instant::now() + Duration::from_secs(3))
            } else {
                Some(Instant::now())
            },
            rect: r,
            fps: opts.fps.clamp(2, 30),
            path,
            cursor: opts.cursor,
            restore,
            maximized,
            finishing: false,
        });
        // the main window becomes a small recording bar that is left out of the recording
        let mon = capture::monitor_at(r.x + r.w / 2, r.y + r.h / 2);
        let bar = recording_bar(r, mon, ctx.pixels_per_point());
        if maximized {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(1.0, 1.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(bar.size()));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(bar.min));
        capture::exclude_from_capture(self.hwnd, true);
    }

    fn end_recording_window(&mut self, ctx: &Context) {
        let Some(ru) = &self.rec else { return };
        self.focus_after_capture = true;
        ctx.request_repaint_of(egui::ViewportId::ROOT);
        capture::exclude_from_capture(self.hwnd, false);
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(900.0, 560.0)));
        if let Some(r) = ru.restore {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(r.min));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(r.size()));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1280.0, 800.0)));
        }
        if ru.maximized {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
    }

    pub fn recording_ui(&mut self, ctx: &Context) {
        ctx.request_repaint_after(Duration::from_millis(100));
        let p = pal(self.dark);
        let close = ctx.input(|i| i.viewport().close_requested());
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let mut stop = false;
        let mut cancel = false;
        let mut toggle_pause = false;
        // countdown, then start
        {
            let ru = self.rec.as_mut().unwrap();
            if close && !ru.finishing {
                if ru.rec.is_some() {
                    stop = true;
                } else {
                    cancel = true;
                }
            } else if ru.rec.is_none() && !ru.finishing {
                if let Some(t) = ru.countdown_until {
                    if Instant::now() >= t {
                        ru.rec = Some(capture::start_gif(
                            ru.rect,
                            ru.fps,
                            ru.path.clone(),
                            ru.cursor,
                            self.settings.gif_max_width,
                        ));
                        ru.countdown_until = None;
                    }
                }
            }
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x21, 0x24, 0x25))
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ctx, |ui| {
                let ru = self.rec.as_ref().unwrap();
                ui.horizontal_centered(|ui| {
                    if let Some(t) = ru.countdown_until {
                        let left = t
                            .saturating_duration_since(Instant::now())
                            .as_secs_f32()
                            .ceil() as u32;
                        ui.label(
                            RichText::new(format!("Aufnahme beginnt in {} …", left.max(1)))
                                .color(Color32::WHITE)
                                .size(15.0),
                        );
                        if ui.button("Abbrechen").clicked() {
                            cancel = true;
                        }
                        return;
                    }
                    if ru.finishing {
                        ui.spinner();
                        ui.label(RichText::new("Aufnahme wird beendet …").color(Color32::WHITE));
                        return;
                    }
                    if let Some(rec) = &ru.rec {
                        let paused = rec.paused();
                        let blink = (ctx.input(|i| i.time) * 2.0) as i64 % 2 == 0;
                        let dot = if paused {
                            Color32::from_rgb(0xFF, 0xC8, 0x2E)
                        } else if blink {
                            capture_red()
                        } else {
                            capture_red().gamma_multiply(0.4)
                        };
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 6.0, dot);
                        let e = rec.elapsed().as_secs();
                        ui.label(
                            RichText::new(format!("{:02}:{:02}", e / 60, e % 60))
                                .color(Color32::WHITE)
                                .size(16.0)
                                .monospace(),
                        );
                        let frames = rec.frames.load(Ordering::Relaxed);
                        if ui.available_width() >= 310.0 {
                            ui.label(
                                RichText::new(format!("{} / {} Bilder", frames, rec.limit))
                                    .color(p.text_dim)
                                    .size(11.0),
                            )
                            .on_hover_text(
                                "Bei Erreichen des Limits endet die Aufnahme automatisch.",
                            );
                        }
                        stop |= frames >= rec.limit;
                        ui.separator();
                        if ui
                            .button(if paused {
                                "▶ Fortsetzen"
                            } else {
                                "⏸ Pause"
                            })
                            .clicked()
                        {
                            toggle_pause = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("⏹ Stopp").color(Color32::WHITE))
                                    .fill(capture_red()),
                            )
                            .clicked()
                        {
                            stop = true;
                        }
                        if ui.button("✖").on_hover_text("Aufnahme verwerfen").clicked() {
                            cancel = true;
                        }
                    }
                });
            });
        let ru = self.rec.as_mut().unwrap();
        if cancel && !ru.finishing {
            // Drop the reply too. A source error could already have queued a
            // recovered clip in the same frame the user clicked Discard.
            if let Some(rec) = &ru.rec {
                rec.finish(true);
            }
            self.end_recording_window(ctx);
            self.rec = None;
            self.set_status("Videoaufnahme verworfen");
            return;
        }
        let Some(rec) = &mut ru.rec else { return };
        if stop && !ru.finishing {
            rec.finish(false);
            ru.finishing = true;
        } else if toggle_pause && !ru.finishing {
            rec.toggle_pause();
        }
        // Poll while recording too, so errors cannot leave an idle recording bar.
        let result = match rec.done.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("Aufnahme unerwartet beendet".into())
            }
        };
        self.end_recording_window(ctx);
        self.rec = None;
        match result {
            Ok(Some(recording)) => {
                let saved = recording.path.is_some();
                self.lib_dirty |= saved;
                self.open_recording(recording.frames, recording.path);
                if let Some(warning) = recording.warning {
                    self.set_status(warning);
                } else if saved {
                    self.set_status("GIF in der Bibliothek gespeichert");
                } else {
                    self.set_status("GIF im Editor geöffnet. Zum Speichern Strg+S drücken.");
                }
            }
            Ok(None) => self.set_status("Videoaufnahme verworfen"),
            Err(e) => self.set_status(format!("Videoaufnahme fehlgeschlagen: {}", e)),
        }
    }
}

fn crop_px(img: &RgbaImage, r: [i32; 4]) -> RgbaImage {
    let x0 = r[0].clamp(0, img.width() as i32 - 1) as u32;
    let y0 = r[1].clamp(0, img.height() as i32 - 1) as u32;
    let x1 = r[2].clamp(x0 as i32 + 1, img.width() as i32) as u32;
    let y1 = r[3].clamp(y0 as i32 + 1, img.height() as i32) as u32;
    image::imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image()
}

fn lasso_crop(img: &RgbaImage, pts: &[P]) -> RgbaImage {
    let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for q in pts {
        bb[0] = bb[0].min(q[0]);
        bb[1] = bb[1].min(q[1]);
        bb[2] = bb[2].max(q[0]);
        bb[3] = bb[3].max(q[1]);
    }
    let r = [
        bb[0].floor() as i32,
        bb[1].floor() as i32,
        bb[2].ceil() as i32,
        bb[3].ceil() as i32,
    ];
    let mut out = crop_px(img, r);
    let (ox, oy) = (r[0].max(0) as f32, r[1].max(0) as f32);
    let mut mask = tiny_skia::Mask::new(out.width(), out.height()).unwrap();
    let mut pb = tiny_skia::PathBuilder::new();
    for (i, q) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(q[0] - ox, q[1] - oy)
        } else {
            pb.line_to(q[0] - ox, q[1] - oy)
        }
    }
    pb.close();
    let Some(path) = pb.finish() else {
        return RgbaImage::new(0, 0);
    };
    mask.fill_path(
        &path,
        tiny_skia::FillRule::Winding,
        true,
        tiny_skia::Transform::identity(),
    );
    for (px, m) in out.pixels_mut().zip(mask.data().iter()) {
        px.0[3] = (px.0[3] as u32 * *m as u32 / 255) as u8;
        if px.0[3] == 0 {
            // Transparent pixels can otherwise reveal the surrounding desktop
            // if the exported PNG is opened without its alpha channel.
            px.0 = [0; 4];
        }
    }
    out
}

/// The selection overlay drawn over the frozen screen picture.
fn overlay_ui(ctx: &Context, ov: &mut Overlay, magnifier: bool, crosshair: bool) -> OverlayAction {
    ov.frames += 1;
    ctx.request_repaint();
    if ctx.input(|i| i.viewport().close_requested()) {
        return OverlayAction::Cancel;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        if ov.sel.is_some() && ov.opts.mode == CapMode::AllInOne {
            ov.sel = None;
            ov.start = None;
        } else {
            return OverlayAction::Cancel;
        }
    }
    let mut action = OverlayAction::None;
    let (iw, ih) = (ov.grab.img.width() as f32, ov.grab.img.height() as f32);
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(Color32::BLACK))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            let painter = ui.painter();
            painter.image(
                ov.tex.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            let kx = iw / rect.width();
            let ky = ih / rect.height();
            let to_px = |p: egui::Pos2| -> P {
                [
                    ((p.x - rect.min.x) * kx).clamp(0.0, iw),
                    ((p.y - rect.min.y) * ky).clamp(0.0, ih),
                ]
            };
            let to_scr = |q: [f32; 2]| pos2(rect.min.x + q[0] / kx, rect.min.y + q[1] / ky);
            let hover = resp.hover_pos().or(ctx.input(|i| i.pointer.hover_pos()));
            let hp = hover.map(to_px);
            let freehand = ov.opts.selection == SelMode::Freehand;
            let window_only = ov.opts.selection == SelMode::Window;
            // the window under the pointer
            let hover_win = if ov.sel.is_none() && !ov.dragging && !freehand {
                hp.and_then(|q| {
                    ov.grab
                        .windows
                        .iter()
                        .find(|w| {
                            q[0] >= w.rect[0] as f32
                                && q[0] < w.rect[2] as f32
                                && q[1] >= w.rect[1] as f32
                                && q[1] < w.rect[3] as f32
                        })
                        .map(|w| {
                            [
                                w.rect[0].max(0),
                                w.rect[1].max(0),
                                w.rect[2].min(iw as i32),
                                w.rect[3].min(ih as i32),
                            ]
                        })
                })
            } else {
                None
            };
            // input
            if resp.drag_started_by(egui::PointerButton::Primary)
                && ov.sel.is_none()
                && !window_only
            {
                let o = ctx.input(|i| i.pointer.press_origin()).unwrap_or(rect.min);
                ov.start = Some(to_px(o));
                ov.dragging = true;
                ov.lasso.clear();
                if freehand {
                    ov.lasso.push(to_px(o));
                }
            }
            if ov.dragging {
                if let Some(q) = resp.interact_pointer_pos().map(to_px) {
                    ov.cur = q;
                    if freehand {
                        if let Some(l) = ov.lasso.last() {
                            if (l[0] - q[0]).abs() + (l[1] - q[1]).abs() > 2.0 {
                                ov.lasso.push(q);
                            }
                        }
                    }
                }
            }
            let mut chosen: Option<[i32; 4]> = None;
            if resp.drag_stopped() && ov.dragging {
                ov.dragging = false;
                if freehand {
                    if ov.lasso.len() > 3 {
                        action = OverlayAction::Freehand(std::mem::take(&mut ov.lasso));
                    }
                } else if let Some(s) = ov.start {
                    let r = [
                        s[0].min(ov.cur[0]) as i32,
                        s[1].min(ov.cur[1]) as i32,
                        s[0].max(ov.cur[0]).ceil() as i32,
                        s[1].max(ov.cur[1]).ceil() as i32,
                    ];
                    if r[2] - r[0] >= 4 && r[3] - r[1] >= 4 {
                        chosen = Some(r);
                    }
                }
            }
            if resp.clicked() && ov.sel.is_none() && !freehand {
                // A miss must never silently turn a window or region into a full-screen capture.
                chosen = hover_win;
            }
            if let Some(r) = chosen {
                match (ov.opts.mode, ov.opts.selection) {
                    (CapMode::AllInOne, _) => ov.sel = Some(r),
                    (CapMode::Video, _) => action = OverlayAction::Video(r),
                    (_, SelMode::Scrolling) => action = OverlayAction::Scroll(r),
                    (_, SelMode::Ocr) => action = OverlayAction::Ocr(r),
                    _ => action = OverlayAction::Image(r),
                }
            }
            // drawing: dim everything except the selection / hovered window
            let dim = Color32::from_black_alpha(110);
            let live = if ov.dragging && !freehand {
                ov.start.map(|s| {
                    [
                        s[0].min(ov.cur[0]),
                        s[1].min(ov.cur[1]),
                        s[0].max(ov.cur[0]),
                        s[1].max(ov.cur[1]),
                    ]
                })
            } else {
                ov.sel
                    .map(|r| [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32])
            };
            let clear =
                live.or(hover_win.map(|r| [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]));
            match clear {
                Some(c) => {
                    let cr = Rect::from_min_max(to_scr([c[0], c[1]]), to_scr([c[2], c[3]]));
                    painter.rect_filled(
                        Rect::from_min_max(rect.min, pos2(rect.max.x, cr.min.y)),
                        0.0,
                        dim,
                    );
                    painter.rect_filled(
                        Rect::from_min_max(pos2(rect.min.x, cr.max.y), rect.max),
                        0.0,
                        dim,
                    );
                    painter.rect_filled(
                        Rect::from_min_max(pos2(rect.min.x, cr.min.y), pos2(cr.min.x, cr.max.y)),
                        0.0,
                        dim,
                    );
                    painter.rect_filled(
                        Rect::from_min_max(pos2(cr.max.x, cr.min.y), pos2(rect.max.x, cr.max.y)),
                        0.0,
                        dim,
                    );
                    let col = if live.is_some() {
                        Color32::from_rgb(0x06, 0x99, 0xEF)
                    } else {
                        Color32::from_rgb(0xFF, 0xA4, 0x2E)
                    };
                    painter.rect_stroke(
                        cr,
                        0.0,
                        Stroke::new(2.0_f32, col),
                        egui::StrokeKind::Outside,
                    );
                    let label = format!("{} × {}", (c[2] - c[0]).round(), (c[3] - c[1]).round());
                    let lp = pos2(cr.left(), (cr.top() - 24.0).max(rect.top() + 2.0));
                    let galley_r = Rect::from_min_size(lp, vec2(90.0, 20.0));
                    painter.rect_filled(galley_r, 3.0, Color32::from_black_alpha(200));
                    painter.text(
                        galley_r.left_center() + vec2(6.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::monospace(12.0),
                        Color32::WHITE,
                    );
                }
                None => {
                    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(60));
                }
            }
            if freehand && !ov.lasso.is_empty() {
                let pts: Vec<egui::Pos2> = ov.lasso.iter().map(|q| to_scr(*q)).collect();
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(2.0_f32, Color32::from_rgb(0x06, 0x99, 0xEF)),
                ));
            }
            // crosshair and magnifier
            if ov.sel.is_none() {
                if let (Some(h), Some(q)) = (hover, hp) {
                    if crosshair && !window_only {
                        let s = Stroke::new(1.0_f32, Color32::from_white_alpha(170));
                        painter.line_segment(
                            [pos2(rect.left(), h.y), pos2(rect.right(), h.y)],
                            Stroke::new(3.0_f32, Color32::from_black_alpha(60)),
                        );
                        painter.line_segment(
                            [pos2(h.x, rect.top()), pos2(h.x, rect.bottom())],
                            Stroke::new(3.0_f32, Color32::from_black_alpha(60)),
                        );
                        painter.line_segment([pos2(rect.left(), h.y), pos2(rect.right(), h.y)], s);
                        painter.line_segment([pos2(h.x, rect.top()), pos2(h.x, rect.bottom())], s);
                    }
                    if magnifier {
                        let size = 128.0;
                        let mut mp = h + vec2(24.0, 24.0);
                        if mp.x + size > rect.right() {
                            mp.x = h.x - 24.0 - size;
                        }
                        if mp.y + size + 40.0 > rect.bottom() {
                            mp.y = h.y - 24.0 - size - 40.0;
                        }
                        let mr = Rect::from_min_size(mp, vec2(size, size));
                        let n = 16.0;
                        let uv = Rect::from_min_max(
                            pos2((q[0] - n / 2.0) / iw, (q[1] - n / 2.0) / ih),
                            pos2((q[0] + n / 2.0) / iw, (q[1] + n / 2.0) / ih),
                        );
                        painter.rect_filled(mr.expand(2.0), 2.0, Color32::BLACK);
                        painter.image(ov.tex.id(), mr, uv, Color32::WHITE);
                        painter.line_segment(
                            [
                                pos2(mr.center().x, mr.top()),
                                pos2(mr.center().x, mr.bottom()),
                            ],
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(6, 153, 239, 200)),
                        );
                        painter.line_segment(
                            [
                                pos2(mr.left(), mr.center().y),
                                pos2(mr.right(), mr.center().y),
                            ],
                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(6, 153, 239, 200)),
                        );
                        let px = ov
                            .grab
                            .img
                            .get_pixel(
                                (q[0] as u32).min(iw as u32 - 1),
                                (q[1] as u32).min(ih as u32 - 1),
                            )
                            .0;
                        let info = Rect::from_min_size(
                            pos2(mr.left() - 2.0, mr.bottom() + 2.0),
                            vec2(size + 4.0, 38.0),
                        );
                        painter.rect_filled(info, 2.0, Color32::from_black_alpha(220));
                        painter.text(
                            info.left_top() + vec2(6.0, 4.0),
                            egui::Align2::LEFT_TOP,
                            format!("{}, {}", q[0] as i32, q[1] as i32),
                            egui::FontId::monospace(11.0),
                            Color32::WHITE,
                        );
                        painter.rect_filled(
                            Rect::from_min_size(
                                info.left_top() + vec2(6.0, 21.0),
                                vec2(12.0, 12.0),
                            ),
                            2.0,
                            Color32::from_rgb(px[0], px[1], px[2]),
                        );
                        painter.text(
                            info.left_top() + vec2(24.0, 20.0),
                            egui::Align2::LEFT_TOP,
                            format!("#{:02X}{:02X}{:02X}", px[0], px[1], px[2]),
                            egui::FontId::monospace(11.0),
                            Color32::WHITE,
                        );
                    }
                }
                // hint
                let hint = match (ov.opts.mode, ov.opts.selection) {
                    (_, SelMode::Window) => "Fenster anklicken · Esc = Abbrechen",
                    (_, SelMode::Freehand) => "Freihand-Bereich umfahren · Esc = Abbrechen",
                    (_, SelMode::Scrolling) => {
                        "Bereich wählen · Maus aus dem Bereich bewegen = Bildlauf stoppen · Esc = Abbrechen"
                    }
                    (_, SelMode::Ocr) => "Bereich mit Text wählen · Esc = Abbrechen",
                    (CapMode::Video, _) => {
                        "Bereich für das Video ziehen oder Fenster anklicken · Esc = Abbrechen"
                    }
                    _ => "Bereich ziehen oder Fenster anklicken · Esc = Abbrechen",
                };
                let hr = Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + 30.0),
                    vec2(hint.len() as f32 * 6.6 + 30.0, 30.0),
                );
                painter.rect_filled(hr, 15.0, Color32::from_black_alpha(200));
                painter.text(
                    hr.center(),
                    egui::Align2::CENTER_CENTER,
                    hint,
                    egui::FontId::proportional(13.0),
                    Color32::WHITE,
                );
            }
            // the All-in-One toolbar under a finished selection
            if let Some(r) = ov.sel {
                let cr = Rect::from_min_max(
                    to_scr([r[0] as f32, r[1] as f32]),
                    to_scr([r[2] as f32, r[3] as f32]),
                );
                let bw = (rect.width() - 8.0).clamp(1.0, 420.0);
                let height = if bw < 420.0 { 90.0 } else { 46.0 };
                let mut tp = pos2(cr.center().x - bw / 2.0, cr.bottom() + 10.0);
                if tp.y + height > rect.bottom() {
                    tp.y = (cr.bottom() - height - 10.0).max(rect.top() + 4.0);
                }
                tp.x = tp.x.min(rect.right() - bw - 4.0).max(rect.left() + 4.0);
                egui::Area::new(egui::Id::new("aio_bar"))
                    .fixed_pos(tp)
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(0x2F, 0x33, 0x34))
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_max_width((bw - 12.0).max(1.0));
                                ui.horizontal_wrapped(|ui| {
                                    let b = |ui: &mut egui::Ui, s: &str| {
                                        ui.add(
                                            egui::Button::new(
                                                RichText::new(s).color(Color32::WHITE).size(13.0),
                                            )
                                            .min_size(vec2(60.0, 32.0)),
                                        )
                                    };
                                    if b(ui, "🖼 Bild").clicked() {
                                        action = OverlayAction::Image(r);
                                    }
                                    if b(ui, "⏺ Video").clicked() {
                                        action = OverlayAction::Video(r);
                                    }
                                    if b(ui, "⇩ Bildlauf").clicked() {
                                        action = OverlayAction::Scroll(r);
                                    }
                                    if b(ui, "T Text").clicked() {
                                        action = OverlayAction::Ocr(r);
                                    }
                                    if b(ui, "↺ Neu").clicked() {
                                        ov.sel = None;
                                        ov.start = None;
                                    }
                                    if b(ui, "✖").clicked() {
                                        action = OverlayAction::Cancel;
                                    }
                                });
                            });
                    });
            }
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2};

    fn selection(ctx: &Context, mode: CapMode, selection: SelMode) -> Overlay {
        let mut app = App::create(0, Settings::default(), None, None);
        app.on_grabbed(
            ctx,
            Grab {
                img: RgbaImage::from_pixel(1280, 960, image::Rgba([1, 2, 3, 255])),
                origin: ScreenRect {
                    x: -1280,
                    y: 0,
                    w: 1280,
                    h: 960,
                },
                windows: vec![capture::WinInfo {
                    rect: [-120, 80, 440, 1040],
                }],
            },
            CaptureOpts {
                mode,
                selection,
                ..Default::default()
            },
        );
        app.overlay.unwrap()
    }

    // A highly scaled monitor. Drive the real widgets without a native desktop.
    fn frame(ctx: &Context, ov: &mut Overlay, events: Vec<Event>) -> OverlayAction {
        let mut action = OverlayAction::None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320., 240.))),
                events,
                ..Default::default()
            },
            |ctx| action = overlay_ui(ctx, ov, true, true),
        );
        action
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn click_outside_window_never_substitutes_a_fullscreen_capture() {
        for mode in [
            SelMode::Window,
            SelMode::Region,
            SelMode::Menu,
            SelMode::Ocr,
            SelMode::Scrolling,
        ] {
            let ctx = Context::default();
            let mut ov = selection(&ctx, CapMode::Image, mode);
            frame(&ctx, &mut ov, vec![]);
            let p = pos2(250., 110.);
            frame(&ctx, &mut ov, vec![Event::PointerMoved(p), button(p, true)]);
            assert!(
                matches!(
                    frame(&ctx, &mut ov, vec![button(p, false)]),
                    OverlayAction::None
                ),
                "{mode:?}"
            );
            let p = pos2(40., 110.);
            frame(&ctx, &mut ov, vec![Event::PointerMoved(p), button(p, true)]);
            let actual = frame(&ctx, &mut ov, vec![button(p, false)]);
            match (mode, actual) {
                (SelMode::Ocr, OverlayAction::Ocr(r))
                | (SelMode::Scrolling, OverlayAction::Scroll(r))
                | (SelMode::Region | SelMode::Window | SelMode::Menu, OverlayAction::Image(r)) => {
                    assert_eq!(r, [0, 80, 440, 960])
                }
                _ => panic!("missing window in {mode:?}"),
            }
        }
    }

    #[test]
    fn compact_all_in_one_supports_reverse_drag_and_reselection() {
        let ctx = Context::default();
        let mut ov = selection(&ctx, CapMode::AllInOne, SelMode::Region);
        let from = pos2(304., 226.);
        let to = pos2(150., 80.);
        for events in [
            vec![],
            vec![Event::PointerMoved(from), button(from, true)],
            vec![Event::PointerMoved(to)],
            vec![button(to, false)],
            vec![],
        ] {
            assert!(matches!(frame(&ctx, &mut ov, events), OverlayAction::None));
        }
        assert_eq!(ov.sel, Some([600, 320, 1216, 904]));
        let esc = Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(matches!(
            frame(&ctx, &mut ov, vec![esc.clone()]),
            OverlayAction::None
        ));
        assert!(ov.sel.is_none());
        assert!(matches!(
            frame(&ctx, &mut ov, vec![esc]),
            OverlayAction::Cancel
        ));
    }

    #[test]
    fn overlay_texture_limit_does_not_change_the_selected_pixels() {
        let ctx = Context::default();
        let _ = ctx.run(
            egui::RawInput {
                max_texture_side: Some(1024),
                ..Default::default()
            },
            |_| {},
        );
        let mut ov = selection(&ctx, CapMode::Image, SelMode::Region);
        assert_eq!(ov.tex.size(), [1024, 768]);
        let from = pos2(20., 40.);
        let to = pos2(250., 190.);
        for events in [
            vec![],
            vec![Event::PointerMoved(from), button(from, true)],
            vec![Event::PointerMoved(to)],
        ] {
            frame(&ctx, &mut ov, events);
        }
        let OverlayAction::Image(r) = frame(&ctx, &mut ov, vec![button(to, false)]) else {
            panic!("expected region capture")
        };
        assert_eq!(r, [80, 160, 1000, 760]);
        assert_eq!(crop_px(&ov.grab.img, r).dimensions(), (920, 600));
    }

    #[test]
    fn recording_controls_stay_on_the_target_monitor_near_all_edges() {
        for (x, y, w, h, ppp) in [
            (0, 0, 1920, 1080, 1.0),
            (-1600, -180, 1600, 900, 1.5),
            (-640, 0, 640, 480, 2.0),
        ] {
            let mon = ScreenRect { x, y, w, h };
            let screen =
                Rect::from_min_size(pos2(x as f32, y as f32), vec2(w as f32, h as f32)) / ppp;
            for x in [mon.x, mon.x + w - 24] {
                for y in [mon.y, mon.y + h - 24] {
                    let bar = recording_bar(ScreenRect { x, y, w: 24, h: 24 }, mon, ppp);
                    assert!(screen.expand(0.01).contains_rect(bar));
                    assert_eq!(bar.height(), 48.0);
                }
            }
        }
    }

    #[test]
    fn file_preset_recovers_unsaved_image_in_editor_on_output_error() {
        let dir = util::test_dir("capture-path-error");
        let blocked = dir.join("ausgabe");
        std::fs::write(&blocked, b"existing file").unwrap();
        let settings = Settings {
            auto_dir: Some(blocked.clone()),
            library_dir: Some(dir.join("library")),
            ..Default::default()
        };
        let mut app = App::create(0, settings, None, None);
        let opts = CaptureOpts {
            mode: CapMode::Image,
            preview: false,
            share: ShareTo::File,
            ..Default::default()
        };
        let img = RgbaImage::from_pixel(24, 16, image::Rgba([1, 2, 3, 255]));
        app.finish_image(img.clone(), &opts);
        assert!(app.status.contains("fehlgeschlagen"));
        assert!(app.doc().unwrap().dirty());
        assert_eq!(*app.doc().unwrap().base, img);
        assert_eq!(std::fs::read(&blocked).unwrap(), b"existing file");
        std::fs::remove_file(blocked).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn file_preset_preserves_selected_format_and_skips_automatic_library() {
        let dir = util::test_dir("capture-project");
        let export = dir.join("ausgabe");
        let library = dir.join("bibliothek");
        let settings = Settings {
            save_format: SaveFormat::Scraft,
            auto_library: true,
            library_dir: Some(library.clone()),
            auto_dir: Some(export.clone()),
            ..Default::default()
        };
        let mut app = App::create(0, settings, None, None);
        let opts = CaptureOpts {
            mode: CapMode::Image,
            preview: false,
            share: ShareTo::File,
            ..Default::default()
        };
        let img = RgbaImage::from_pixel(24, 16, image::Rgba([1, 2, 3, 255]));
        app.finish_image(img.clone(), &opts);
        app.autosave();
        assert!(app.docs.is_empty() && app.saving.is_empty() && !library.exists());
        let paths: Vec<_> = std::fs::read_dir(&export)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].extension().unwrap(), "scraft");
        assert_eq!(util::load_project(&paths[0]).unwrap().0, img);
        std::fs::remove_file(&paths[0]).unwrap();
        std::fs::remove_dir(&export).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn capture_to_library_without_preview_keeps_project_and_png() {
        let dir = util::test_dir("capture-library");
        let settings = Settings {
            auto_library: true,
            library_dir: Some(dir.clone()),
            ..Default::default()
        };
        let mut app = App::create(0, settings, None, None);
        let img = RgbaImage::from_pixel(24, 16, image::Rgba([1, 2, 3, 255]));
        app.finish_image(
            img.clone(),
            &CaptureOpts {
                preview: false,
                ..Default::default()
            },
        );
        assert!(app.docs.is_empty());
        let entries = util::list_library(&dir);
        assert_eq!(entries.len(), 1);
        let path = &entries[0].base;
        assert_eq!(path.extension().unwrap(), "scraft");
        assert_eq!(util::load_project(path).unwrap().0, img);
        assert_eq!(
            image::open(path.with_extension("png")).unwrap().to_rgba8(),
            img
        );
        for file in util::library_files(path) {
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn freehand_selection_removes_excluded_pixel_data() {
        let source = RgbaImage::from_pixel(8, 8, image::Rgba([90, 60, 30, 255]));
        let result = lasso_crop(&source, &[[0.0, 0.0], [8.0, 0.0], [0.0, 8.0]]);
        assert_eq!(result.get_pixel(1, 1).0, [90, 60, 30, 255]);
        assert_eq!(result.get_pixel(7, 7).0, [0; 4]);
    }
}
