//! Side panel (quick styles, tool properties, effects), the tray of recent captures, the
//! library page and the GIF player.

use crate::app::*;
use crate::doc::*;
use crate::effects::{self, Effect};
use crate::render;
use crate::style::pal;
use crate::themes;
use crate::util;
use egui::{pos2, vec2, Color32, Context, Rect, RichText, Sense, Stroke};
use std::time::{Duration, Instant};

fn color_row(ui: &mut egui::Ui, label: &str, c: &mut Col) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut col = c32(*c);
            if egui::color_picker::color_edit_button_srgba(
                ui,
                &mut col,
                egui::color_picker::Alpha::OnlyBlend,
            )
            .changed()
            {
                *c = col_of(col);
                changed = true;
            }
            if ui
                .small_button("∅")
                .on_hover_text("Keine Farbe (transparent)")
                .clicked()
            {
                c[3] = 0;
                changed = true;
            }
        });
    });
    changed
}

impl App {
    pub fn side_panel(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        egui::SidePanel::right("side")
            .resizable(true)
            .default_width(272.0)
            .min_width(230.0)
            .frame(
                egui::Frame::new()
                    .fill(p.bg1)
                    .inner_margin(egui::Margin::same(8))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.side_tab, SideTab::Properties, "Werkzeug");
                    ui.selectable_value(&mut self.side_tab, SideTab::Effects, "Effekte");
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.side_tab {
                        SideTab::Properties => self.properties(ui, ctx),
                        SideTab::Effects => self.effects_panel(ui),
                    });
            });
    }

    /// The tool whose style the panel edits: the selected object's tool, else the active tool.
    fn style_key(&self) -> Tool {
        if let Some(i) = self.selected {
            if let Some(o) = self.doc().and_then(|d| d.objs.get(i)) {
                return o.tool();
            }
        }
        self.tool
    }

    fn properties(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let p = pal(self.dark);
        let key = self.style_key();
        if self.doc().map(|d| d.kind == DocKind::Gif).unwrap_or(false) {
            ui.label(RichText::new("GIF-Animation").strong());
            ui.label(RichText::new("Werkzeuge sind für Bilder verfügbar. Öffnen Sie einen Frame als Bild, um ihn zu bearbeiten.").color(p.text_dim));
            return;
        }
        heading(ui, key.label());
        ui.label(RichText::new(key.hint()).color(p.text_dim).size(11.5));
        ui.add_space(4.0);
        if key == Tool::Favorites {
            self.favorites_panel(ui, ctx);
            return;
        }
        // ---- quick styles
        let qs = themes::quick_styles(self.settings.quick_theme, key);
        let user: Vec<Style> = self
            .settings
            .user_styles
            .iter()
            .filter(|(t, _)| *t == key)
            .map(|(_, s)| s.clone())
            .collect();
        if !qs.is_empty() || !user.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Schnellstile").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let cur = themes::THEMES[self.settings.quick_theme].name;
                    egui::ComboBox::from_id_salt("qtheme_side")
                        .selected_text(cur)
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            for (i, t) in themes::THEMES.iter().enumerate() {
                                if ui
                                    .selectable_label(self.settings.quick_theme == i, t.name)
                                    .clicked()
                                {
                                    self.settings.quick_theme = i;
                                    self.settings_dirty = true;
                                    self.reset_styles_for_theme();
                                }
                            }
                        });
                });
            });
            let cur_style = self.styles.get(&key).cloned().unwrap_or_default();
            let mut clicked: Option<Style> = None;
            let mut fav: Option<Style> = None;
            let mut remove_user: Option<Style> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for (k, st) in qs.iter().chain(user.iter()).enumerate() {
                    let is_user = k >= qs.len();
                    let tex = self.preview_tex(ctx, key, st);
                    let (r, resp) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::click());
                    let selected = *st == cur_style;
                    ui.painter()
                        .rect_filled(r, 4.0, if resp.hovered() { p.bg3 } else { p.bg2 });
                    if let Some(t) = tex {
                        ui.painter().image(
                            t,
                            r.shrink(3.0),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            style_label(key, st),
                            egui::FontId::proportional(10.5),
                            p.text,
                        );
                    }
                    if selected {
                        ui.painter().rect_stroke(
                            r,
                            4.0,
                            Stroke::new(2.0_f32, accent()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if self
                        .settings
                        .favorites
                        .iter()
                        .any(|(t, s)| *t == key && s == st)
                    {
                        ui.painter().text(
                            r.right_top() + vec2(-6.0, 7.0),
                            egui::Align2::CENTER_CENTER,
                            "★",
                            egui::FontId::proportional(11.0),
                            Color32::from_rgb(0xFF, 0xC8, 0x2E),
                        );
                    }
                    let resp =
                        resp.on_hover_text("Klicken zum Verwenden · Rechtsklick für Favoriten");
                    if resp.clicked() {
                        clicked = Some(st.clone());
                    }
                    resp.context_menu(|ui| {
                        if ui.button("★ Zu Favoriten hinzufügen").clicked() {
                            fav = Some(st.clone());
                            ui.close_menu();
                        }
                        if is_user && ui.button("Schnellstil entfernen").clicked() {
                            remove_user = Some(st.clone());
                            ui.close_menu();
                        }
                    });
                }
                // add the current style as a new quick style
                let (r, resp) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::click());
                ui.painter().rect_stroke(
                    r.shrink(1.0),
                    4.0,
                    Stroke::new(1.0_f32, p.bg3),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    "+",
                    egui::FontId::proportional(22.0),
                    p.text_dim,
                );
                if resp
                    .on_hover_text("Aktuellen Stil als Schnellstil speichern")
                    .clicked()
                {
                    let s = self.styles.get(&key).cloned().unwrap_or_default();
                    self.settings.user_styles.push((key, s));
                    self.settings_dirty = true;
                }
            });
            if let Some(s) = clicked {
                self.apply_style(key, s);
            }
            if let Some(s) = fav {
                if !self
                    .settings
                    .favorites
                    .iter()
                    .any(|(t, x)| *t == key && *x == s)
                {
                    self.settings.favorites.push((key, s));
                    self.settings_dirty = true;
                }
            }
            if let Some(s) = remove_user {
                self.settings
                    .user_styles
                    .retain(|(t, x)| !(*t == key && *x == s));
                self.settings_dirty = true;
            }
            ui.add_space(6.0);
            ui.separator();
        }
        // ---- properties
        ui.label(RichText::new("Eigenschaften").strong());
        let mut st = self.styles.get(&key).cloned().unwrap_or_default();
        let before = st.clone();
        self.property_controls(ui, key, &mut st);
        if st != before {
            self.apply_style(key, st);
        }
        ui.add_space(8.0);
        self.tool_actions(ui, key);
    }

    fn property_controls(&mut self, ui: &mut egui::Ui, key: Tool, st: &mut Style) {
        let line_tools = matches!(key, Tool::Arrow | Tool::Line);
        match key {
            Tool::Arrow | Tool::Line | Tool::Pen => {
                color_row(ui, "Farbe", &mut st.fg);
                ui.add(egui::Slider::new(&mut st.stroke, 1.0..=40.0).text("Breite"));
            }
            Tool::Shape => {
                ui.horizontal(|ui| {
                    for (k, l) in [
                        (ShapeKind::Rect, "Rechteck"),
                        (ShapeKind::RoundRect, "Abgerundet"),
                        (ShapeKind::Ellipse, "Ellipse"),
                        (ShapeKind::Polygon, "Vieleck"),
                    ] {
                        ui.selectable_value(&mut st.shape, k, l);
                    }
                });
                color_row(ui, "Umriss", &mut st.fg);
                color_row(ui, "Füllung", &mut st.bg);
                ui.add(egui::Slider::new(&mut st.stroke, 0.0..=40.0).text("Breite"));
                if st.shape == ShapeKind::Polygon {
                    ui.label(
                        RichText::new(
                            "Vieleck: Punkte anklicken, Doppelklick oder Eingabe beendet.",
                        )
                        .size(11.0)
                        .weak(),
                    );
                }
            }
            Tool::Highlight => {
                color_row(ui, "Farbe", &mut st.bg);
                st.fg = st.bg;
            }
            Tool::Fill => {
                color_row(ui, "Farbe", &mut st.fg);
                ui.add(egui::Slider::new(&mut st.tolerance, 0.0..=100.0).text("Toleranz"));
            }
            Tool::Text => {
                self.font_controls(ui, st);
                color_row(ui, "Textfarbe", &mut st.text);
                color_row(ui, "Kontur", &mut st.outline);
                ui.add(egui::Slider::new(&mut st.outline_w, 0.0..=12.0).text("Konturbreite"));
                color_row(ui, "Hintergrund", &mut st.bg);
                color_row(ui, "Rahmen", &mut st.fg);
            }
            Tool::Callout => {
                egui::ComboBox::from_label("Form")
                    .selected_text(st.callout.label())
                    .show_ui(ui, |ui| {
                        for c in CalloutKind::all() {
                            ui.selectable_value(&mut st.callout, *c, c.label());
                        }
                    });
                color_row(ui, "Füllung", &mut st.bg);
                color_row(ui, "Umriss", &mut st.fg);
                ui.add(egui::Slider::new(&mut st.stroke, 0.0..=20.0).text("Umrissbreite"));
                self.font_controls(ui, st);
                color_row(ui, "Textfarbe", &mut st.text);
                ui.add(egui::Slider::new(&mut st.padding, 0.0..=40.0).text("Innenabstand"));
            }
            Tool::Step => {
                ui.horizontal(|ui| {
                    for (k, l) in [
                        (StepStyle::Circle, "●"),
                        (StepStyle::Square, "■"),
                        (StepStyle::CirclePointed, "◕"),
                        (StepStyle::SquarePointed, "◩"),
                    ] {
                        ui.selectable_value(&mut st.step_style, k, l);
                    }
                });
                ui.horizontal(|ui| {
                    for (k, l) in [
                        (SeqType::Number, "1 2 3"),
                        (SeqType::Upper, "A B C"),
                        (SeqType::Lower, "a b c"),
                    ] {
                        ui.selectable_value(&mut st.seq, k, l);
                    }
                });
                color_row(ui, "Füllung", &mut st.bg);
                color_row(ui, "Schrift", &mut st.fg);
                ui.add(egui::Slider::new(&mut st.step_size, 16.0..=120.0).text("Größe"));
            }
            Tool::Stamp => {
                ui.label("Stempel");
                ui.horizontal_wrapped(|ui| {
                    for s in StampKind::all() {
                        ui.selectable_value(&mut st.stamp, *s, s.label());
                    }
                });
            }
            Tool::Blur => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut st.blur, BlurKind::Smooth, "Weich");
                    ui.selectable_value(&mut st.blur, BlurKind::Pixelate, "Verpixeln");
                    ui.selectable_value(&mut st.blur, BlurKind::Solid, "Abdecken");
                });
                if st.blur == BlurKind::Solid {
                    color_row(ui, "Farbe", &mut st.bg);
                    ui.small("Als PNG exportieren. Im Projekt bleibt das Original erhalten.");
                } else {
                    ui.add(egui::Slider::new(&mut st.blur_amount, 1.0..=100.0).text("Stärke"));
                    ui.small("Für vertrauliche Angaben „Abdecken“ verwenden.");
                }
            }
            Tool::Magnify => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut st.shape, ShapeKind::Ellipse, "Kreis");
                    ui.selectable_value(&mut st.shape, ShapeKind::Rect, "Rechteck");
                });
                ui.add(
                    egui::Slider::new(&mut st.magnify, 110.0..=800.0)
                        .text("Vergrößerung")
                        .suffix(" %"),
                );
                color_row(ui, "Rahmen", &mut st.fg);
                ui.add(egui::Slider::new(&mut st.stroke, 0.0..=20.0).text("Rahmenbreite"));
            }
            Tool::Cursor => {
                color_row(ui, "Hervorhebung", &mut st.bg);
                ui.add(egui::Slider::new(&mut st.opacity, 0..=100).text("Deckkraft Hervorhebung"));
            }
            Tool::Eraser => {
                ui.add(egui::Slider::new(&mut st.stroke, 2.0..=200.0).text("Größe"));
            }
            Tool::MagicWand => {
                ui.add(egui::Slider::new(&mut st.tolerance, 0.0..=100.0).text("Toleranz"));
                ui.label(
                    RichText::new("Umschalt+Klick fügt Flächen hinzu.")
                        .size(11.0)
                        .weak(),
                );
            }
            Tool::Selection => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut st.sel_shape, SelShape::Rect, "Rechteck");
                    ui.selectable_value(&mut st.sel_shape, SelShape::Ellipse, "Ellipse");
                    ui.selectable_value(&mut st.sel_shape, SelShape::Freehand, "Freihand");
                });
            }
            Tool::CutOut => {
                egui::ComboBox::from_label("Kante")
                    .selected_text(st.cut_edge.label())
                    .show_ui(ui, |ui| {
                        for e in CutEdge::all() {
                            ui.selectable_value(&mut st.cut_edge, *e, e.label());
                        }
                    });
                ui.label(
                    RichText::new(
                        "Senkrecht ziehen entfernt Zeilen, waagrecht ziehen entfernt Spalten.",
                    )
                    .size(11.0)
                    .weak(),
                );
            }
            Tool::Simplify => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut st.shape, ShapeKind::Rect, "Rechteck");
                    ui.selectable_value(&mut st.shape, ShapeKind::RoundRect, "Abgerundet");
                    ui.selectable_value(&mut st.shape, ShapeKind::Ellipse, "Ellipse");
                });
            }
            Tool::Crop => {
                if let Some(c) = self.crop {
                    let n = norm(c);
                    ui.label(format!("Auswahl: {} × {} px", rw(n).round(), rh(n).round()));
                }
            }
            Tool::Move | Tool::Favorites => {}
        }
        if line_tools {
            egui::ComboBox::from_label("Anfang")
                .selected_text(st.start.label())
                .show_ui(ui, |ui| {
                    for c in Cap::all() {
                        ui.selectable_value(&mut st.start, *c, c.label());
                    }
                });
            egui::ComboBox::from_label("Ende")
                .selected_text(st.end.label())
                .show_ui(ui, |ui| {
                    for c in Cap::all() {
                        ui.selectable_value(&mut st.end, *c, c.label());
                    }
                });
        }
        if matches!(key, Tool::Arrow | Tool::Line | Tool::Shape) {
            ui.horizontal(|ui| {
                ui.label("Linie");
                for (d, l) in [
                    (Dash::Solid, "───"),
                    (Dash::Dash, "– – –"),
                    (Dash::Dot, "·····"),
                    (Dash::DashDot, "–·–·"),
                ] {
                    ui.selectable_value(&mut st.dash, d, l);
                }
            });
        }
        if key == Tool::Pen {
            ui.checkbox(&mut st.pen_round, "Runde Spitze");
            ui.checkbox(&mut st.smoothing, "Glätten");
        }
        if matches!(
            key,
            Tool::Arrow
                | Tool::Line
                | Tool::Pen
                | Tool::Shape
                | Tool::Text
                | Tool::Callout
                | Tool::Step
                | Tool::Stamp
                | Tool::Magnify
                | Tool::Highlight
        ) {
            ui.add(
                egui::Slider::new(&mut st.opacity, 5..=100)
                    .text("Deckkraft")
                    .suffix(" %"),
            );
        }
        if matches!(
            key,
            Tool::Arrow
                | Tool::Line
                | Tool::Pen
                | Tool::Shape
                | Tool::Text
                | Tool::Callout
                | Tool::Step
                | Tool::Stamp
                | Tool::Magnify
                | Tool::Cursor
        ) {
            ui.checkbox(&mut st.shadow, "Schatten");
        }
    }

    fn font_controls(&mut self, ui: &mut egui::Ui, st: &mut Style) {
        egui::ComboBox::from_label("Schrift")
            .selected_text(st.font.clone())
            .show_ui(ui, |ui| {
                for f in render::FONT_FAMILIES {
                    ui.selectable_value(&mut st.font, f.to_string(), f);
                }
            });
        ui.add(
            egui::Slider::new(&mut st.font_size, 6.0..=144.0)
                .text("Größe")
                .suffix(" pt"),
        );
        ui.horizontal(|ui| {
            ui.toggle_value(&mut st.bold, RichText::new("F").strong())
                .on_hover_text("Fett");
            ui.toggle_value(&mut st.italic, RichText::new("K").italics())
                .on_hover_text("Kursiv");
            ui.toggle_value(&mut st.underline, RichText::new("U").underline())
                .on_hover_text("Unterstrichen");
            ui.separator();
            ui.selectable_value(&mut st.halign, HAlign::Left, "⬅")
                .on_hover_text("Linksbündig");
            ui.selectable_value(&mut st.halign, HAlign::Center, "↔")
                .on_hover_text("Zentriert");
            ui.selectable_value(&mut st.halign, HAlign::Right, "➡")
                .on_hover_text("Rechtsbündig");
        });
        ui.horizontal(|ui| {
            ui.label("Vertikal");
            ui.selectable_value(&mut st.valign, VAlign::Top, "Oben");
            ui.selectable_value(&mut st.valign, VAlign::Center, "Mitte");
            ui.selectable_value(&mut st.valign, VAlign::Bottom, "Unten");
        });
    }

    fn tool_actions(&mut self, ui: &mut egui::Ui, key: Tool) {
        match key {
            Tool::Crop => {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("✔ Zuschneiden").color(Color32::WHITE))
                                .fill(accent()),
                        )
                        .clicked()
                    {
                        self.apply_crop();
                    }
                    if ui.button("Zurücksetzen").clicked() {
                        if let Some(d) = self.doc() {
                            self.crop = Some([0.0, 0.0, d.w() as f32, d.h() as f32]);
                        }
                    }
                });
            }
            Tool::Selection | Tool::MagicWand => {
                let has = self.pixsel.is_some();
                if self.selection_overlaps_objects() {
                    ui.small("Beim Verschieben, Löschen oder Ausschneiden dieser Auswahl werden die Objekte ins Bild übernommen. Strg+Z macht das rückgängig.");
                }
                ui.add_enabled_ui(has, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Zuschneiden auf Auswahl").clicked() {
                            self.crop_to_selection();
                        }
                        if ui.button("Kopieren").clicked() {
                            self.copy_selection_or_all();
                        }
                        if ui.button("Löschen").clicked() {
                            self.delete_pixsel();
                        }
                        if ui.button("Text erfassen").clicked() {
                            if let Some(ps) = &self.pixsel {
                                let bb = ps.bbox;
                                if let Some(img) = self.flattened() {
                                    let sub = image::imageops::crop_imm(
                                        &img,
                                        bb[0],
                                        bb[1],
                                        bb[2] - bb[0],
                                        bb[3] - bb[1],
                                    )
                                    .to_image();
                                    self.run_ocr(sub);
                                }
                            }
                        }
                    });
                });
                if ui.button("Alles auswählen").clicked() {
                    self.select_all_pixels();
                }
            }
            _ => {}
        }
        if let Some(i) = self.selected {
            ui.separator();
            ui.label(RichText::new("Ausgewähltes Objekt").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Nach vorne").clicked() {
                    self.reorder(true);
                }
                if ui.button("Nach hinten").clicked() {
                    self.reorder(false);
                }
                if ui.button("Duplizieren").clicked() {
                    self.duplicate_selected();
                }
                if ui.button("Löschen").clicked() {
                    self.delete_selected();
                }
            });
            let is_text = self
                .doc()
                .and_then(|d| d.objs.get(i))
                .map(|o| o.is_text())
                .unwrap_or(false);
            if is_text && self.editing_text.is_none() && ui.button("Text bearbeiten").clicked() {
                self.edit_existing_text(i);
            }
        }
    }

    /// Applies a style to the tool and, if one is selected, to the selected object.
    fn apply_style(&mut self, key: Tool, st: Style) {
        self.styles.insert(key, st.clone());
        if let Some(i) = self.selected {
            let recent = self.last_prop_edit.elapsed() < Duration::from_millis(700);
            if let Some(d) = self.doc_mut() {
                if let Some(o) = d.objs.get(i) {
                    if o.tool() == key && o.style != st {
                        let relabel = key == Tool::Step && o.style.seq != st.seq;
                        if !recent || !d.dirty() || !d.redo.is_empty() {
                            d.checkpoint();
                        }
                        if relabel {
                            let next = d.next_step_label(st.seq);
                            if let ObjKind::Step { label, .. } = &mut d.objs[i].kind {
                                *label = next;
                            }
                        }
                        d.objs[i].style = st;
                        d.touch();
                    }
                }
            }
            self.last_prop_edit = Instant::now();
        }
    }

    fn favorites_panel(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let p = pal(self.dark);
        if self.settings.favorites.is_empty() {
            ui.label(RichText::new("Noch keine Favoriten. Klicken Sie bei einem Schnellstil mit der rechten Maustaste auf „Zu Favoriten hinzufügen“.").color(p.text_dim));
            return;
        }
        let favs = self.settings.favorites.clone();
        let mut pick: Option<(Tool, Style)> = None;
        let mut remove: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (k, (t, st)) in favs.iter().enumerate() {
                let tex = self.preview_tex(ctx, *t, st);
                let (r, resp) = ui.allocate_exact_size(vec2(58.0, 66.0), Sense::click());
                ui.painter()
                    .rect_filled(r, 4.0, if resp.hovered() { p.bg3 } else { p.bg2 });
                let ir = Rect::from_min_size(r.min + vec2(4.0, 3.0), vec2(50.0, 46.0));
                if let Some(tx) = tex {
                    ui.painter().image(
                        tx,
                        ir,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter().text(
                        ir.center(),
                        egui::Align2::CENTER_CENTER,
                        style_label(*t, st),
                        egui::FontId::proportional(10.0),
                        p.text,
                    );
                }
                ui.painter().text(
                    pos2(r.center().x, r.bottom() - 8.0),
                    egui::Align2::CENTER_CENTER,
                    t.label(),
                    egui::FontId::proportional(10.0),
                    p.text_dim,
                );
                if resp.clicked() {
                    pick = Some((*t, st.clone()));
                }
                resp.context_menu(|ui| {
                    if ui.button("Aus Favoriten entfernen").clicked() {
                        remove = Some(k);
                        ui.close_menu();
                    }
                });
            }
        });
        if let Some((t, st)) = pick {
            self.styles.insert(t, st);
            self.set_tool(t);
        }
        if let Some(k) = remove {
            self.settings.favorites.remove(k);
            self.settings_dirty = true;
        }
    }

    /// A small rendered sample of a quick style (cached).
    fn preview_tex(&mut self, ctx: &Context, tool: Tool, st: &Style) -> Option<egui::TextureId> {
        if matches!(
            tool,
            Tool::Eraser
                | Tool::CutOut
                | Tool::MagicWand
                | Tool::Selection
                | Tool::Crop
                | Tool::Move
                | Tool::Favorites
        ) {
            return None;
        }
        let key = format!(
            "{:?}{}",
            tool,
            serde_json::to_string(st).unwrap_or_default()
        );
        if let Some(t) = self.preview_cache.get(&key) {
            return Some(t.id());
        }
        let s = 88u32;
        let k = s as f32 / 56.0;
        let mut base = tiny_skia::Pixmap::new(s, s).unwrap();
        base.fill(tiny_skia::Color::from_rgba8(0xF2, 0xF3, 0xF4, 255));
        if matches!(
            tool,
            Tool::Blur | Tool::Magnify | Tool::Highlight | Tool::Simplify
        ) {
            // a bit of fake content to blur / magnify / highlight
            for (i, w) in [60.0f32, 44.0, 70.0, 52.0, 64.0].iter().enumerate() {
                if let Some(r) = tiny_skia::Rect::from_xywh(10.0, 12.0 + i as f32 * 14.0, *w, 6.0) {
                    let c = [
                        [0x19, 0x9C, 0xF4, 255],
                        [0x55, 0x5C, 0x5E, 255],
                        [0xFC, 0x42, 0x42, 255],
                        [0x55, 0x5C, 0x5E, 255],
                        [0x06, 0xAF, 0x8F, 255],
                    ][i];
                    base.fill_rect(r, &render::paint(c), tiny_skia::Transform::identity(), None);
                }
            }
        }
        let mut ps = st.clone();
        let scale_stroke = |w: f32| (w * k * 0.55).clamp(1.5, 12.0);
        let kind = match tool {
            Tool::Arrow => {
                ps.stroke = scale_stroke(st.stroke);
                Some(ObjKind::Arrow {
                    a: [14.0, 74.0],
                    b: [72.0, 16.0],
                })
            }
            Tool::Line => {
                ps.stroke = scale_stroke(st.stroke);
                Some(ObjKind::Line {
                    a: [14.0, 70.0],
                    b: [74.0, 18.0],
                })
            }
            Tool::Pen => {
                ps.stroke = scale_stroke(st.stroke);
                let pts = (0..=20)
                    .map(|i| {
                        let t = i as f32 / 20.0;
                        [12.0 + t * 64.0, 44.0 + (t * 9.0).sin() * 18.0]
                    })
                    .collect();
                Some(ObjKind::Pen { pts })
            }
            Tool::Shape => {
                ps.stroke = scale_stroke(st.stroke);
                Some(ObjKind::Shape {
                    r: [14.0, 18.0, 74.0, 70.0],
                    pts: vec![],
                })
            }
            Tool::Fill => {
                ps.bg = st.fg;
                ps.fg[3] = 0;
                Some(ObjKind::Shape {
                    r: [12.0, 12.0, 76.0, 76.0],
                    pts: vec![],
                })
            }
            Tool::Highlight => Some(ObjKind::Highlight {
                r: [6.0, 24.0, 82.0, 52.0],
            }),
            Tool::Text => {
                ps.font_size = st.font_size.min(26.0);
                ps.outline_w = st.outline_w.min(3.0);
                Some(ObjKind::Text {
                    r: [2.0, 10.0, 86.0, 78.0],
                    text: "Aa".into(),
                })
            }
            Tool::Callout => {
                ps.font_size = 13.0;
                ps.stroke = (st.stroke * 0.6).min(4.0);
                ps.padding = 2.0;
                Some(ObjKind::Callout {
                    r: [6.0, 8.0, 82.0, 52.0],
                    tail: [22.0, 82.0],
                    text: "Aa".into(),
                })
            }
            Tool::Step => {
                ps.step_size = 52.0;
                Some(ObjKind::Step {
                    c: [44.0, 42.0],
                    label: step_label(st.seq, 1),
                })
            }
            Tool::Stamp => Some(ObjKind::Stamp {
                r: [10.0, 10.0, 78.0, 78.0],
            }),
            Tool::Blur => Some(ObjKind::Blur {
                r: [0.0, 0.0, 88.0, 88.0],
            }),
            Tool::Magnify => {
                ps.stroke = (st.stroke * 0.7).max(1.5);
                Some(ObjKind::Magnify {
                    r: [14.0, 14.0, 74.0, 74.0],
                    src: [40.0, 42.0],
                })
            }
            Tool::Simplify => Some(ObjKind::Simplify {
                r: [14.0, 14.0, 74.0, 74.0],
                color: [0x55, 0x5C, 0x5E, 255],
            }),
            Tool::Cursor => Some(ObjKind::Cursor { p: [34.0, 26.0] }),
            _ => None,
        }?;
        let obj = Obj { kind, style: ps };
        let mut pm = base.clone();
        render::draw_obj(&mut pm, &obj, &base);
        let img = egui::ColorImage::from_rgba_premultiplied([s as usize, s as usize], pm.data());
        let tex = ctx.load_texture(
            format!("qs{}", self.preview_cache.len()),
            img,
            egui::TextureOptions::LINEAR,
        );
        let id = tex.id();
        self.preview_cache.insert(key, tex);
        Some(id)
    }

    // ------------------------------------------------------------------ effects

    fn effects_panel(&mut self, ui: &mut egui::Ui) {
        let p = pal(self.dark);
        let is_img = self
            .doc()
            .map(|d| d.kind == DocKind::Image)
            .unwrap_or(false);
        if !is_img {
            ui.label(RichText::new("Effekte sind für Bilder verfügbar.").color(p.text_dim));
            return;
        }
        heading(ui, "Effekte");
        ui.label(RichText::new("Effekte werden auf das ganze Bild angewendet (Objekte werden dabei ins Bild übernommen). Rückgängig mit Strg+Z.").color(p.text_dim).size(11.0));
        ui.add_space(4.0);
        for e in Effect::all() {
            let open = self.effect == Some(*e);
            let resp = ui.selectable_label(
                open,
                RichText::new(format!("{}  {}", if open { "▾" } else { "▸" }, e.label()))
                    .size(13.5),
            );
            if resp.clicked() {
                self.effect = if open { None } else { Some(*e) };
            }
            if open {
                egui::Frame::new()
                    .fill(p.bg0)
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        self.effect_controls(ui, *e);
                    });
            }
        }
    }

    fn effect_controls(&mut self, ui: &mut egui::Ui, e: Effect) {
        let mut apply = false;
        let fx = &mut self.fx;
        match e {
            Effect::Border => {
                ui.add(
                    egui::Slider::new(&mut fx.border_w, 1..=100)
                        .text("Breite")
                        .suffix(" px"),
                );
                color_row(ui, "Farbe", &mut fx.border_col);
            }
            Effect::Shadow => {
                ui.add(egui::Slider::new(&mut fx.shadow_dx, -40..=40).text("Versatz X"));
                ui.add(egui::Slider::new(&mut fx.shadow_dy, -40..=40).text("Versatz Y"));
                ui.add(egui::Slider::new(&mut fx.shadow_blur, 0..=40).text("Weichheit"));
                ui.add(
                    egui::Slider::new(&mut fx.shadow_op, 0..=100)
                        .text("Deckkraft")
                        .suffix(" %"),
                );
            }
            Effect::Edge => {
                egui::ComboBox::from_label("Art")
                    .selected_text(fx.edge.label())
                    .show_ui(ui, |ui| {
                        for k in effects::EdgeKind::all() {
                            ui.selectable_value(&mut fx.edge, *k, k.label());
                        }
                    });
                ui.add(egui::Slider::new(&mut fx.edge_size, 4..=60).text("Größe"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut fx.edge_sides[0], "Oben");
                    ui.checkbox(&mut fx.edge_sides[1], "Links");
                    ui.checkbox(&mut fx.edge_sides[2], "Unten");
                    ui.checkbox(&mut fx.edge_sides[3], "Rechts");
                });
                ui.checkbox(&mut fx.edge_shadow, "Mit Schatten");
            }
            Effect::Filter => {
                egui::ComboBox::from_label("Filter")
                    .selected_text(fx.filter.label())
                    .show_ui(ui, |ui| {
                        for k in effects::FilterKind::all() {
                            ui.selectable_value(&mut fx.filter, *k, k.label());
                        }
                    });
                if matches!(
                    fx.filter,
                    effects::FilterKind::Soften
                        | effects::FilterKind::Sharpen
                        | effects::FilterKind::Opacity
                        | effects::FilterKind::Monochrome
                ) {
                    ui.add(egui::Slider::new(&mut fx.filter_amount, 1.0..=100.0).text("Stärke"));
                }
            }
            Effect::Caption => {
                ui.add(egui::TextEdit::multiline(&mut fx.caption).desired_rows(2));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut fx.caption_top, true, "Oben");
                    ui.radio_value(&mut fx.caption_top, false, "Unten");
                });
                ui.add(
                    egui::Slider::new(&mut fx.caption_size, 8.0..=48.0)
                        .text("Größe")
                        .suffix(" pt"),
                );
                color_row(ui, "Text", &mut fx.caption_fg);
                color_row(ui, "Hintergrund", &mut fx.caption_bg);
            }
            Effect::ColorAdjust => {
                ui.add(egui::Slider::new(&mut fx.bright, -100.0..=100.0).text("Helligkeit"));
                ui.add(egui::Slider::new(&mut fx.contrast, -100.0..=100.0).text("Kontrast"));
                ui.add(egui::Slider::new(&mut fx.saturation, -100.0..=100.0).text("Sättigung"));
                ui.add(
                    egui::Slider::new(&mut fx.hue, -180.0..=180.0)
                        .text("Farbton")
                        .suffix("°"),
                );
                ui.add(egui::Slider::new(&mut fx.gamma, 0.2..=3.0).text("Gamma"));
            }
            Effect::ColorReplace => {
                color_row(ui, "Diese Farbe", &mut fx.rep_from);
                color_row(ui, "ersetzen durch", &mut fx.rep_to);
                ui.add(egui::Slider::new(&mut fx.rep_tol, 0.0..=100.0).text("Toleranz"));
                ui.checkbox(&mut fx.rep_swap, "Farben tauschen");
            }
            Effect::Resize => {
                ui.add(
                    egui::Slider::new(&mut fx.scale_pct, 5.0..=400.0)
                        .text("Größe")
                        .suffix(" %"),
                );
            }
            Effect::Rotate => {
                ui.add(
                    egui::Slider::new(&mut fx.angle, -180.0..=180.0)
                        .text("Winkel")
                        .suffix("°"),
                );
                ui.horizontal(|ui| {
                    if ui.button("↻ 90°").clicked() {
                        fx.angle = 90.0;
                    }
                    if ui.button("↺ 90°").clicked() {
                        fx.angle = -90.0;
                    }
                    if ui.button("180°").clicked() {
                        fx.angle = 180.0;
                    }
                });
            }
            Effect::Watermark => {
                ui.text_edit_singleline(&mut fx.watermark);
                ui.add(
                    egui::Slider::new(&mut fx.watermark_op, 5..=100)
                        .text("Deckkraft")
                        .suffix(" %"),
                );
                ui.checkbox(&mut fx.watermark_tile, "Über das ganze Bild verteilen");
            }
            Effect::Trim => {
                ui.label(
                    RichText::new("Entfernt einfarbige Ränder automatisch.")
                        .size(11.0)
                        .weak(),
                );
            }
            Effect::PageCurl => {
                ui.add(
                    egui::Slider::new(&mut fx.curl_size, 5.0..=50.0)
                        .text("Größe")
                        .suffix(" %"),
                );
            }
            Effect::Spotlight => {
                ui.label(RichText::new("Wählen Sie zuerst mit dem Werkzeug „Auswahl“ den Bereich, der hell bleiben soll.").size(11.0).weak());
                ui.add(
                    egui::Slider::new(&mut fx.spot_dim, 0..=100)
                        .text("Abdunkeln")
                        .suffix(" %"),
                );
                ui.checkbox(&mut fx.spot_blur, "Außen weichzeichnen");
            }
        }
        if ui
            .add(egui::Button::new(RichText::new("Anwenden").color(Color32::WHITE)).fill(accent()))
            .clicked()
        {
            apply = true;
        }
        if apply {
            let fx = self.fx.clone();
            let spot = self.pixsel.as_ref().map(|p| {
                [
                    p.bbox[0] as f32,
                    p.bbox[1] as f32,
                    p.bbox[2] as f32,
                    p.bbox[3] as f32,
                ]
            });
            match e {
                Effect::Border => {
                    self.apply_image_op(|i| effects::border(i, fx.border_w, fx.border_col))
                }
                Effect::Shadow => self.apply_image_op(|i| {
                    effects::shadow(i, fx.shadow_dx, fx.shadow_dy, fx.shadow_blur, fx.shadow_op)
                }),
                Effect::Edge => self.apply_image_op(|i| {
                    effects::edge(i, fx.edge, fx.edge_size, fx.edge_sides, fx.edge_shadow)
                }),
                Effect::Filter => {
                    self.apply_image_op(|i| effects::filter(i, fx.filter, fx.filter_amount))
                }
                Effect::Caption => self.apply_image_op(|i| {
                    effects::caption(
                        i,
                        &fx.caption,
                        fx.caption_top,
                        fx.caption_size,
                        fx.caption_fg,
                        fx.caption_bg,
                    )
                }),
                Effect::ColorAdjust => self.apply_image_op(|i| {
                    effects::color_adjust(
                        i,
                        fx.bright,
                        fx.contrast,
                        fx.saturation,
                        fx.hue,
                        fx.gamma,
                    )
                }),
                Effect::ColorReplace => self.apply_image_op(|i| {
                    effects::color_replace(i, fx.rep_from, fx.rep_to, fx.rep_tol, fx.rep_swap)
                }),
                Effect::Resize => {
                    if let Some(d) = self.doc() {
                        let (w, h) = effects::scaled_size(d.w(), d.h(), fx.scale_pct);
                        self.resize_image(w, h);
                    }
                }
                Effect::Rotate => self.apply_image_op(|i| effects::rotate_any(i, fx.angle)),
                Effect::Watermark => self.apply_image_op(|i| {
                    effects::watermark(i, &fx.watermark, fx.watermark_op, fx.watermark_tile)
                }),
                Effect::Trim => self.apply_image_op(effects::trim),
                Effect::PageCurl => self.apply_image_op(|i| effects::page_curl(i, fx.curl_size)),
                Effect::Spotlight => match spot {
                    Some(r) => {
                        self.apply_image_op(|i| effects::spotlight(i, r, fx.spot_dim, fx.spot_blur))
                    }
                    None => self
                        .set_status("Für Spotlight zuerst einen Bereich mit „Auswahl“ markieren"),
                },
            }
        }
    }

    // ------------------------------------------------------------------ tray

    pub fn tray(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        egui::TopBottomPanel::bottom("tray")
            .exact_height(104.0)
            .frame(
                egui::Frame::new()
                    .fill(p.bg0)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                let mut switch: Option<usize> = None;
                let mut close: Option<usize> = None;
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for i in 0..self.docs.len() {
                            let (id, rev, dirty, is_gif, name) = {
                                let d = &self.docs[i];
                                (
                                    d.id,
                                    d.rev,
                                    d.dirty(),
                                    d.kind == DocKind::Gif,
                                    d.name.clone(),
                                )
                            };
                            let needs = self.thumbs.get(&id).is_none_or(|(r, _)| {
                                *r != rev && self.docs[i].last_change.elapsed().as_millis() > 350
                            });
                            if needs {
                                let img = if self.docs[i].objs.is_empty() {
                                    util::thumb(&self.docs[i].base, 160)
                                } else {
                                    util::thumb(&util::flatten_doc(&self.docs[i]), 160)
                                };
                                let tex = ctx.load_texture(
                                    format!("thumb{}", id),
                                    util::to_color_image(&img),
                                    egui::TextureOptions::LINEAR,
                                );
                                self.thumbs.insert(id, (rev, tex));
                            }
                            let (r, resp) =
                                ui.allocate_exact_size(vec2(124.0, 88.0), Sense::click());
                            let active = self.cur == Some(i);
                            ui.painter().rect_filled(
                                r,
                                4.0,
                                if active {
                                    p.bg3
                                } else if resp.hovered() {
                                    p.bg2
                                } else {
                                    p.bg1
                                },
                            );
                            if let Some((_, t)) = self.thumbs.get(&id) {
                                let ts = t.size_vec2();
                                let k = (116.0 / ts.x).min(66.0 / ts.y);
                                let ir = Rect::from_center_size(
                                    pos2(r.center().x, r.top() + 37.0),
                                    ts * k,
                                );
                                ui.painter().image(
                                    t.id(),
                                    ir,
                                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            let label: String = name.chars().take(18).collect();
                            ui.painter().text(
                                pos2(r.left() + 6.0, r.bottom() - 9.0),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::proportional(10.0),
                                p.text_dim,
                            );
                            if is_gif {
                                ui.painter().text(
                                    r.left_top() + vec2(6.0, 9.0),
                                    egui::Align2::LEFT_CENTER,
                                    "GIF",
                                    egui::FontId::proportional(10.0),
                                    Color32::from_rgb(0xFF, 0xC8, 0x2E),
                                );
                            }
                            if dirty {
                                ui.painter().circle_filled(
                                    r.left_top() + vec2(8.0, 8.0),
                                    3.0,
                                    accent(),
                                );
                            }
                            if active {
                                ui.painter().rect_stroke(
                                    r,
                                    4.0,
                                    Stroke::new(2.0_f32, accent()),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            // close button
                            let cr = Rect::from_center_size(
                                r.right_top() + vec2(-10.0, 10.0),
                                vec2(16.0, 16.0),
                            );
                            if resp.hovered() || active {
                                ui.painter().circle_filled(cr.center(), 8.0, p.bg0);
                                ui.painter().text(
                                    cr.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "×",
                                    egui::FontId::proportional(13.0),
                                    p.text,
                                );
                            }
                            if resp.clicked() {
                                let on_close = resp
                                    .interact_pointer_pos()
                                    .map(|pp| cr.contains(pp))
                                    .unwrap_or(false);
                                if on_close {
                                    close = Some(i);
                                } else {
                                    switch = Some(i);
                                }
                            }
                            let resp = resp.on_hover_text(&name);
                            resp.context_menu(|ui| {
                                if ui.button("Öffnen").clicked() {
                                    switch = Some(i);
                                    ui.close_menu();
                                }
                                if ui.button("Im Explorer zeigen").clicked() {
                                    let d = &self.docs[i];
                                    let pth = d.external_path.clone().unwrap_or_else(|| {
                                        util::library_path(
                                            &d.lib_path,
                                            if is_gif { "gif" } else { "png" },
                                        )
                                    });
                                    util::open_in_explorer(&pth);
                                    ui.close_menu();
                                }
                                if ui.button("Schließen").clicked() {
                                    close = Some(i);
                                    ui.close_menu();
                                }
                            });
                        }
                        // capture shortcut tile
                        let (r, resp) = ui.allocate_exact_size(vec2(88.0, 88.0), Sense::click());
                        ui.painter().rect_stroke(
                            r.shrink(2.0),
                            6.0,
                            Stroke::new(1.0_f32, p.bg3),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().circle_filled(
                            pos2(r.center().x, r.center().y - 8.0),
                            12.0,
                            capture_red(),
                        );
                        ui.painter().text(
                            pos2(r.center().x, r.bottom() - 16.0),
                            egui::Align2::CENTER_CENTER,
                            "Aufnahme",
                            egui::FontId::proportional(11.0),
                            p.text_dim,
                        );
                        if resp.clicked() {
                            self.capture_open = true;
                        }
                    });
                });
                if let Some(i) = close {
                    self.close_doc(i);
                } else if let Some(i) = switch {
                    self.switch_doc(i);
                }
            });
    }

    // ------------------------------------------------------------------ library

    pub fn library_page(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        if self.lib_dirty {
            self.lib_dirty = false;
            self.lib_generation += 1;
            self.lib_thumbs.clear();
            self.lib_requested.clear();
            self.lib_entries = util::list_library(&self.settings.library());
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg1).inner_margin(egui::Margin::same(14))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Bibliothek").size(20.0).strong());
                ui.add_space(12.0);
                for (i, l) in ["Alle", "Bilder", "Videos (GIF)", "Heute", "Diese Woche"].iter().enumerate() {
                    ui.selectable_value(&mut self.lib_filter, i as u8, *l);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Ordner öffnen").clicked() {
                        util::open_folder(&self.settings.library());
                    }
                    if ui.button("⟳").on_hover_text("Neu laden").clicked() {
                        self.lib_dirty = true;
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.lib_search).hint_text("🔍 Suchen …").desired_width(180.0));
                });
            });
            ui.add_space(8.0);
            let now = std::time::SystemTime::now();
            let search = self.lib_search.to_lowercase();
            let entries: Vec<util::LibEntry> = self
                .lib_entries
                .iter()
                .filter(|e| {
                    let age = now.duration_since(e.modified).map(|d| d.as_secs()).unwrap_or(0);
                    let ok = match self.lib_filter {
                        1 => !e.is_gif,
                        2 => e.is_gif,
                        3 => age < 86400,
                        4 => age < 7 * 86400,
                        _ => true,
                    };
                    ok && (search.is_empty() || e.name.to_lowercase().contains(&search))
                })
                .cloned()
                .collect();
            if entries.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Keine Aufnahmen gefunden").color(p.text_dim).size(16.0));
                    ui.label(RichText::new(if self.settings.auto_library { "Die automatische Ablage ist aktiv." } else { "Die automatische Ablage ist aus. Unter „Datei“ kannst du Bilder gezielt sichern." }).color(p.text_dim));
                    if ui.button("Bibliothek einrichten …").clicked() { self.dialogs.settings_tab = 3; self.dialogs.settings = true; }
                });
                return;
            }
            ui.label(RichText::new(format!("{} Aufnahmen", entries.len())).color(p.text_dim));
            let mut open: Option<std::path::PathBuf> = None;
            let mut delete: Option<std::path::PathBuf> = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    for e in &entries {
                        let (r, resp) = ui.allocate_exact_size(vec2(180.0, 156.0), Sense::click());
                        if ui.is_rect_visible(r) {
                            self.request_lib_thumb(e, ctx);
                        }
                        ui.painter().rect_filled(r, 6.0, if resp.hovered() { p.bg3 } else { p.bg2 });
                        let ir = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(164.0, 106.0));
                        ui.painter().rect_filled(ir, 2.0, p.bg0);
                        if let Some(t) = self.lib_thumbs.get(&e.base) {
                            let ts = t.size_vec2();
                            let k = (ir.width() / ts.x).min(ir.height() / ts.y);
                            ui.painter().image(t.id(), Rect::from_center_size(ir.center(), ts * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        if e.is_gif {
                            ui.painter().text(ir.left_top() + vec2(6.0, 10.0), egui::Align2::LEFT_CENTER, "GIF", egui::FontId::proportional(11.0), Color32::from_rgb(0xFF, 0xC8, 0x2E));
                        }
                        let name: String = e.name.chars().take(24).collect();
                        ui.painter().text(pos2(r.left() + 8.0, r.bottom() - 30.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(11.5), p.text);
                        ui.painter().text(
                            pos2(r.left() + 8.0, r.bottom() - 13.0),
                            egui::Align2::LEFT_CENTER,
                            format!("{} · {} KB", util::age_label(e.modified), e.size / 1024),
                            egui::FontId::proportional(10.5),
                            p.text_dim,
                        );
                        let resp = resp.on_hover_text(&e.name);
                        if resp.double_clicked() || resp.clicked() {
                            open = Some(e.base.clone());
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Im Editor öffnen").clicked() {
                                open = Some(e.base.clone());
                                ui.close_menu();
                            }
                            if ui.button("Im Explorer zeigen").clicked() {
                                util::open_in_explorer(&e.base);
                                ui.close_menu();
                            }
                            if ui.button("Löschen").clicked() {
                                delete = Some(e.base.clone());
                                ui.close_menu();
                            }
                        });
                    }
                });
            });
            if let Some(b) = open {
                self.open_path(b);
                self.page = Page::Editor;
            }
            if let Some(b) = delete {
                self.dialogs.confirm_delete = Some(b);
            }
        });
        if let Some(b) = self.dialogs.confirm_delete.clone() {
            let mut keep = true;
            egui::Window::new("Aufnahme löschen?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    let files = util::library_files(&b);
                    ui.label("Diese Dateien und offene Änderungen endgültig löschen?");
                    for p in &files {
                        ui.strong(p.file_name().unwrap_or_default().to_string_lossy());
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Löschen").color(Color32::WHITE))
                                    .fill(capture_red()),
                            )
                            .clicked()
                        {
                            self.remove_entry(&b, &files);
                            keep = false;
                        }
                        if ui.button("Abbrechen").clicked() {
                            keep = false;
                        }
                    });
                });
            if !keep {
                self.dialogs.confirm_delete = None;
            }
        }
    }

    fn request_lib_thumb(&mut self, e: &util::LibEntry, ctx: &Context) {
        if self.lib_in_flight >= 4 || self.lib_requested.contains(&e.base) {
            return;
        }
        self.lib_in_flight += 1;
        let generation = self.lib_generation;
        let wake = ctx.clone();
        self.lib_requested.insert(e.base.clone());
        let tx = self.tx.clone();
        let base = e.base.clone();
        std::thread::spawn(move || {
            let img = if base
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("scraft"))
            {
                util::load_project(&base)
                    .ok()
                    .map(|(i, o)| render::flatten(&i, &o))
            } else {
                image::open(&base).ok().map(|i| i.to_rgba8())
            };
            let _ = tx.send(Msg::LibThumb(
                generation,
                base,
                img.map(|img| util::thumb(&img, 240)),
            ));
            wake.request_repaint();
        });
    }

    // ------------------------------------------------------------------ GIF player

    pub fn gif_view(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let p = pal(self.dark);
        let Some(ci) = self.cur else { return };
        let id = self.docs[ci].id;
        let n = self.docs[ci].gif_frames.len();
        if n == 0 {
            return;
        }
        let gp = self.gif.entry(id).or_insert(GifPlay {
            frame: 0,
            playing: true,
            next: Instant::now(),
            tex: None,
            cut_from: 0,
            cut_to: n - 1,
        });
        gp.frame = gp.frame.min(n - 1);
        if gp.playing && (gp.tex.is_none() || Instant::now() >= gp.next) {
            if gp.tex.is_some() {
                gp.frame = (gp.frame + 1) % n;
            }
            let delay = self.docs[ci].gif_frames[gp.frame].1.max(2) as u64 * 10;
            gp.next = Instant::now() + Duration::from_millis(delay);
        }
        let f = gp.frame;
        if gp.tex.as_ref().map(|(k, _)| *k != f).unwrap_or(true) {
            let frame = &self.docs[ci].gif_frames[f].0;
            let limit = ctx.input(|i| i.max_texture_side as u32).min(8192);
            let img = if frame.width().max(frame.height()) > limit {
                util::to_color_image(&util::thumb(frame, limit))
            } else {
                util::to_color_image(frame)
            };
            match &mut gp.tex {
                Some((k, t)) => {
                    t.set(img, egui::TextureOptions::LINEAR);
                    *k = f;
                }
                None => {
                    gp.tex = Some((
                        f,
                        ctx.load_texture(format!("gif{}", id), img, egui::TextureOptions::LINEAR),
                    ))
                }
            }
        }
        let avail = ui.available_rect_before_wrap();
        let controls_h = 92.0;
        let area = Rect::from_min_max(avail.min, pos2(avail.max.x, avail.max.y - controls_h));
        let (w, h) = (self.docs[ci].w() as f32, self.docs[ci].h() as f32);
        let k = ((area.width() - 30.0) / w)
            .min((area.height() - 30.0) / h)
            .min(1.0);
        let ir = Rect::from_center_size(area.center(), vec2(w, h) * k);
        if let Some((_, t)) = &gp.tex {
            ui.painter().image(
                t.id(),
                ir,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.allocate_rect(area, Sense::hover());
        let mut extract = false;
        let mut save = false;
        let mut cut = false;
        egui::Frame::new()
            .fill(p.bg1)
            .inner_margin(egui::Margin::same(8))
            .corner_radius(6.0)
            .show(ui, |ui| {
                let gp = self.gif.get_mut(&id).unwrap();
                ui.horizontal(|ui| {
                    if ui
                        .button(if gp.playing {
                            "⏸ Pause"
                        } else {
                            "▶ Abspielen"
                        })
                        .clicked()
                    {
                        gp.playing = !gp.playing;
                    }
                    let mut fr = gp.frame + 1;
                    if ui
                        .add(egui::Slider::new(&mut fr, 1..=n).text(format!("Bild von {}", n)))
                        .changed()
                    {
                        gp.frame = fr - 1;
                        gp.playing = false;
                    }
                    let total: u32 = self.docs[ci].gif_frames.iter().map(|x| x.1 as u32).sum();
                    ui.label(format!("{:.1} s", total as f32 / 100.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Ausschneiden von");
                    let (mut from, mut to) = (gp.cut_from + 1, gp.cut_to + 1);
                    ui.add(egui::DragValue::new(&mut from).range(1..=n));
                    ui.label("bis");
                    ui.add(egui::DragValue::new(&mut to).range(1..=n));
                    (gp.cut_from, gp.cut_to) = (from - 1, to - 1);
                    if ui.button("✂ Bilder entfernen").clicked() {
                        cut = true;
                    }
                    ui.separator();
                    if ui.button("🖼 Dieses Bild im Editor öffnen").clicked() {
                        extract = true;
                    }
                    if ui.button("💾 GIF speichern unter …").clicked() {
                        save = true;
                    }
                });
            });
        if cut {
            self.remove_gif_frames(ci);
            return;
        }
        if extract {
            let img = (*self.docs[ci].gif_frames[f].0).clone();
            self.add_doc(
                img,
                Some(format!("{} – Bild {}", self.docs[ci].name, f + 1)),
            );
        }
        if save {
            self.save_as();
        }
    }

    fn remove_gif_frames(&mut self, ci: usize) {
        let d = &mut self.docs[ci];
        let Some(gp) = self.gif.get_mut(&d.id) else {
            return;
        };
        let (a, b) = (gp.cut_from.min(gp.cut_to), gp.cut_from.max(gp.cut_to));
        if b >= d.gif_frames.len() || b - a + 1 >= d.gif_frames.len() {
            self.set_status("Mindestens ein GIF-Bild muss erhalten bleiben.");
            return;
        }
        d.checkpoint();
        d.gif_frames.drain(a..=b);
        d.base = d.gif_frames[0].0.clone();
        d.touch_base();
        gp.playing = false;
        gp.frame = 0;
        gp.tex = None;
        gp.cut_from = 0;
        gp.cut_to = d.gif_frames.len() - 1;
        self.set_status("Bilder entfernt. GIF zum Behalten speichern.");
    }
}

fn style_label(tool: Tool, st: &Style) -> String {
    match tool {
        Tool::Eraser => format!("{} px", st.stroke as u32),
        Tool::CutOut => st.cut_edge.label().to_string(),
        Tool::MagicWand => format!("Tol. {}", st.tolerance as u32),
        Tool::Selection => match st.sel_shape {
            SelShape::Rect => "Rechteck".into(),
            SelShape::Ellipse => "Ellipse".into(),
            SelShape::Freehand => "Freihand".into(),
        },
        _ => tool.label().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use image::{Rgba, RgbaImage};

    #[test]
    fn gif_playback_starts_on_first_frame_and_cuts_restore_frames_delays_and_preview() {
        let mut app = App::create(0, Settings::default(), None, None);
        let frames = (1..=4)
            .map(|i| {
                (
                    RgbaImage::from_pixel(8, 8, Rgba([i, 0, 0, 255])),
                    i as u16 * 5,
                )
            })
            .collect();
        app.open_recording(frames, None);
        let id = app.docs[0].id;
        app.docs[0].saved_rev = app.docs[0].rev;
        let ctx = Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.canvas(ctx));
        assert_eq!(app.gif[&id].frame, 0);
        app.remove_gif_frames(0);
        assert!(!app.docs[0].dirty());
        assert_eq!(app.docs[0].gif_frames.len(), 4);
        let gp = app.gif.get_mut(&id).unwrap();
        (gp.cut_from, gp.cut_to) = (1, 0);
        app.remove_gif_frames(0);
        assert!(app.docs[0].dirty());
        assert!(app.gif[&id].tex.is_none() && !app.gif[&id].playing);
        assert_eq!(app.docs[0].base.get_pixel(0, 0).0[0], 3);
        assert_eq!(app.docs[0].gif_frames.len(), 2);
        assert_eq!(app.docs[0].gif_frames[0].1, 15);
        app.undo();
        assert_eq!(app.docs[0].gif_frames.len(), 4);
        assert!(!app.docs[0].dirty());
        assert_eq!(app.docs[0].base.get_pixel(0, 0).0[0], 1);
        app.redo();
        assert_eq!(app.docs[0].gif_frames.len(), 2);
        assert_eq!(app.docs[0].gif_frames[1].1, 20);
        assert_eq!(app.flattened().unwrap().get_pixel(0, 0).0[0], 3);
    }

    #[test]
    fn changing_a_step_sequence_updates_its_label_and_undo_restores_it() {
        let mut app = App::create(0, Settings::default(), None, None);
        app.add_doc(RgbaImage::new(32, 32), None);
        app.docs[0].objs.push(Obj {
            kind: ObjKind::Step {
                c: [12., 12.],
                label: "1".into(),
            },
            style: Style::default(),
        });
        app.selected = Some(0);
        app.apply_style(
            Tool::Step,
            Style {
                seq: SeqType::Upper,
                ..Default::default()
            },
        );
        assert!(matches!(&app.docs[0].objs[0].kind, ObjKind::Step { label, .. } if label == "A"));
        app.undo();
        assert!(matches!(&app.docs[0].objs[0].kind, ObjKind::Step { label, .. } if label == "1"));
    }

    #[test]
    fn resize_handles_thin_images_and_rejects_oversized_results_before_flattening() {
        assert_eq!(effects::proportional_size(1, 8000, 16000), (2, 16000));
        assert_eq!(effects::proportional_size(8000, 1, 1), (1, 1));
        assert_eq!(effects::scaled_size(1, 101, 50.), (1, 51));
        let mut app = App::create(0, Settings::default(), None, None);
        app.add_doc(RgbaImage::new(8, 8), None);
        assert!(!app.resize_image(65536, 65536));
        assert!(app.resize_image(8, 8));
        assert!(app.docs[0].undo.is_empty());
        assert!(app.resize_image(16, 16));
        assert_eq!(app.docs[0].base.dimensions(), (16, 16));
        app.undo();
        assert_eq!(app.docs[0].base.dimensions(), (8, 8));
    }
}
