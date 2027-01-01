//! The canvas: shows the document and turns mouse input into tool actions.

use crate::app::*;
use crate::doc::*;
use crate::effects;
use crate::render;
use crate::style::pal;
use egui::{pos2, vec2, Color32, Context, Pos2, Rect, Sense, Stroke, StrokeKind};
use image::RgbaImage;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_TEX: u32 = 8192;

impl App {
    pub fn canvas(&mut self, ctx: &Context) {
        let p = pal(self.dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.canvas))
            .show(ctx, |ui| {
                let Some(ci) = self.cur else {
                    self.empty_state(ui);
                    return;
                };
                if self.docs[ci].kind == DocKind::Gif {
                    self.gif_view(ui, ctx);
                    return;
                }
                let (resp, painter) =
                    ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
                let rect = resp.rect;
                self.canvas_rect = rect;
                let (w, h) = (self.docs[ci].w() as f32, self.docs[ci].h() as f32);
                if self.fit_pending {
                    self.fit_pending = false;
                    let z = ((rect.width() - 40.0) / w)
                        .min((rect.height() - 40.0) / h)
                        .clamp(0.001, 1.0);
                    self.zoom = z;
                    self.pan = (rect.size() - vec2(w, h) * z) / 2.0;
                }
                let tex_id = self.ensure_texture(ctx);
                let img_rect = Rect::from_min_size(rect.min + self.pan, vec2(w, h) * self.zoom);
                let painter = painter.with_clip_rect(rect);
                // drop shadow and transparency checker under the picture
                painter.rect_filled(
                    img_rect.translate(vec2(0.0, 3.0)).expand(2.0),
                    2.0,
                    Color32::from_black_alpha(70),
                );
                let checker = self.checker_tex(ctx);
                painter.image(
                    checker,
                    img_rect,
                    Rect::from_min_max(
                        pos2(0.0, 0.0),
                        pos2(img_rect.width() / 24.0, img_rect.height() / 24.0),
                    ),
                    Color32::WHITE,
                );
                if let Some(t) = tex_id {
                    painter.image(
                        t,
                        img_rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                self.canvas_input(ui, ctx, &resp, img_rect);
                self.draw_overlays(&painter, img_rect, resp.hover_pos());
                self.text_editor(ctx, img_rect);
            });
    }

    fn empty_state(&mut self, ui: &mut egui::Ui) {
        let p = pal(self.dark);
        ui.vertical_centered(|ui| {
            ui.add_space(((ui.available_height() - 140.0) * 0.5).max(0.0));
            ui.label(
                egui::RichText::new("Keine Aufnahme geöffnet")
                    .size(22.0)
                    .color(p.text),
            );
            let hint = if self.hotkey_ok && self.settings.hotkey != crate::capture::Hotkey::None {
                format!(
                    "Aufnahme mit „{}“ starten oder ein Bild hierher ziehen",
                    self.settings.hotkey.label()
                )
            } else {
                "Starten Sie eine Aufnahme oder ziehen Sie ein Bild hierher.".to_owned()
            };
            ui.label(egui::RichText::new(hint).color(p.text_dim));
            ui.add_space(12.0);
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("●  Neue Aufnahme")
                            .color(Color32::WHITE)
                            .size(15.0),
                    )
                    .fill(capture_red())
                    .corner_radius(14.0)
                    .min_size(vec2(170.0, 34.0)),
                )
                .clicked()
            {
                self.capture_open = true;
            }
            ui.add_space(6.0);
            if ui.button("Datei öffnen …").clicked() {
                self.open_dialog();
            }
        });
    }

    fn checker_tex(&mut self, ctx: &Context) -> egui::TextureId {
        if self.checker.is_none() {
            let mut img = egui::ColorImage::new([2, 2], Color32::WHITE);
            img.pixels[1] = Color32::from_gray(0xCC);
            img.pixels[2] = Color32::from_gray(0xCC);
            self.checker =
                Some(ctx.load_texture("checker", img, egui::TextureOptions::NEAREST_REPEAT));
        }
        self.checker.as_ref().unwrap().id()
    }

    fn active_obj(&self) -> Option<usize> {
        match self.drag {
            Drag::Create { idx, .. }
            | Drag::Move { idx, .. }
            | Drag::Handle { idx, .. }
            | Drag::Pen { idx } => Some(idx),
            _ => None,
        }
    }

    fn ensure_texture(&mut self, ctx: &Context) -> Option<egui::TextureId> {
        let ci = self.cur?;
        let active = self.active_obj();
        let d = &self.docs[ci];
        let need_base = match &self.base_cache {
            Some((id, br, _)) => *id != d.id || *br != d.base_rev,
            None => true,
        };
        if need_base {
            self.base_cache = Some((d.id, d.base_rev, Arc::new(render::to_pixmap(&d.base))));
        }
        let key = (d.id, d.rev, d.base_rev);
        if self.tex.is_some() && self.tex_key == key {
            return self.tex.as_ref().map(|t| t.id());
        }
        let base = self.base_cache.as_ref().unwrap().2.clone();
        let pm = match active {
            // Moving a cover can change the pixels sampled by earlier objects.
            Some(a) if a + 1 == d.objs.len() && !render::has_cover(&d.objs) => {
                let ok = matches!(&self.layer_cache, Some((id, i, seq, br, _)) if *id == d.id && *i == a && *seq == self.drag_seq && *br == d.base_rev);
                if !ok {
                    self.layer_cache = Some((
                        d.id,
                        a,
                        self.drag_seq,
                        d.base_rev,
                        render::render_doc(&base, &d.objs, Some(a)),
                    ));
                }
                let mut pm = self.layer_cache.as_ref().unwrap().4.clone();
                render::draw_obj(&mut pm, &d.objs[a], &base);
                pm
            }
            _ => render::render_doc(&base, &d.objs, None),
        };
        let maxd = pm.width().max(pm.height());
        let max_side = ctx.input(|i| i.max_texture_side as u32).min(MAX_TEX);
        let pm = if maxd > max_side {
            let k = max_side as f32 / maxd as f32;
            let (nw, nh) = (
                ((pm.width() as f32 * k) as u32).max(1),
                ((pm.height() as f32 * k) as u32).max(1),
            );
            let mut small = tiny_skia::Pixmap::new(nw, nh).unwrap();
            small.draw_pixmap(
                0,
                0,
                pm.as_ref(),
                &tiny_skia::PixmapPaint {
                    quality: tiny_skia::FilterQuality::Bilinear,
                    ..Default::default()
                },
                tiny_skia::Transform::from_scale(k, k),
                None,
            );
            self.tex_scale = k;
            small
        } else {
            self.tex_scale = 1.0;
            pm
        };
        let img = egui::ColorImage::from_rgba_premultiplied(
            [pm.width() as usize, pm.height() as usize],
            pm.data(),
        );
        match &mut self.tex {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture("canvas", img, egui::TextureOptions::LINEAR)),
        }
        self.tex_key = key;
        self.tex.as_ref().map(|t| t.id())
    }

    // ------------------------------------------------------------------ input

    fn canvas_input(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Context,
        resp: &egui::Response,
        img_rect: Rect,
    ) {
        let zoom = self.zoom;
        let to_img =
            move |p: Pos2| -> P { [(p.x - img_rect.min.x) / zoom, (p.y - img_rect.min.y) / zoom] };
        if resp.hovered() {
            let (zd, scroll, ptr) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if zd != 1.0 {
                if let Some(pp) = ptr {
                    self.zoom_at(zd, pp);
                }
            } else if scroll != egui::Vec2::ZERO {
                self.pan += scroll;
            }
        }
        let space = ui.input(|i| i.key_down(egui::Key::Space)) && !ctx.wants_keyboard_input();
        if resp.drag_started_by(egui::PointerButton::Middle)
            || (space && resp.drag_started_by(egui::PointerButton::Primary))
        {
            self.drag = Drag::Pan;
        }
        if let Drag::Pan = self.drag {
            self.pan += resp.drag_delta();
            if resp.drag_stopped() {
                self.drag = Drag::None;
            }
            return;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let origin = ui
                .input(|i| i.pointer.press_origin())
                .or(resp.interact_pointer_pos())
                .unwrap_or_default();
            self.on_press(to_img(origin), shift);
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            if let Some(pp) = resp.interact_pointer_pos() {
                self.on_drag(to_img(pp), shift);
            }
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            // The final movement and release can arrive in the same frame.
            if let Some(pp) = resp.interact_pointer_pos() {
                self.on_drag(to_img(pp), shift);
            }
            self.on_release();
        }
        if resp.double_clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                self.on_double_click(to_img(pp));
            }
        } else if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                self.on_click(to_img(pp), shift);
            }
        }
        if resp.secondary_clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                if let Some(i) = self.hit_test(to_img(pp)) {
                    self.select_obj(i);
                }
            }
        }
        // context menu on objects
        resp.context_menu(|ui| {
            let has_sel = self.selected.is_some();
            if ui
                .add_enabled(has_sel, egui::Button::new("Nach vorne"))
                .clicked()
            {
                self.reorder(true);
                ui.close_menu();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Nach hinten"))
                .clicked()
            {
                self.reorder(false);
                ui.close_menu();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Duplizieren"))
                .clicked()
            {
                self.duplicate_selected();
                ui.close_menu();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Als Favorit merken"))
                .clicked()
            {
                if let Some(o) = self
                    .selected
                    .and_then(|i| self.doc().and_then(|d| d.objs.get(i).cloned()))
                {
                    self.settings.favorites.push((o.tool(), o.style));
                    self.settings_dirty = true;
                }
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    has_sel || self.pixsel.is_some(),
                    egui::Button::new("Löschen"),
                )
                .clicked()
            {
                self.delete_selected();
                ui.close_menu();
            }
            ui.separator();
            if ui.button("Einfügen").clicked() {
                self.paste();
                ui.close_menu();
            }
            if ui.button("Alles kopieren").clicked() {
                self.copy_all();
                ui.close_menu();
            }
        });
        // cursor
        if resp.hovered() {
            let icon = match self.tool {
                Tool::Move => egui::CursorIcon::Move,
                Tool::Text => egui::CursorIcon::Text,
                Tool::Eraser => egui::CursorIcon::None,
                _ => egui::CursorIcon::Crosshair,
            };
            let over_obj = resp
                .hover_pos()
                .and_then(|hp| self.hit_test(to_img(hp)))
                .is_some();
            let icon = if over_obj && !self.tool.is_pixel_tool() {
                egui::CursorIcon::Move
            } else {
                icon
            };
            ctx.set_cursor_icon(if space { egui::CursorIcon::Grab } else { icon });
        }
    }

    pub fn hit_test(&self, p: P) -> Option<usize> {
        let d = self.doc()?;
        let tol = 4.0 / self.zoom;
        (0..d.objs.len()).rev().find(|&i| d.objs[i].hit(p, tol))
    }

    fn select_obj(&mut self, i: usize) {
        if self.selected != Some(i) {
            self.last_prop_edit = Instant::now() - Duration::from_secs(5);
        }
        self.clear_pixsel();
        self.selected = Some(i);
        if let Some(o) = self.doc().and_then(|d| d.objs.get(i)).cloned() {
            let t = o.tool();
            self.styles.insert(t, o.style.clone());
            if self.tool != Tool::Move && t != Tool::Move {
                self.tool = t;
            }
        }
    }

    fn push_obj(&mut self, kind: ObjKind, style: Style) -> usize {
        self.last_prop_edit = Instant::now() - Duration::from_secs(5);
        let d = self.doc_mut().unwrap();
        d.checkpoint();
        d.objs.push(Obj { kind, style });
        d.touch();
        let i = d.objs.len() - 1;
        self.selected = Some(i);
        self.drag_seq += 1;
        i
    }

    fn on_press(&mut self, p: P, shift: bool) {
        let Some(_) = self.doc() else { return };
        let tool = self.tool;
        let st = self.style();
        let tol = 7.0 / self.zoom;
        // keep editing when pressing on the edited object
        if let Some(e) = self.editing_text {
            if self.hit_test(p) != Some(e) {
                self.editing_text = None;
            }
        }
        if !tool.is_pixel_tool() {
            if let Some(i) = self.selected {
                let hs = self
                    .doc()
                    .and_then(|d| d.objs.get(i))
                    .map(|o| o.handles())
                    .unwrap_or_default();
                for (h, hp) in hs {
                    if (hp[0] - p[0]).abs() <= tol && (hp[1] - p[1]).abs() <= tol {
                        self.doc_mut().unwrap().checkpoint();
                        self.drag_seq += 1;
                        self.drag = Drag::Handle { idx: i, h };
                        return;
                    }
                }
            }
            if let Some(i) = self.hit_test(p) {
                self.select_obj(i);
                self.doc_mut().unwrap().checkpoint();
                self.drag_seq += 1;
                self.drag = Drag::Move { idx: i, last: p };
                return;
            }
        }
        match tool {
            Tool::Arrow => {
                let i = self.push_obj(ObjKind::Arrow { a: p, b: p }, st);
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Line => {
                let i = self.push_obj(ObjKind::Line { a: p, b: p }, st);
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Shape => {
                if st.shape == ShapeKind::Polygon && !self.poly.is_empty() {
                    return;
                }
                let i = self.push_obj(
                    ObjKind::Shape {
                        r: [p[0], p[1], p[0], p[1]],
                        pts: vec![],
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Highlight => {
                let i = self.push_obj(
                    ObjKind::Highlight {
                        r: [p[0], p[1], p[0], p[1]],
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Blur => {
                let i = self.push_obj(
                    ObjKind::Blur {
                        r: [p[0], p[1], p[0], p[1]],
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Magnify => {
                let i = self.push_obj(
                    ObjKind::Magnify {
                        r: [p[0], p[1], p[0], p[1]],
                        src: p,
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Simplify => {
                let i = self.push_obj(
                    ObjKind::Simplify {
                        r: [p[0], p[1], p[0], p[1]],
                        color: [255, 255, 255, 255],
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Text => {
                let i = self.push_obj(
                    ObjKind::Text {
                        r: [p[0], p[1], p[0], p[1]],
                        text: String::new(),
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Callout => {
                let i = self.push_obj(
                    ObjKind::Callout {
                        r: [p[0], p[1], p[0], p[1]],
                        tail: p,
                        text: String::new(),
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Stamp => {
                let i = self.push_obj(
                    ObjKind::Stamp {
                        r: [p[0], p[1], p[0], p[1]],
                    },
                    st,
                );
                self.drag = Drag::Create { idx: i, start: p };
            }
            Tool::Pen => {
                let i = self.push_obj(ObjKind::Pen { pts: vec![p] }, st);
                self.drag = Drag::Pen { idx: i };
            }
            Tool::Eraser => {
                let d = self.doc_mut().unwrap();
                d.checkpoint();
                erase_seg(Arc::make_mut(&mut d.base), p, p, st.stroke / 2.0);
                d.touch_base();
                self.drag = Drag::Eraser { last: p };
            }
            Tool::Crop => {
                if let Some(c) = self.crop {
                    let n = norm(c);
                    let (cx, cy) = ((n[0] + n[2]) / 2.0, (n[1] + n[3]) / 2.0);
                    let hs = [
                        [n[0], n[1]],
                        [cx, n[1]],
                        [n[2], n[1]],
                        [n[2], cy],
                        [n[2], n[3]],
                        [cx, n[3]],
                        [n[0], n[3]],
                        [n[0], cy],
                    ];
                    for (k, hp) in hs.iter().enumerate() {
                        if (hp[0] - p[0]).abs() <= tol * 1.5 && (hp[1] - p[1]).abs() <= tol * 1.5 {
                            self.drag = Drag::CropHandle { h: k as u8 };
                            return;
                        }
                    }
                }
                self.drag = Drag::Crop { start: p };
            }
            Tool::CutOut => {
                self.cut_preview = Some([p, p]);
                self.drag = Drag::CutOut { start: p };
            }
            Tool::Selection | Tool::MagicWand => {
                if let Some(ps) = &self.pixsel {
                    let (x, y) = (p[0] as i64, p[1] as i64);
                    if x >= 0
                        && y >= 0
                        && (x as u32) < ps.w
                        && (y as u32) < ps.h
                        && ps.mask[(y as u32 * ps.w + x as u32) as usize] > 0
                    {
                        self.float_selection(p);
                        return;
                    }
                }
                if tool == Tool::Selection {
                    if !shift {
                        self.clear_pixsel();
                    }
                    if st.sel_shape == SelShape::Freehand {
                        self.drag = Drag::Lasso { pts: vec![p] };
                    } else {
                        self.sel_preview = Some([p[0], p[1], p[0], p[1]]);
                        self.drag = Drag::Sel { start: p };
                    }
                }
            }
            _ => {
                self.selected = None;
            }
        }
    }

    fn on_drag(&mut self, p: P, shift: bool) {
        let tool = self.tool;
        let mut drag = std::mem::replace(&mut self.drag, Drag::None);
        let (dw, dh) = self
            .doc()
            .map(|d| (d.w() as f32, d.h() as f32))
            .unwrap_or((1.0, 1.0));
        match &mut drag {
            Drag::Create { idx, start } => {
                let (idx, start) = (*idx, *start);
                if let Some(d) = self.doc_mut() {
                    if let Some(o) = d.objs.get_mut(idx) {
                        match &mut o.kind {
                            ObjKind::Arrow { b, .. } | ObjKind::Line { b, .. } => {
                                *b = if shift { snap45(start, p) } else { p }
                            }
                            ObjKind::Magnify { r, src } => {
                                let e = if shift { square(start, p) } else { p };
                                *r = [start[0], start[1], e[0], e[1]];
                                *src = [(start[0] + e[0]) / 2.0, (start[1] + e[1]) / 2.0];
                            }
                            _ => {
                                let e = if shift { square(start, p) } else { p };
                                o.set_rect([start[0], start[1], e[0], e[1]]);
                                if let ObjKind::Callout { r, tail, .. } = &mut o.kind {
                                    let n = norm(*r);
                                    *tail = [n[0] + rw(n) * 0.2, n[3] + (rh(n) * 0.6).max(30.0)];
                                }
                            }
                        }
                        d.touch();
                    }
                }
            }
            Drag::Move { idx, last } => {
                let dv = [p[0] - last[0], p[1] - last[1]];
                *last = p;
                let idx = *idx;
                if let Some(d) = self.doc_mut() {
                    if let Some(o) = d.objs.get_mut(idx) {
                        o.translate(dv);
                        d.touch();
                    }
                }
            }
            Drag::Handle { idx, h } => {
                let (idx, h) = (*idx, *h);
                if let Some(d) = self.doc_mut() {
                    if let Some(o) = d.objs.get_mut(idx) {
                        let q = if shift {
                            match (&o.kind, h) {
                                (ObjKind::Arrow { a, .. } | ObjKind::Line { a, .. }, Handle::B) => {
                                    snap45(*a, p)
                                }
                                (ObjKind::Arrow { b, .. } | ObjKind::Line { b, .. }, Handle::A) => {
                                    snap45(*b, p)
                                }
                                _ => p,
                            }
                        } else {
                            p
                        };
                        o.drag_handle(h, q);
                        d.touch();
                    }
                }
            }
            Drag::Pen { idx } => {
                let idx = *idx;
                let zoom = self.zoom;
                if let Some(d) = self.doc_mut() {
                    if let Some(ObjKind::Pen { pts }) = d.objs.get_mut(idx).map(|o| &mut o.kind) {
                        let l = *pts.last().unwrap();
                        if shift {
                            // straight segment from the first point
                            let f = pts[0];
                            pts.clear();
                            pts.push(f);
                            pts.push(p);
                        } else if (l[0] - p[0]).abs() + (l[1] - p[1]).abs() > 1.0 / zoom {
                            pts.push(p);
                        }
                        d.touch();
                    }
                }
            }
            Drag::Eraser { last } => {
                let r = self.style().stroke / 2.0;
                let l = *last;
                *last = p;
                if let Some(d) = self.doc_mut() {
                    erase_seg(Arc::make_mut(&mut d.base), l, p, r);
                    d.touch_base();
                }
            }
            Drag::Crop { start } => {
                let q = [p[0].clamp(0.0, dw), p[1].clamp(0.0, dh)];
                let s = *start;
                self.crop = Some([s[0].clamp(0.0, dw), s[1].clamp(0.0, dh), q[0], q[1]]);
            }
            Drag::CropHandle { h } => {
                if let Some(c) = self.crop {
                    let mut n = norm(c);
                    let q = [p[0].clamp(0.0, dw), p[1].clamp(0.0, dh)];
                    match h {
                        0 => {
                            n[0] = q[0];
                            n[1] = q[1]
                        }
                        1 => n[1] = q[1],
                        2 => {
                            n[2] = q[0];
                            n[1] = q[1]
                        }
                        3 => n[2] = q[0],
                        4 => {
                            n[2] = q[0];
                            n[3] = q[1]
                        }
                        5 => n[3] = q[1],
                        6 => {
                            n[0] = q[0];
                            n[3] = q[1]
                        }
                        _ => n[0] = q[0],
                    }
                    self.crop = Some(n);
                }
            }
            Drag::CutOut { start } => {
                self.cut_preview = Some([*start, p]);
            }
            Drag::Sel { start } => {
                let e = if shift && tool == Tool::Selection {
                    square(*start, p)
                } else {
                    p
                };
                self.sel_preview = Some([start[0], start[1], e[0], e[1]]);
            }
            Drag::Lasso { pts } => {
                if let Some(l) = pts.last() {
                    if (l[0] - p[0]).abs() + (l[1] - p[1]).abs() > 2.0 / self.zoom {
                        pts.push(p);
                    }
                }
            }
            _ => {}
        }
        self.drag = drag;
        let _ = tool;
    }

    fn on_release(&mut self) {
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        let zoom = self.zoom;
        match drag {
            Drag::Create { idx, .. } => {
                let mut remove = false;
                let mut edit = false;
                if let Some(d) = self.doc_mut() {
                    if let Some(o) = d.objs.get_mut(idx) {
                        let small = 6.0 / zoom;
                        match &mut o.kind {
                            ObjKind::Arrow { a, b } | ObjKind::Line { a, b } => {
                                if (a[0] - b[0]).abs() < small && (a[1] - b[1]).abs() < small {
                                    remove = true;
                                }
                            }
                            ObjKind::Text { r, .. } => {
                                let n = norm(*r);
                                if rw(n) < 30.0 || rh(n) < 16.0 {
                                    let fh = render::pt_to_px(o.style.font_size) * 1.6
                                        + o.style.padding * 2.0;
                                    *r = [n[0], n[1], n[0] + (fh * 6.0).max(160.0), n[1] + fh];
                                } else {
                                    *r = n;
                                }
                                edit = true;
                            }
                            ObjKind::Callout { r, tail, .. } => {
                                let n = norm(*r);
                                if rw(n) < 30.0 || rh(n) < 20.0 {
                                    let fh = render::pt_to_px(o.style.font_size);
                                    let nr = [
                                        n[0],
                                        n[1],
                                        n[0] + (fh * 12.0).max(180.0),
                                        n[1] + (fh * 4.0).max(64.0),
                                    ];
                                    *r = nr;
                                    *tail = [nr[0] + rw(nr) * 0.2, nr[3] + 50.0];
                                } else {
                                    *r = n;
                                }
                                edit = true;
                            }
                            ObjKind::Stamp { r } => {
                                let n = norm(*r);
                                if rw(n) < 12.0 {
                                    *r = [n[0] - 32.0, n[1] - 32.0, n[0] + 32.0, n[1] + 32.0];
                                } else {
                                    *r = n;
                                }
                            }
                            ObjKind::Shape { r, .. }
                            | ObjKind::Highlight { r }
                            | ObjKind::Blur { r }
                            | ObjKind::Magnify { r, .. } => {
                                let n = norm(*r);
                                if rw(n) < small || rh(n) < small {
                                    remove = true;
                                } else {
                                    *r = n;
                                }
                            }
                            ObjKind::Simplify { r, .. } => {
                                let n = norm(*r);
                                if rw(n) < small || rh(n) < small {
                                    remove = true;
                                } else {
                                    *r = n;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if remove {
                    if let Some(d) = self.doc_mut() {
                        d.discard_change();
                    }
                    self.selected = None;
                } else {
                    // simplify takes the average colour of what it covers
                    if let (Some((_, _, base)), Some(d)) = (&self.base_cache, self.doc()) {
                        if let Some(ObjKind::Simplify { r, .. }) = d.objs.get(idx).map(|o| &o.kind)
                        {
                            let covered = render::has_cover(&d.objs)
                                .then(|| render::covered_source(base, &d.objs));
                            let avg = render::average_color(covered.as_ref().unwrap_or(base), *r);
                            let d = self.doc_mut().unwrap();
                            if let ObjKind::Simplify { color, .. } = &mut d.objs[idx].kind {
                                *color = avg;
                                d.touch();
                            }
                        }
                    }
                    if edit {
                        self.editing_text = Some(idx);
                        self.text_focus = false;
                    }
                }
            }
            Drag::Sel { .. } => {
                if let Some(r) = self.sel_preview.take() {
                    let n = norm(r);
                    if rw(n) > 2.0 && rh(n) > 2.0 {
                        let shape = self.style().sel_shape;
                        self.make_pixsel_shape(n, shape, &[]);
                    }
                }
            }
            Drag::Lasso { pts } => {
                if pts.len() > 2 {
                    self.make_pixsel_shape([0.0; 4], SelShape::Freehand, &pts);
                }
            }
            Drag::Crop { .. } | Drag::CropHandle { .. } => {
                if let Some(c) = self.crop {
                    let n = norm(c);
                    if rw(n) < 3.0 || rh(n) < 3.0 {
                        let (w, h) = self
                            .doc()
                            .map(|d| (d.w() as f32, d.h() as f32))
                            .unwrap_or((1.0, 1.0));
                        self.crop = Some([0.0, 0.0, w, h]);
                    } else {
                        self.crop = Some(n);
                    }
                }
            }
            Drag::CutOut { start } => {
                let end = self.cut_preview.take().map(|c| c[1]).unwrap_or(start);
                self.apply_cut_out(start, end);
            }
            _ => {}
        }
        self.last_prop_edit = Instant::now() - Duration::from_secs(5);
    }

    fn on_click(&mut self, p: P, shift: bool) {
        if self.doc().is_none() {
            return;
        }
        let tool = self.tool;
        let st = self.style();
        if let Some(e) = self.editing_text {
            if self.hit_test(p) != Some(e) {
                self.editing_text = None;
            }
        }
        if !tool.is_pixel_tool() {
            if let Some(i) = self.hit_test(p) {
                self.select_obj(i);
                return;
            }
        }
        match tool {
            Tool::Step => {
                let label = self.doc().unwrap().next_step_label(st.seq);
                self.push_obj(ObjKind::Step { c: p, label }, st);
            }
            Tool::Cursor => {
                self.push_obj(ObjKind::Cursor { p }, st);
            }
            Tool::Stamp => {
                self.push_obj(
                    ObjKind::Stamp {
                        r: [p[0] - 32.0, p[1] - 32.0, p[0] + 32.0, p[1] + 32.0],
                    },
                    st,
                );
            }
            Tool::Text => {
                let fh = render::pt_to_px(st.font_size) * 1.6 + st.padding * 2.0;
                let i = self.push_obj(
                    ObjKind::Text {
                        r: [p[0], p[1], p[0] + (fh * 6.0).max(160.0), p[1] + fh],
                        text: String::new(),
                    },
                    st,
                );
                self.editing_text = Some(i);
                self.text_focus = false;
            }
            Tool::Callout => {
                let fh = render::pt_to_px(st.font_size);
                let (w, h) = ((fh * 12.0).max(180.0), (fh * 4.0).max(64.0));
                let r = [p[0], p[1], p[0] + w, p[1] + h];
                let i = self.push_obj(
                    ObjKind::Callout {
                        r,
                        tail: [p[0] + w * 0.2, p[1] + h + 50.0],
                        text: String::new(),
                    },
                    st,
                );
                self.editing_text = Some(i);
                self.text_focus = false;
            }
            Tool::Shape if st.shape == ShapeKind::Polygon => {
                self.poly.push(p);
            }
            Tool::Fill => self.fill_at(p, st.fg, st.tolerance),
            Tool::MagicWand => self.wand_at(p, st.tolerance, shift),
            Tool::Selection => {
                self.clear_pixsel();
            }
            _ => {
                self.selected = None;
            }
        }
    }

    fn on_double_click(&mut self, p: P) {
        if !self.poly.is_empty() {
            self.finish_poly();
            return;
        }
        if let Some(i) = self.hit_test(p) {
            let is_text = self.doc().map(|d| d.objs[i].is_text()).unwrap_or(false);
            if is_text {
                self.select_obj(i);
                self.edit_existing_text(i);
            }
        } else {
            self.on_click(p, false);
        }
    }

    pub(crate) fn edit_existing_text(&mut self, i: usize) {
        if self.editing_text != Some(i) {
            self.drag_seq += 1;
            self.editing_text = Some(i);
            self.text_focus = false;
        }
    }

    pub fn finish_poly(&mut self) {
        if self.poly.len() >= 3 {
            let pts = std::mem::take(&mut self.poly);
            let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for q in &pts {
                r[0] = r[0].min(q[0]);
                r[1] = r[1].min(q[1]);
                r[2] = r[2].max(q[0]);
                r[3] = r[3].max(q[1]);
            }
            let st = self.styles.get(&Tool::Shape).cloned().unwrap_or_default();
            if self.doc().is_some() {
                self.push_obj(ObjKind::Shape { r, pts }, st);
            }
        }
        self.poly.clear();
    }

    pub fn reorder(&mut self, front: bool) {
        let Some(i) = self.selected else { return };
        let Some(d) = self.doc_mut() else { return };
        if i >= d.objs.len() || (front && i + 1 == d.objs.len()) || (!front && i == 0) {
            return;
        }
        d.checkpoint();
        let o = d.objs.remove(i);
        let ni = if front {
            d.objs.push(o);
            d.objs.len() - 1
        } else {
            d.objs.insert(0, o);
            0
        };
        d.touch();
        self.selected = Some(ni);
        if self.editing_text == Some(i) {
            self.editing_text = Some(ni);
        }
    }

    pub fn duplicate_selected(&mut self) {
        let Some(i) = self.selected else { return };
        let Some(d) = self.doc_mut() else { return };
        let Some(mut o) = d.objs.get(i).cloned() else {
            return;
        };
        d.checkpoint();
        o.translate([16.0, 16.0]);
        if let ObjKind::Step { label, .. } = &mut o.kind {
            *label = d.next_step_label(o.style.seq);
        }
        d.objs.push(o);
        d.touch();
        self.selected = Some(d.objs.len() - 1);
        self.editing_text = None;
        self.last_prop_edit = Instant::now() - Duration::from_secs(5);
    }

    // ------------------------------------------------------------------ pixel tools

    fn fill_at(&mut self, p: P, col: Col, tol: f32) {
        let Some(d) = self.doc_mut() else { return };
        let (x, y) = (p[0].floor() as i64, p[1].floor() as i64);
        if x < 0 || y < 0 || x >= d.w() as i64 || y >= d.h() as i64 {
            return;
        }
        let mask = effects::flood_mask(&d.base, x as u32, y as u32, tol);
        d.checkpoint();
        let img = Arc::make_mut(&mut d.base);
        for (px, m) in img.pixels_mut().zip(mask.iter()) {
            if *m {
                px.0 = col;
            }
        }
        d.touch_base();
    }

    fn wand_at(&mut self, p: P, tol: f32, add: bool) {
        let Some(d) = self.doc() else { return };
        let (x, y) = (p[0].floor() as i64, p[1].floor() as i64);
        if x < 0 || y < 0 || x >= d.w() as i64 || y >= d.h() as i64 {
            return;
        }
        let (w, h) = (d.w(), d.h());
        let m = effects::flood_mask(&d.base, x as u32, y as u32, tol);
        let mut mask: Vec<u8> = m.iter().map(|b| if *b { 255 } else { 0 }).collect();
        if add {
            if let Some(ps) = &self.pixsel {
                if ps.w == w && ps.h == h {
                    for (a, b) in mask.iter_mut().zip(ps.mask.iter()) {
                        *a = (*a).max(*b);
                    }
                }
            }
        }
        self.set_pixsel(mask, w, h, None, vec![]);
    }

    fn make_pixsel_shape(&mut self, r: R, shape: SelShape, pts: &[P]) {
        let Some(d) = self.doc() else { return };
        let (w, h) = (d.w(), d.h());
        let mut m = tiny_skia::Mask::new(w, h).unwrap();
        let path = match shape {
            SelShape::Rect => tiny_skia::Rect::from_ltrb(r[0], r[1], r[2], r[3])
                .map(tiny_skia::PathBuilder::from_rect),
            SelShape::Ellipse => tiny_skia::Rect::from_ltrb(r[0], r[1], r[2], r[3])
                .and_then(tiny_skia::PathBuilder::from_oval),
            SelShape::Freehand => {
                let mut pb = tiny_skia::PathBuilder::new();
                for (i, q) in pts.iter().enumerate() {
                    if i == 0 {
                        pb.move_to(q[0], q[1])
                    } else {
                        pb.line_to(q[0], q[1])
                    }
                }
                pb.close();
                pb.finish()
            }
        };
        let Some(path) = path else { return };
        m.fill_path(
            &path,
            tiny_skia::FillRule::Winding,
            false,
            tiny_skia::Transform::identity(),
        );
        let mask = m.data().to_vec();
        let outline = if shape == SelShape::Freehand {
            pts.to_vec()
        } else {
            vec![]
        };
        self.set_pixsel(
            mask,
            w,
            h,
            if shape == SelShape::Rect {
                Some(r)
            } else {
                None
            },
            outline,
        );
    }

    fn set_pixsel(&mut self, mask: Vec<u8>, w: u32, h: u32, rect: Option<R>, outline: Vec<P>) {
        let mut bb = [u32::MAX, u32::MAX, 0u32, 0u32];
        let mut any = false;
        for y in 0..h {
            let row = &mask[(y * w) as usize..((y + 1) * w) as usize];
            if let Some(first) = row.iter().position(|v| *v > 0) {
                let last = row.iter().rposition(|v| *v > 0).unwrap();
                any = true;
                bb[0] = bb[0].min(first as u32);
                bb[2] = bb[2].max(last as u32 + 1);
                bb[1] = bb[1].min(y);
                bb[3] = bb[3].max(y + 1);
            }
        }
        if !any {
            self.clear_pixsel();
            return;
        }
        self.pixsel = Some(PixSel {
            mask,
            w,
            h,
            bbox: bb,
            outline,
            closed_rect: rect,
        });
        self.pixsel_tex = None;
        self.selected = None;
    }

    pub fn select_all_pixels(&mut self) {
        let Some(d) = self.doc() else { return };
        if d.kind != DocKind::Image {
            return;
        }
        let (w, h) = (d.w(), d.h());
        if self.tool != Tool::Selection && self.tool != Tool::MagicWand {
            self.set_tool(Tool::Selection);
        }
        self.set_pixsel(
            vec![255; (w * h) as usize],
            w,
            h,
            Some([0.0, 0.0, w as f32, h as f32]),
            vec![],
        );
    }

    pub(crate) fn selection_overlaps_objects(&self) -> bool {
        let (Some(ps), Some(d)) = (&self.pixsel, self.doc()) else {
            return false;
        };
        let [x0, y0, x1, y1] = ps.bbox.map(|v| v as f32);
        d.objs.iter().any(|o| {
            let [l, t, r, b] = o.bounds();
            let pad = if o.style.shadow { 10. } else { 0. };
            l - pad < x1 && t - pad < y1 && r + pad > x0 && b + pad > y0
        })
    }

    fn pixsel_image(&self) -> Option<(RgbaImage, [u32; 4])> {
        let ps = self.pixsel.as_ref()?;
        let d = self.doc()?;
        if (ps.w, ps.h) != d.base.dimensions() {
            return None;
        }
        // Even Ctrl+A followed by Ctrl+C must include covers and other annotations.
        let flat = (!d.objs.is_empty()).then(|| render::flatten(&d.base, &d.objs));
        let source = flat.as_ref().unwrap_or(&d.base);
        let [x0, y0, x1, y1] = ps.bbox;
        let mut out = RgbaImage::new(x1 - x0, y1 - y0);
        for y in y0..y1 {
            for x in x0..x1 {
                let m = ps.mask[(y * ps.w + x) as usize];
                if m > 0 && x < d.w() && y < d.h() {
                    let mut px = *source.get_pixel(x, y);
                    px.0[3] = (px.0[3] as u32 * m as u32 / 255) as u8;
                    if px.0[3] == 0 {
                        px.0 = [0; 4];
                    }
                    out.put_pixel(x - x0, y - y0, px);
                }
            }
        }
        Some((out, ps.bbox))
    }

    pub fn delete_pixsel(&mut self) {
        let merge = self.selection_overlaps_objects();
        let Some(ps) = self.pixsel.take() else { return };
        self.pixsel_tex = None;
        let Some(d) = self.doc_mut() else { return };
        if ps.w != d.w() || ps.h != d.h() {
            return;
        }
        d.checkpoint();
        if merge {
            d.base = Arc::new(render::flatten(&d.base, &d.objs));
            d.objs.clear();
        }
        let img = Arc::make_mut(&mut d.base);
        for (px, m) in img.pixels_mut().zip(ps.mask.iter()) {
            if *m > 0 {
                px.0[3] = (px.0[3] as u32 * (255 - *m as u32) / 255) as u8;
                if px.0[3] == 0 {
                    px.0 = [0; 4];
                }
            }
        }
        d.touch_base();
    }

    fn image_to_copy(&self) -> Option<RgbaImage> {
        if self.pixsel.is_some() {
            return self.pixsel_image().map(|(img, _)| img);
        }
        let d = self.doc()?;
        if let Some(i) = self.selected {
            if let Some(ObjKind::Image { r, .. }) = d.objs.get(i).map(|o| &o.kind) {
                // A pasted image can extend outside the canvas or be covered by
                // a later object. Never copy its uncropped, unredacted source.
                let [l, t, r, b] = norm(*r);
                let (x0, y0) = (l.floor() as u32, t.floor() as u32);
                let (x1, y1) = ((r.ceil() as u32).min(d.w()), (b.ceil() as u32).min(d.h()));
                if x0 >= x1 || y0 >= y1 {
                    return None;
                }
                let flat = self.flattened()?;
                return Some(image::imageops::crop_imm(&flat, x0, y0, x1 - x0, y1 - y0).to_image());
            }
        }
        self.flattened()
    }

    pub fn copy_selection_or_all(&mut self) {
        if let Some(img) = self.image_to_copy() {
            self.copy_image(&img);
        }
    }

    pub fn cut_selection(&mut self) {
        self.cut_selection_with(Self::copy_image);
    }

    fn cut_selection_with(&mut self, copy: impl FnOnce(&mut Self, &RgbaImage) -> bool) {
        if self.pixsel.is_none() && self.selected.is_none() {
            return;
        }
        if let Some(img) = self.image_to_copy() {
            if !copy(self, &img) {
                return;
            }
            self.delete_selected();
        }
    }

    pub fn crop_to_selection(&mut self) {
        let Some(ps) = &self.pixsel else { return };
        let [x0, y0, x1, y1] = ps.bbox;
        self.crop = Some([x0 as f32, y0 as f32, x1 as f32, y1 as f32]);
        self.apply_crop();
        self.crop = None;
        self.clear_pixsel();
    }

    /// Lifts the selected pixels out of the image into a movable object.
    fn float_selection(&mut self, p: P) {
        let Some((img, bb)) = self.pixsel_image() else {
            return;
        };
        self.delete_pixsel();
        let d = self.doc_mut().unwrap();
        d.objs.push(Obj {
            kind: ObjKind::Image {
                r: [bb[0] as f32, bb[1] as f32, bb[2] as f32, bb[3] as f32],
                img: SImg(Arc::new(img)),
            },
            style: Style {
                shadow: false,
                ..Default::default()
            },
        });
        let i = d.objs.len() - 1;
        self.set_tool(Tool::Move);
        self.selected = Some(i);
        self.drag_seq += 1;
        self.drag = Drag::Move { idx: i, last: p };
    }

    pub fn apply_crop(&mut self) {
        let Some(c) = self.crop else { return };
        let Some(d) = self.doc_mut() else { return };
        let n = norm(c);
        let x0 = n[0].max(0.0).round() as u32;
        let y0 = n[1].max(0.0).round() as u32;
        let x1 = (n[2].round() as u32).min(d.w());
        let y1 = (n[3].round() as u32).min(d.h());
        if x1 <= x0 || y1 <= y0 || (x0 == 0 && y0 == 0 && x1 == d.w() && y1 == d.h()) {
            return;
        }
        d.checkpoint();
        d.base = Arc::new(image::imageops::crop_imm(&*d.base, x0, y0, x1 - x0, y1 - y0).to_image());
        for o in d.objs.iter_mut() {
            o.translate([-(x0 as f32), -(y0 as f32)]);
        }
        d.touch_base();
        let (w, h) = (d.w() as f32, d.h() as f32);
        self.crop = Some([0.0, 0.0, w, h]);
        self.fit_pending = true;
        self.set_status("Zugeschnitten");
    }

    fn apply_cut_out(&mut self, a: P, b: P) {
        let edge = self.style().cut_edge;
        let Some(d) = self.doc_mut() else { return };
        let (dx, dy) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
        if dx.max(dy) < 3.0 {
            return;
        }
        // dragging downwards removes a horizontal band (rows), sideways a vertical one
        let horizontal = dy >= dx;
        let (s, e) = if horizontal {
            (a[1].min(b[1]), a[1].max(b[1]))
        } else {
            (a[0].min(b[0]), a[0].max(b[0]))
        };
        let limit = if horizontal { d.h() } else { d.w() };
        let s = (s as u32).min(limit);
        let e = (e as u32).min(limit);
        if s >= e || e - s == limit {
            return;
        }
        d.checkpoint();
        let flat = render::flatten(&d.base, &d.objs);
        d.base = Arc::new(effects::cut_out(&flat, horizontal, s, e, edge));
        d.objs.clear();
        d.touch_base();
        self.selected = None;
        self.fit_pending = true;
    }

    // ------------------------------------------------------------------ overlays

    fn draw_overlays(&mut self, painter: &egui::Painter, img_rect: Rect, hover: Option<Pos2>) {
        let zoom = self.zoom;
        let to_scr = |q: P| pos2(img_rect.min.x + q[0] * zoom, img_rect.min.y + q[1] * zoom);
        let to_rect = |r: R| {
            let n = norm(r);
            Rect::from_min_max(to_scr([n[0], n[1]]), to_scr([n[2], n[3]]))
        };
        let acc = accent();
        let dashed = |painter: &egui::Painter, r: Rect, col: Color32| {
            let pts = vec![
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            painter.extend(egui::Shape::dashed_line(
                &pts,
                Stroke::new(1.0_f32, Color32::BLACK),
                5.0,
                5.0,
            ));
            painter.extend(egui::Shape::dashed_line_with_offset(
                &pts,
                Stroke::new(1.0_f32, col),
                &[5.0],
                &[5.0],
                5.0,
            ));
        };
        // hover outline
        if let Some(hp) = hover {
            if !self.tool.is_pixel_tool() && matches!(self.drag, Drag::None) {
                let ip = [
                    (hp.x - img_rect.min.x) / zoom,
                    (hp.y - img_rect.min.y) / zoom,
                ];
                if let Some(i) = self.hit_test(ip) {
                    if Some(i) != self.selected {
                        if let Some(o) = self.doc().and_then(|d| d.objs.get(i)) {
                            painter.rect_stroke(
                                to_rect(o.bounds()),
                                2.0,
                                Stroke::new(1.0_f32, acc.gamma_multiply(0.7)),
                                StrokeKind::Middle,
                            );
                        }
                    }
                }
            }
        }
        // selected object
        if let Some(i) = self.selected {
            if let Some(o) = self.doc().and_then(|d| d.objs.get(i)) {
                if !matches!(o.kind, ObjKind::Arrow { .. } | ObjKind::Line { .. }) {
                    dashed(painter, to_rect(o.bounds()), acc);
                }
                for (h, hp) in o.handles() {
                    let c = to_scr(hp);
                    match h {
                        Handle::Tail | Handle::Src => {
                            painter.circle_filled(c, 6.0, Color32::from_rgb(0xFF, 0xC8, 0x2E));
                            painter.circle_stroke(c, 6.0, Stroke::new(1.0_f32, Color32::BLACK));
                        }
                        Handle::A | Handle::B => {
                            painter.circle_filled(c, 5.5, Color32::WHITE);
                            painter.circle_stroke(c, 5.5, Stroke::new(1.5_f32, acc));
                        }
                        _ => {
                            let r = Rect::from_center_size(c, vec2(9.0, 9.0));
                            painter.rect_filled(r, 1.0, Color32::WHITE);
                            painter.rect_stroke(
                                r,
                                1.0,
                                Stroke::new(1.5_f32, acc),
                                StrokeKind::Middle,
                            );
                        }
                    }
                }
            }
        }
        // crop
        if self.tool == Tool::Crop {
            if let Some(c) = self.crop {
                let cr = to_rect(c);
                let dim = Color32::from_black_alpha(140);
                painter.rect_filled(
                    Rect::from_min_max(img_rect.min, pos2(img_rect.max.x, cr.min.y)),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(pos2(img_rect.min.x, cr.max.y), img_rect.max),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(pos2(img_rect.min.x, cr.min.y), pos2(cr.min.x, cr.max.y)),
                    0.0,
                    dim,
                );
                painter.rect_filled(
                    Rect::from_min_max(pos2(cr.max.x, cr.min.y), pos2(img_rect.max.x, cr.max.y)),
                    0.0,
                    dim,
                );
                painter.rect_stroke(
                    cr,
                    0.0,
                    Stroke::new(1.5_f32, Color32::WHITE),
                    StrokeKind::Middle,
                );
                // rule of thirds
                for k in 1..3 {
                    let x = cr.left() + cr.width() * k as f32 / 3.0;
                    let y = cr.top() + cr.height() * k as f32 / 3.0;
                    painter.line_segment(
                        [pos2(x, cr.top()), pos2(x, cr.bottom())],
                        Stroke::new(0.5_f32, Color32::from_white_alpha(90)),
                    );
                    painter.line_segment(
                        [pos2(cr.left(), y), pos2(cr.right(), y)],
                        Stroke::new(0.5_f32, Color32::from_white_alpha(90)),
                    );
                }
                let (cx, cy) = (cr.center().x, cr.center().y);
                for hp in [
                    cr.left_top(),
                    pos2(cx, cr.top()),
                    cr.right_top(),
                    pos2(cr.right(), cy),
                    cr.right_bottom(),
                    pos2(cx, cr.bottom()),
                    cr.left_bottom(),
                    pos2(cr.left(), cy),
                ] {
                    painter.rect_filled(
                        Rect::from_center_size(hp, vec2(10.0, 10.0)),
                        2.0,
                        Color32::WHITE,
                    );
                }
                let n = norm(c);
                let label = format!(
                    "{} × {}  ·  Eingabe = zuschneiden",
                    rw(n).round(),
                    rh(n).round()
                );
                painter.text(
                    pos2(cr.left() + 4.0, cr.top() - 4.0),
                    egui::Align2::LEFT_BOTTOM,
                    label,
                    egui::FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }
        }
        // cut-out band
        if let Some([a, b]) = self.cut_preview {
            let horizontal = (b[1] - a[1]).abs() >= (b[0] - a[0]).abs();
            let band = if horizontal {
                Rect::from_min_max(
                    pos2(img_rect.left(), to_scr(a).y.min(to_scr(b).y)),
                    pos2(img_rect.right(), to_scr(a).y.max(to_scr(b).y)),
                )
            } else {
                Rect::from_min_max(
                    pos2(to_scr(a).x.min(to_scr(b).x), img_rect.top()),
                    pos2(to_scr(a).x.max(to_scr(b).x), img_rect.bottom()),
                )
            };
            painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(232, 61, 48, 70));
            dashed(painter, band, Color32::from_rgb(232, 61, 48));
        }
        // selection preview
        if let Some(r) = self.sel_preview {
            let rr = to_rect(r);
            if self.style().sel_shape == SelShape::Ellipse {
                painter.add(egui::Shape::ellipse_stroke(
                    rr.center(),
                    rr.size() / 2.0,
                    Stroke::new(1.0_f32, Color32::WHITE),
                ));
            }
            dashed(painter, rr, Color32::WHITE);
        }
        if let Drag::Lasso { pts } = &self.drag {
            let v: Vec<Pos2> = pts.iter().map(|q| to_scr(*q)).collect();
            painter.add(egui::Shape::line(v, Stroke::new(1.5_f32, Color32::WHITE)));
        }
        if !self.poly.is_empty() {
            let mut v: Vec<Pos2> = self.poly.iter().map(|q| to_scr(*q)).collect();
            if let Some(hp) = hover {
                v.push(hp);
            }
            painter.add(egui::Shape::line(v.clone(), Stroke::new(1.5_f32, acc)));
            for q in &v {
                painter.circle_filled(*q, 3.0, acc);
            }
        }
        // pixel selection
        if let Some(ps) = &self.pixsel {
            if self.pixsel_tex.is_none() {
                let [x0, y0, x1, y1] = ps.bbox;
                let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
                let max_side = 2048usize;
                let step = w.max(h).div_ceil(max_side).max(1);
                let (tw, th) = (w.div_ceil(step), h.div_ceil(step));
                let mut img = egui::ColorImage::new([tw.max(1), th.max(1)], Color32::TRANSPARENT);
                for ty in 0..th {
                    for tx in 0..tw {
                        let (x, y) = (x0 as usize + tx * step, y0 as usize + ty * step);
                        if ps.mask[y * ps.w as usize + x] > 0 {
                            img.pixels[ty * tw + tx] =
                                Color32::from_rgba_unmultiplied(6, 153, 239, 70);
                        }
                    }
                }
                let tex = painter
                    .ctx()
                    .load_texture("pixsel", img, egui::TextureOptions::NEAREST);
                self.pixsel_tex = Some(tex);
            }
            let bb = Rect::from_min_max(
                to_scr([ps.bbox[0] as f32, ps.bbox[1] as f32]),
                to_scr([ps.bbox[2] as f32, ps.bbox[3] as f32]),
            );
            if ps.closed_rect.is_none() {
                if let Some(t) = &self.pixsel_tex {
                    painter.image(
                        t.id(),
                        bb,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
            if !ps.outline.is_empty() {
                let mut v: Vec<Pos2> = ps.outline.iter().map(|q| to_scr(*q)).collect();
                v.push(v[0]);
                painter.extend(egui::Shape::dashed_line(
                    &v,
                    Stroke::new(1.0_f32, Color32::WHITE),
                    4.0,
                    4.0,
                ));
            }
            dashed(painter, bb, Color32::WHITE);
        }
        // eraser brush outline
        if self.tool == Tool::Eraser {
            if let Some(hp) = hover {
                let r = self.style().stroke / 2.0 * zoom;
                painter.circle_stroke(hp, r, Stroke::new(1.0_f32, Color32::BLACK));
                if r > 1.0 {
                    painter.circle_stroke(hp, r - 1.0, Stroke::new(1.0_f32, Color32::WHITE));
                }
            }
        }
    }

    fn text_editor(&mut self, ctx: &Context, img_rect: Rect) {
        let Some(i) = self.editing_text else { return };
        let Some(o) = self.doc().and_then(|d| d.objs.get(i)).cloned() else {
            self.editing_text = None;
            return;
        };
        let Some(r) = o.rect() else { return };
        let n = norm(r);
        let pos = pos2(
            img_rect.min.x + n[0] * self.zoom,
            img_rect.min.y + n[3] * self.zoom + 8.0,
        );
        let mut text = match &o.kind {
            ObjKind::Text { text, .. } | ObjKind::Callout { text, .. } => text.clone(),
            _ => return,
        };
        let before = text.clone();
        let mut done = false;
        let want_focus = !self.text_focus;
        // Isolate cursor and text undo history for each edit session. The
        // document checkpoint is only needed when the user actually types.
        let session = egui::Id::new(("text_edit", self.doc().unwrap().id, i, self.drag_seq));
        egui::Area::new(session)
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new("Text").size(11.0));
                    let te = egui::TextEdit::multiline(&mut text)
                        .return_key(egui::KeyboardShortcut::new(
                            egui::Modifiers::SHIFT,
                            egui::Key::Enter,
                        ))
                        .desired_width((rw(n) * self.zoom).clamp(220.0, 460.0))
                        .desired_rows(2)
                        .hint_text("Text eingeben …");
                    let resp = ui.add(te);
                    if want_focus {
                        resp.request_focus();
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Fertig").clicked() {
                            done = true;
                        }
                        ui.label(
                            egui::RichText::new("Umschalt+Eingabe = neue Zeile")
                                .size(10.5)
                                .weak(),
                        );
                    });
                    if resp.has_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift)
                    {
                        done = true;
                    }
                });
            });
        self.text_focus = true;
        if text != before {
            if let Some(d) = self.doc_mut() {
                let first_change = ctx.data_mut(|data| {
                    let id = egui::Id::new("last_text_change");
                    let first = data.get_temp::<egui::Id>(id) != Some(session);
                    data.insert_temp(id, session);
                    first
                });
                let just_created = before.is_empty()
                    && d.undo.last().is_some_and(|s| s.objs.len() == i)
                    && d.dirty()
                    && d.redo.is_empty();
                if first_change && !just_created {
                    d.checkpoint();
                }
                if let Some(t) = d.objs.get_mut(i).and_then(|o| o.text_mut()) {
                    *t = text;
                }
                d.touch();
            }
        }
        if done {
            self.editing_text = None;
        }
    }
}

fn snap45(a: P, b: P) -> P {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    let ang = dy.atan2(dx);
    let step = std::f32::consts::FRAC_PI_4;
    let s = (ang / step).round() * step;
    [a[0] + s.cos() * len, a[1] + s.sin() * len]
}

fn square(a: P, b: P) -> P {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let m = dx.abs().max(dy.abs());
    [a[0] + m * dx.signum(), a[1] + m * dy.signum()]
}

fn erase_seg(img: &mut RgbaImage, a: P, b: P, r: f32) {
    let r = r.max(0.5);
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let steps = ((len / (r * 0.4)).ceil() as usize).max(1);
    let (w, h) = (img.width() as i32, img.height() as i32);
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let (cx, cy) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        let (x0, x1) = (
            ((cx - r).floor() as i32).max(0),
            ((cx + r).ceil() as i32).min(w - 1),
        );
        let (y0, y1) = (
            ((cy - r).floor() as i32).max(0),
            ((cy + r).ceil() as i32).min(h - 1),
        );
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d <= r {
                    img.get_pixel_mut(x as u32, y as u32).0 = [0; 4];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn editor() -> App {
        let mut app = App::create(0, Settings::default(), None, None);
        app.add_doc(
            RgbaImage::from_pixel(96, 64, image::Rgba([210, 80, 65, 255])),
            None,
        );
        app
    }

    fn cover(app: &mut App) {
        app.push_obj(
            ObjKind::Blur {
                r: [4., 4., 32., 24.],
            },
            Style {
                blur: BlurKind::Solid,
                bg: [0; 4],
                opacity: 7,
                ..Default::default()
            },
        );
    }

    #[test]
    fn copy_cut_and_move_use_visible_pixels_and_restore_objects_on_undo() {
        let mut app = editor();
        cover(&mut app);
        let before = app.flattened().unwrap();
        app.select_all_pixels();
        assert_eq!(app.image_to_copy().unwrap(), before);
        app.make_pixsel_shape([6., 6., 20., 16.], SelShape::Rect, &[]);
        let pixels = app.image_to_copy().unwrap();
        assert_eq!(pixels.dimensions(), (14, 10));
        assert!(pixels.pixels().all(|p| p.0 == [0, 0, 0, 255]));
        let rev = app.doc().unwrap().rev;
        app.cut_selection_with(|_, _| false);
        assert_eq!(app.doc().unwrap().rev, rev);
        assert!(app.pixsel.is_some());
        app.cut_selection_with(|_, img| img == &pixels);
        assert_eq!(app.flattened().unwrap().get_pixel(7, 7).0, [0; 4]);
        app.undo();
        assert_eq!(app.doc().unwrap().objs.len(), 1);
        assert_eq!(app.flattened().unwrap(), before);
        app.make_pixsel_shape([6., 6., 20., 16.], SelShape::Rect, &[]);
        app.on_press([8., 8.], false);
        app.on_drag([48., 8.], false);
        app.on_release();
        assert_eq!(app.flattened().unwrap().get_pixel(48, 8).0, [0, 0, 0, 255]);
        assert_eq!(app.flattened().unwrap().get_pixel(8, 8).0, [0; 4]);
        app.undo();
        assert_eq!(app.flattened().unwrap(), before);
    }

    #[test]
    fn selected_pasted_picture_is_clipped_and_failed_cut_keeps_it() {
        let mut app = editor();
        let idx = app.push_obj(
            ObjKind::Image {
                r: [-4., 0., 40., 24.],
                img: SImg(Arc::new(RgbaImage::from_pixel(
                    44,
                    24,
                    image::Rgba([2, 4, 6, 255]),
                ))),
            },
            Style {
                shadow: false,
                ..Default::default()
            },
        );
        cover(&mut app);
        app.select_obj(idx);
        let copy = app.image_to_copy().unwrap();
        assert_eq!(copy.dimensions(), (40, 24));
        assert_eq!(copy.get_pixel(7, 7).0, [0, 0, 0, 255]);
        assert_eq!(copy.get_pixel(39, 7).0, [2, 4, 6, 255]);
        app.cut_selection_with(|_, _| false);
        assert_eq!(app.doc().unwrap().objs.len(), 2);
        app.cut_selection_with(|_, _| true);
        assert_eq!(app.doc().unwrap().objs.len(), 1);
        app.undo();
        assert_eq!(app.doc().unwrap().objs.len(), 2);
    }

    #[test]
    fn wand_can_crop_one_pixel_and_invalid_strips_leave_objects_editable() {
        let mut app = editor();
        Arc::make_mut(&mut app.doc_mut().unwrap().base).put_pixel(
            70,
            50,
            image::Rgba([7, 6, 5, 255]),
        );
        cover(&mut app);
        app.set_tool(Tool::CutOut);
        let rev = app.doc().unwrap().rev;
        for (start, end) in [
            ([-10., 2.], [-1., 2.]),
            ([1., -8.], [1., 80.]),
            ([100., 2.], [140., 2.]),
        ] {
            app.apply_cut_out(start, end);
        }
        assert_eq!(app.doc().unwrap().rev, rev);
        assert_eq!(app.doc().unwrap().objs.len(), 1);
        app.set_tool(Tool::MagicWand);
        app.wand_at([70., 50.], 0., false);
        app.delete_pixsel();
        assert_eq!(app.doc().unwrap().objs.len(), 1);
        app.undo();
        app.wand_at([70., 50.], 0., false);
        app.crop_to_selection();
        assert_eq!(app.doc().unwrap().base.dimensions(), (1, 1));
        assert_eq!(app.doc().unwrap().base.get_pixel(0, 0).0, [7, 6, 5, 255]);
        app.undo();
        assert_eq!(app.doc().unwrap().base.dimensions(), (96, 64));
    }

    #[test]
    fn editor_drag_uses_the_release_position_and_undo_restores_the_original() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        let mut app = editor();
        app.set_tool(Tool::Arrow);
        let ctx = Context::default();
        let mut frame = |events: Vec<Event>| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 300.))),
                    events,
                    ..Default::default()
                },
                |ctx| app.canvas(ctx),
            );
        };
        let start = pos2(162., 128.);
        let end = pos2(222., 158.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![]);
        frame(vec![Event::PointerMoved(start), button(start, true)]);
        frame(vec![Event::PointerMoved(pos2(190., 140.))]);
        frame(vec![Event::PointerMoved(end), button(end, false)]);
        let ObjKind::Arrow { a, b } = app.doc().unwrap().objs[0].kind else {
            panic!()
        };
        assert_eq!([b[0] - a[0], b[1] - a[1]], [60., 30.]);
        app.undo();
        assert!(app.doc().unwrap().objs.is_empty());
        app.redo();
        assert_eq!(app.doc().unwrap().objs.len(), 1);
    }

    #[test]
    fn text_reedit_preserves_cursor_line_breaks_and_forms_one_undo_step() {
        use egui::{Event, Key, Modifiers, RawInput};
        let mut app = editor();
        let idx = app.push_obj(
            ObjKind::Text {
                r: [4., 4., 90., 32.],
                text: "Grüße".into(),
            },
            Style::default(),
        );
        app.edit_existing_text(idx);
        let ctx = Context::default();
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let frame = |app: &mut App, events: Vec<Event>, modifiers: Modifiers| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.))),
                    events,
                    modifiers,
                    ..Default::default()
                },
                |ctx| app.canvas(ctx),
            );
        };
        let none = Modifiers::NONE;
        frame(&mut app, vec![], none);
        frame(&mut app, vec![key(Key::Home, none)], none);
        frame(&mut app, vec![Event::Text("Test".into())], none);
        frame(
            &mut app,
            vec![key(Key::Enter, Modifiers::SHIFT)],
            Modifiers::SHIFT,
        );
        assert_eq!(app.editing_text, Some(idx));
        frame(&mut app, vec![key(Key::Enter, none)], none);
        assert_eq!(app.editing_text, None);
        assert!(
            matches!(&app.docs[0].objs[0].kind, ObjKind::Text { text, .. } if text == "Test\nGrüße")
        );
        app.undo();
        assert!(matches!(&app.docs[0].objs[0].kind, ObjKind::Text { text, .. } if text == "Grüße"));
    }

    #[test]
    fn tall_capture_fits_and_cursor_zoom_stays_anchored() {
        let mut app = editor();
        app.add_doc(RgbaImage::new(8, 32000), None);
        let ctx = Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640., 400.))),
            max_texture_side: Some(4096),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| app.canvas(ctx));
        assert!(app.zoom * 32000. <= app.canvas_rect.height());
        let point = app.canvas_rect.center();
        let relative = (point - app.canvas_rect.min - app.pan) / app.zoom;
        app.zoom_at(1.25, point);
        let anchored = (point - app.canvas_rect.min - app.pan) / app.zoom;
        assert!((relative - anchored).length() < 0.01);
    }

    #[test]
    fn drawing_tools_survive_history_and_project_roundtrip() {
        let dir = crate::util::test_dir("editor-roundtrip");
        let path = dir.join("Zeichenprobe Ä.2.scraft");
        for tool in [
            Tool::Arrow,
            Tool::Line,
            Tool::Pen,
            Tool::Shape,
            Tool::Highlight,
            Tool::Callout,
            Tool::Text,
            Tool::Stamp,
            Tool::Step,
            Tool::Cursor,
            Tool::Blur,
            Tool::Magnify,
            Tool::Simplify,
        ] {
            let mut app = editor();
            let original = RgbaImage::from_fn(96, 64, |x, y| {
                image::Rgba([(x * 2) as u8, (y * 3) as u8, ((x + y) % 2 * 255) as u8, 255])
            });
            app.docs[0].base = Arc::new(original.clone());
            app.set_tool(tool);
            if matches!(tool, Tool::Step | Tool::Cursor | Tool::Stamp) {
                app.on_click([40., 25.], false);
            } else {
                app.on_press([12., 10.], false);
                app.on_drag([76., 49.], false);
                app.on_release();
            }
            assert_eq!(app.docs[0].objs[0].tool(), tool);
            if let Some(text) = app.docs[0].objs[0].text_mut() {
                *text = "Übung".into();
            }
            let expected = app.flattened().unwrap();
            assert!(expected != original, "{tool:?} left the image unchanged");
            app.undo();
            assert_eq!(app.flattened().unwrap(), original);
            app.redo();
            assert_eq!(app.flattened().unwrap(), expected);
            app.write_to(path.clone());
            assert!(!app.docs[0].dirty(), "{tool:?}: {}", app.status);
            let (base, objs) = crate::util::load_project(&path).unwrap();
            assert_eq!(base, original);
            assert_eq!(objs[0].tool(), tool);
            assert_eq!(render::flatten(&base, &objs), expected);
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
