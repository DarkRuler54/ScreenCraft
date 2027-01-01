//! Rasterises a document (capture + objects) with tiny-skia. The same code draws the canvas
//! on screen and the exported file, so what you see is what you save.

use crate::doc::*;
use ab_glyph::{Font, FontArc, OutlineCurve, PxScale, ScaleFont};
use image::RgbaImage;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tiny_skia::*;

// ---------------------------------------------------------------- conversions

pub fn to_pixmap(img: &RgbaImage) -> Pixmap {
    let mut data = img.as_raw().clone();
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a < 255 {
            px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
        }
    }
    let size = IntSize::from_wh(img.width().max(1), img.height().max(1)).unwrap();
    Pixmap::from_vec(data, size).unwrap_or_else(|| Pixmap::new(1, 1).unwrap())
}

pub fn from_pixmap(pm: &Pixmap) -> RgbaImage {
    let mut out = RgbaImage::new(pm.width(), pm.height());
    for (dst, src) in out
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pm.pixels())
    {
        let c = src.demultiply();
        dst[0] = c.red();
        dst[1] = c.green();
        dst[2] = c.blue();
        dst[3] = c.alpha();
    }
    out
}

pub fn paint(c: Col) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

// ---------------------------------------------------------------- fonts

pub const FONT_FAMILIES: [&str; 11] = [
    "Arial",
    "Segoe UI",
    "Calibri",
    "Trebuchet MS",
    "Verdana",
    "Tahoma",
    "Georgia",
    "Times New Roman",
    "Courier New",
    "Comic Sans MS",
    "Impact",
];

fn font_files(family: &str) -> [&'static str; 4] {
    match family {
        "Segoe UI" => [
            "segoeui.ttf",
            "segoeuib.ttf",
            "segoeuii.ttf",
            "segoeuiz.ttf",
        ],
        "Calibri" => [
            "calibri.ttf",
            "calibrib.ttf",
            "calibrii.ttf",
            "calibriz.ttf",
        ],
        "Trebuchet MS" => ["trebuc.ttf", "trebucbd.ttf", "trebucit.ttf", "trebucbi.ttf"],
        "Verdana" => [
            "verdana.ttf",
            "verdanab.ttf",
            "verdanai.ttf",
            "verdanaz.ttf",
        ],
        "Tahoma" => ["tahoma.ttf", "tahomabd.ttf", "tahoma.ttf", "tahomabd.ttf"],
        "Georgia" => [
            "georgia.ttf",
            "georgiab.ttf",
            "georgiai.ttf",
            "georgiaz.ttf",
        ],
        "Times New Roman" => ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"],
        "Courier New" => ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"],
        "Comic Sans MS" => ["comic.ttf", "comicbd.ttf", "comici.ttf", "comicz.ttf"],
        "Impact" => ["impact.ttf", "impact.ttf", "impact.ttf", "impact.ttf"],
        _ => ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"],
    }
}

fn font_cache() -> &'static Mutex<HashMap<String, Option<FontArc>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<FontArc>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn load_file(name: &str) -> Option<FontArc> {
    let mut cache = font_cache().lock().unwrap();
    if let Some(f) = cache.get(name) {
        return f.clone();
    }
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let path = std::path::Path::new(&windir).join("Fonts").join(name);
    let f = std::fs::read(path)
        .ok()
        .and_then(|b| FontArc::try_from_vec(b).ok());
    cache.insert(name.to_string(), f.clone());
    f
}

fn fallback_font() -> FontArc {
    static F: OnceLock<FontArc> = OnceLock::new();
    F.get_or_init(|| {
        if let Some(f) = load_file("arial.ttf").or_else(|| load_file("segoeui.ttf")) {
            return f;
        }
        let defs = egui::FontDefinitions::default();
        let data = defs
            .font_data
            .get("Ubuntu-Light")
            .or_else(|| defs.font_data.values().next())
            .expect("font");
        FontArc::try_from_vec(data.font.to_vec()).expect("font")
    })
    .clone()
}

/// Returns the font plus whether bold / italic must be imitated.
pub fn get_font(family: &str, bold: bool, italic: bool) -> (FontArc, bool, bool) {
    let files = font_files(family);
    let idx = (bold as usize) + 2 * (italic as usize);
    if let Some(f) = load_file(files[idx]) {
        let same = idx > 0 && files[idx] == files[0];
        return (f, same && bold && !files[1].contains("bd"), same && italic);
    }
    if let Some(f) = load_file(files[0]) {
        return (f, bold, italic);
    }
    (fallback_font(), bold, italic)
}

/// Points to pixels (the original stores font sizes in points; 96 dpi screen).
pub fn pt_to_px(pt: f32) -> f32 {
    pt * 4.0 / 3.0
}

pub struct TextLayout {
    pub lines: Vec<(String, f32)>,
    pub line_h: f32,
    pub ascent: f32,
}

pub fn layout_text(font: &FontArc, px: f32, text: &str, max_w: Option<f32>) -> TextLayout {
    let sf = font.as_scaled(PxScale::from(px));
    let measure = |s: &str| -> f32 {
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let g = font.glyph_id(ch);
            if let Some(p) = prev {
                w += sf.kern(p, g);
            }
            w += sf.h_advance(g);
            prev = Some(g);
        }
        w
    };
    let mut lines = Vec::new();
    for para in text.split('\n') {
        match max_w {
            Some(mw) if mw > 4.0 => {
                let mut cur = String::new();
                for word in para.split(' ') {
                    let cand = if cur.is_empty() {
                        word.to_string()
                    } else {
                        format!("{} {}", cur, word)
                    };
                    if measure(&cand) <= mw || cur.is_empty() {
                        // a single word longer than the line: break by characters
                        if cur.is_empty() && measure(&cand) > mw {
                            let mut piece = String::new();
                            for ch in word.chars() {
                                let c2 = format!("{}{}", piece, ch);
                                if measure(&c2) > mw && !piece.is_empty() {
                                    let w = measure(&piece);
                                    lines.push((piece.clone(), w));
                                    piece = ch.to_string();
                                } else {
                                    piece = c2;
                                }
                            }
                            cur = piece;
                        } else {
                            cur = cand;
                        }
                    } else {
                        let w = measure(&cur);
                        lines.push((cur, w));
                        cur = word.to_string();
                    }
                }
                let w = measure(&cur);
                lines.push((cur, w));
            }
            _ => {
                let w = measure(para);
                lines.push((para.to_string(), w));
            }
        }
    }
    TextLayout {
        lines,
        line_h: sf.ascent() - sf.descent() + sf.line_gap(),
        ascent: sf.ascent(),
    }
}

/// Builds the outline path of a text block laid out inside `area` (device coordinates).
pub fn text_path(
    font: &FontArc,
    px: f32,
    lay: &TextLayout,
    area: Rect,
    halign: HAlign,
    valign: VAlign,
    skew: f32,
) -> (Option<Path>, Vec<(f32, f32, f32)>) {
    let sf = font.as_scaled(PxScale::from(px));
    let (hs, vs) = (sf.h_scale_factor(), sf.v_scale_factor());
    let total_h = lay.line_h * lay.lines.len() as f32;
    let mut y = match valign {
        VAlign::Top => area.top(),
        VAlign::Center => area.top() + (area.height() - total_h) / 2.0,
        VAlign::Bottom => area.bottom() - total_h,
    };
    let mut pb = PathBuilder::new();
    let mut underlines = Vec::new();
    for (line, w) in &lay.lines {
        let mut x = match halign {
            HAlign::Left => area.left(),
            HAlign::Center => area.left() + (area.width() - w) / 2.0,
            HAlign::Right => area.right() - w,
        };
        let baseline = y + lay.ascent;
        underlines.push((x, baseline, *w));
        let mut prev = None;
        for ch in line.chars() {
            let g = font.glyph_id(ch);
            if let Some(p) = prev {
                x += sf.kern(p, g);
            }
            if let Some(outline) = font.outline(g) {
                let map = |p: ab_glyph::Point| -> (f32, f32) {
                    let gx = p.x * hs;
                    let gy = p.y * vs;
                    (x + gx + gy * skew, baseline - gy)
                };
                let mut last: Option<ab_glyph::Point> = None;
                for c in &outline.curves {
                    let (start, end) = match c {
                        OutlineCurve::Line(a, b) => (*a, *b),
                        OutlineCurve::Quad(a, _, b) => (*a, *b),
                        OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
                    };
                    if last != Some(start) {
                        if last.is_some() {
                            pb.close();
                        }
                        let (sx, sy) = map(start);
                        pb.move_to(sx, sy);
                    }
                    match c {
                        OutlineCurve::Line(_, b) => {
                            let (bx, by) = map(*b);
                            pb.line_to(bx, by)
                        }
                        OutlineCurve::Quad(_, c1, b) => {
                            let (cx, cy) = map(*c1);
                            let (bx, by) = map(*b);
                            pb.quad_to(cx, cy, bx, by)
                        }
                        OutlineCurve::Cubic(_, c1, c2, b) => {
                            let (c1x, c1y) = map(*c1);
                            let (c2x, c2y) = map(*c2);
                            let (bx, by) = map(*b);
                            pb.cubic_to(c1x, c1y, c2x, c2y, bx, by)
                        }
                    }
                    last = Some(end);
                }
                if last.is_some() {
                    pb.close();
                }
            }
            x += sf.h_advance(g);
            prev = Some(g);
        }
        y += lay.line_h;
    }
    (pb.finish(), underlines)
}

pub struct TextSpec<'a> {
    pub text: &'a str,
    pub family: &'a str,
    pub size_pt: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Col,
    pub outline: Col,
    pub outline_w: f32,
    pub halign: HAlign,
    pub valign: VAlign,
    pub wrap: bool,
}

pub fn draw_text(pm: &mut Pixmap, spec: &TextSpec, area: Rect) {
    if spec.text.is_empty() {
        return;
    }
    let (font, fake_bold, fake_italic) = get_font(spec.family, spec.bold, spec.italic);
    let px = pt_to_px(spec.size_pt).max(2.0);
    let lay = layout_text(
        &font,
        px,
        spec.text,
        if spec.wrap { Some(area.width()) } else { None },
    );
    let skew = if fake_italic { 0.2 } else { 0.0 };
    let (path, unders) = text_path(&font, px, &lay, area, spec.halign, spec.valign, skew);
    let Some(path) = path else { return };
    if spec.outline_w > 0.0 && spec.outline[3] > 0 {
        let st = Stroke {
            width: spec.outline_w * 2.0,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pm.stroke_path(
            &path,
            &paint(spec.outline),
            &st,
            Transform::identity(),
            None,
        );
    }
    pm.fill_path(
        &path,
        &paint(spec.color),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    if fake_bold {
        let st = Stroke {
            width: px / 22.0,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pm.stroke_path(&path, &paint(spec.color), &st, Transform::identity(), None);
    }
    if spec.underline {
        for (x, base, w) in unders {
            if w <= 0.0 {
                continue;
            }
            if let Some(r) = Rect::from_xywh(x, base + px * 0.1, w, (px / 14.0).max(1.0)) {
                pm.fill_rect(r, &paint(spec.color), Transform::identity(), None);
            }
        }
    }
}

// ---------------------------------------------------------------- path helpers

pub fn rrect_path(r: Rect, rad: f32) -> Option<Path> {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    if rad < 0.5 {
        return Some(PathBuilder::from_rect(r));
    }
    let k = 0.5523 * rad;
    let (l, t, rr, b) = (r.left(), r.top(), r.right(), r.bottom());
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, t);
    pb.line_to(rr - rad, t);
    pb.cubic_to(rr - rad + k, t, rr, t + rad - k, rr, t + rad);
    pb.line_to(rr, b - rad);
    pb.cubic_to(rr, b - rad + k, rr - rad + k, b, rr - rad, b);
    pb.line_to(l + rad, b);
    pb.cubic_to(l + rad - k, b, l, b - rad + k, l, b - rad);
    pb.line_to(l, t + rad);
    pb.cubic_to(l, t + rad - k, l + rad - k, t, l + rad, t);
    pb.close();
    pb.finish()
}

fn poly(pts: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(p.0, p.1)
        } else {
            pb.line_to(p.0, p.1)
        }
    }
    pb.close();
    pb.finish()
}

fn rect_of(r: R, ox: f32, oy: f32) -> Option<Rect> {
    let n = norm(r);
    Rect::from_ltrb(
        n[0] + ox,
        n[1] + oy,
        n[2] + ox,
        (n[3] + oy).max(n[1] + oy + 0.5),
    )
    .or_else(|| Rect::from_xywh(n[0] + ox, n[1] + oy, 1.0, 1.0))
}

pub fn dash_for(d: Dash, w: f32) -> Option<StrokeDash> {
    let w = w.max(1.0);
    match d {
        Dash::Solid => None,
        Dash::Dash => StrokeDash::new(vec![w * 3.0, w * 2.0], 0.0),
        Dash::Dot => StrokeDash::new(vec![w * 0.01, w * 2.0], 0.0),
        Dash::DashDot => StrokeDash::new(vec![w * 3.0, w * 1.5, w * 0.01, w * 1.5], 0.0),
        Dash::DashDotDot => StrokeDash::new(
            vec![w * 3.0, w * 1.5, w * 0.01, w * 1.5, w * 0.01, w * 1.5],
            0.0,
        ),
    }
}

fn shape_path(kind: ShapeKind, rect: Rect, pts: &[P], ox: f32, oy: f32) -> Option<Path> {
    match kind {
        ShapeKind::Rect => Some(PathBuilder::from_rect(rect)),
        ShapeKind::RoundRect => {
            rrect_path(rect, (rect.width().min(rect.height()) * 0.18).min(24.0))
        }
        ShapeKind::Ellipse => PathBuilder::from_oval(rect),
        ShapeKind::Polygon => {
            if pts.len() >= 2 {
                let v: Vec<(f32, f32)> = pts.iter().map(|p| (p[0] + ox, p[1] + oy)).collect();
                poly(&v)
            } else {
                // default: triangle in the rect
                poly(&[
                    ((rect.left() + rect.right()) / 2.0, rect.top()),
                    (rect.right(), rect.bottom()),
                    (rect.left(), rect.bottom()),
                ])
            }
        }
    }
}

// ---------------------------------------------------------------- arrow ends

/// Head size of an arrow end. ArrowStartWidth/ArrowEndWidth = 3 in the original themes:
/// the head is three line widths wide.
pub fn head_len(w: f32) -> f32 {
    (w.max(2.0) * 3.0 * 0.866).max(9.0)
}

fn draw_cap(pm: &mut Pixmap, cap: Cap, tip: (f32, f32), dir: (f32, f32), w: f32, col: Col) {
    let w = w.max(1.0);
    let half = (w.max(2.0) * 1.5).max(5.0);
    let len = head_len(w);
    let (dx, dy) = dir;
    let (px, py) = (-dy, dx);
    let back = (tip.0 - dx * len, tip.1 - dy * len);
    let p = paint(col);
    let id = Transform::identity();
    match cap {
        Cap::Flat | Cap::Round => {}
        Cap::Equilateral => {
            if let Some(path) = poly(&[
                tip,
                (back.0 + px * half, back.1 + py * half),
                (back.0 - px * half, back.1 - py * half),
            ]) {
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
            }
        }
        Cap::Barbed => {
            let notch = (tip.0 - dx * len * 0.65, tip.1 - dy * len * 0.65);
            let b2 = (tip.0 - dx * len * 1.1, tip.1 - dy * len * 1.1);
            if let Some(path) = poly(&[
                tip,
                (b2.0 + px * half, b2.1 + py * half),
                notch,
                (b2.0 - px * half, b2.1 - py * half),
            ]) {
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
            }
        }
        Cap::Rounded => {
            let inset = w * 0.35;
            let t2 = (tip.0 - dx * inset, tip.1 - dy * inset);
            let b2 = (back.0 + dx * inset, back.1 + dy * inset);
            let h2 = half - inset;
            if let Some(path) = poly(&[
                t2,
                (b2.0 + px * h2, b2.1 + py * h2),
                (b2.0 - px * h2, b2.1 - py * h2),
            ]) {
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
                let st = Stroke {
                    width: inset * 2.0,
                    line_join: LineJoin::Round,
                    ..Default::default()
                };
                pm.stroke_path(&path, &p, &st, id, None);
            }
        }
        Cap::LineArrow => {
            let mut pb = PathBuilder::new();
            pb.move_to(back.0 + px * half, back.1 + py * half);
            pb.line_to(tip.0, tip.1);
            pb.line_to(back.0 - px * half, back.1 - py * half);
            if let Some(path) = pb.finish() {
                let st = Stroke {
                    width: w,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                };
                pm.stroke_path(&path, &p, &st, id, None);
            }
        }
        Cap::RoundAnchor => {
            if let Some(path) = PathBuilder::from_circle(tip.0, tip.1, w * 1.3 + 2.0) {
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
            }
        }
        Cap::SquareAnchor => {
            let s = w * 1.3 + 2.0;
            if let Some(path) = poly(&[
                (tip.0 + (dx + px) * s, tip.1 + (dy + py) * s),
                (tip.0 + (-dx + px) * s, tip.1 + (-dy + py) * s),
                (tip.0 + (-dx - px) * s, tip.1 + (-dy - py) * s),
                (tip.0 + (dx - px) * s, tip.1 + (dy - py) * s),
            ]) {
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
            }
        }
        Cap::DiamondAnchor => {
            let s = w * 1.7 + 3.0;
            if let Some(path) = poly(&[
                (tip.0 + dx * s, tip.1 + dy * s),
                (tip.0 + px * s, tip.1 + py * s),
                (tip.0 - dx * s, tip.1 - dy * s),
                (tip.0 - px * s, tip.1 - py * s),
            ]) {
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
            }
        }
        Cap::TArrow => {
            let mut pb = PathBuilder::new();
            pb.move_to(tip.0 + px * half, tip.1 + py * half);
            pb.line_to(tip.0 - px * half, tip.1 - py * half);
            if let Some(path) = pb.finish() {
                let st = Stroke {
                    width: w,
                    line_cap: LineCap::Butt,
                    ..Default::default()
                };
                pm.stroke_path(&path, &p, &st, id, None);
            }
        }
    }
}

fn draw_line(pm: &mut Pixmap, a: P, b: P, st: &Style, ox: f32, oy: f32) {
    let (ax, ay, bx, by) = (a[0] + ox, a[1] + oy, b[0] + ox, b[1] + oy);
    let len = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
    if len < 0.5 {
        return;
    }
    let dir = ((bx - ax) / len, (by - ay) / len);
    let w = st.stroke.max(0.5);
    let shorten = |c: Cap| {
        if c.is_arrow() {
            (head_len(w) * 0.7).min(len * 0.45)
        } else {
            0.0
        }
    };
    let s0 = shorten(st.start);
    let s1 = shorten(st.end);
    let mut pb = PathBuilder::new();
    pb.move_to(ax + dir.0 * s0, ay + dir.1 * s0);
    pb.line_to(bx - dir.0 * s1, by - dir.1 * s1);
    let round =
        matches!(st.start, Cap::Round) || matches!(st.end, Cap::Round) || st.dash == Dash::Dot;
    if let Some(path) = pb.finish() {
        let mut stroke = Stroke {
            width: w,
            line_cap: if round { LineCap::Round } else { LineCap::Butt },
            ..Default::default()
        };
        stroke.dash = dash_for(st.dash, w);
        pm.stroke_path(&path, &paint(st.fg), &stroke, Transform::identity(), None);
    }
    draw_cap(pm, st.start, (ax, ay), (-dir.0, -dir.1), w, st.fg);
    draw_cap(pm, st.end, (bx, by), dir, w, st.fg);
}

// ---------------------------------------------------------------- pixel effects for objects

/// Separable box blur on a premultiplied pixmap, `passes` times (3 passes ≈ gaussian).
pub fn box_blur(pm: &mut Pixmap, radius: u32, passes: u32) {
    if radius == 0 {
        return;
    }
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let r = radius as usize;
    let data = pm.data_mut();
    let mut tmp = vec![0u8; data.len()];
    for _ in 0..passes {
        for y in 0..h {
            blur_line(
                &data[y * w * 4..(y + 1) * w * 4],
                &mut tmp[y * w * 4..(y + 1) * w * 4],
                w,
                1,
                r,
            );
        }
        // vertical
        let mut col = vec![0u8; h * 4];
        let mut out = vec![0u8; h * 4];
        for x in 0..w {
            for y in 0..h {
                col[y * 4..y * 4 + 4].copy_from_slice(&tmp[(y * w + x) * 4..(y * w + x) * 4 + 4]);
            }
            blur_line(&col, &mut out, h, 1, r);
            for y in 0..h {
                data[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&out[y * 4..y * 4 + 4]);
            }
        }
    }
}

fn blur_line(src: &[u8], dst: &mut [u8], n: usize, _stride: usize, r: usize) {
    let win = (2 * r + 1) as u32;
    let mut sum = [0u32; 4];
    let get = |i: isize| -> usize { i.clamp(0, n as isize - 1) as usize };
    for i in -(r as isize)..=(r as isize) {
        let j = get(i);
        for c in 0..4 {
            sum[c] += src[j * 4 + c] as u32;
        }
    }
    for i in 0..n {
        for c in 0..4 {
            dst[i * 4 + c] = (sum[c] / win) as u8;
        }
        let add = get(i as isize + r as isize + 1);
        let sub = get(i as isize - r as isize);
        for c in 0..4 {
            sum[c] = sum[c] + src[add * 4 + c] as u32 - src[sub * 4 + c] as u32;
        }
    }
}

fn sub_pixmap(base: &Pixmap, x: i32, y: i32, w: u32, h: u32) -> Option<Pixmap> {
    let mut out = Pixmap::new(w.max(1), h.max(1))?;
    out.draw_pixmap(
        -x,
        -y,
        base.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    Some(out)
}

fn pixelate(pm: &mut Pixmap, block: u32) {
    let (w, h) = (pm.width(), pm.height());
    let b = block.max(2);
    let data = pm.data_mut();
    let mut by = 0;
    while by < h {
        let mut bx = 0;
        while bx < w {
            let mut s = [0u32; 4];
            let mut n = 0u32;
            for y in by..(by + b).min(h) {
                for x in bx..(bx + b).min(w) {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..4 {
                        s[c] += data[i + c] as u32;
                    }
                    n += 1;
                }
            }
            for y in by..(by + b).min(h) {
                for x in bx..(bx + b).min(w) {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..4 {
                        data[i + c] = (s[c] / n.max(1)) as u8;
                    }
                }
            }
            bx += b;
        }
        by += b;
    }
}

/// Average colour of a region of the base image (straight alpha).
pub fn average_color(base: &Pixmap, r: R) -> Col {
    let n = norm(r);
    let x0 = n[0].max(0.0) as u32;
    let y0 = n[1].max(0.0) as u32;
    let x1 = (n[2].max(0.0) as u32).min(base.width());
    let y1 = (n[3].max(0.0) as u32).min(base.height());
    let mut s = [0u64; 4];
    let mut cnt = 0u64;
    let step = (((x1 - x0.min(x1)) * (y1 - y0.min(y1))) / 40000).max(1);
    let mut k = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            k += 1;
            if !k.is_multiple_of(step) {
                continue;
            }
            if let Some(p) = base.pixel(x, y) {
                let c = p.demultiply();
                s[0] += c.red() as u64;
                s[1] += c.green() as u64;
                s[2] += c.blue() as u64;
                s[3] += c.alpha() as u64;
                cnt += 1;
            }
        }
    }
    if cnt == 0 {
        return [255, 255, 255, 255];
    }
    [
        (s[0] / cnt) as u8,
        (s[1] / cnt) as u8,
        (s[2] / cnt) as u8,
        255,
    ]
}

// ---------------------------------------------------------------- stamps & cursor

fn star_points(cx: f32, cy: f32, ro: f32, ri: f32, n: usize) -> Vec<(f32, f32)> {
    (0..n * 2)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
            let r = if i % 2 == 0 { ro } else { ri };
            (cx + a.cos() * r, cy + a.sin() * r)
        })
        .collect()
}

fn draw_stamp(pm: &mut Pixmap, kind: StampKind, rect: Rect) {
    let id = Transform::identity();
    let (cx, cy) = (
        (rect.left() + rect.right()) / 2.0,
        (rect.top() + rect.bottom()) / 2.0,
    );
    let s = rect.width().min(rect.height());
    let r = s / 2.0;
    let white = [255, 255, 255, 255];
    let circle = |pm: &mut Pixmap, col: Col| {
        if let Some(p) = PathBuilder::from_circle(cx, cy, r * 0.96) {
            pm.fill_path(&p, &paint(col), FillRule::Winding, id, None);
        }
    };
    let glyph = |pm: &mut Pixmap, t: &str, col: Col| {
        let spec = TextSpec {
            text: t,
            family: "Arial",
            size_pt: s * 0.5,
            bold: true,
            italic: false,
            underline: false,
            color: col,
            outline: [0, 0, 0, 0],
            outline_w: 0.0,
            halign: HAlign::Center,
            valign: VAlign::Center,
            wrap: false,
        };
        draw_text(pm, &spec, rect);
    };
    let thick = |w: f32| Stroke {
        width: w,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    match kind {
        StampKind::Check => {
            circle(pm, [0x22, 0xB0, 0x4C, 255]);
            let mut pb = PathBuilder::new();
            pb.move_to(cx - r * 0.45, cy + r * 0.02);
            pb.line_to(cx - r * 0.12, cy + r * 0.35);
            pb.line_to(cx + r * 0.48, cy - r * 0.32);
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &paint(white), &thick(s * 0.12), id, None);
            }
        }
        StampKind::Cross | StampKind::Minus | StampKind::Plus => {
            let col = match kind {
                StampKind::Cross => [0xE5, 0x39, 0x35, 255],
                StampKind::Plus => [0x1E, 0x88, 0xE5, 255],
                _ => [0x75, 0x75, 0x75, 255],
            };
            circle(pm, col);
            let mut pb = PathBuilder::new();
            let k = r * 0.38;
            match kind {
                StampKind::Cross => {
                    pb.move_to(cx - k, cy - k);
                    pb.line_to(cx + k, cy + k);
                    pb.move_to(cx + k, cy - k);
                    pb.line_to(cx - k, cy + k);
                }
                StampKind::Plus => {
                    pb.move_to(cx - k * 1.2, cy);
                    pb.line_to(cx + k * 1.2, cy);
                    pb.move_to(cx, cy - k * 1.2);
                    pb.line_to(cx, cy + k * 1.2);
                }
                _ => {
                    pb.move_to(cx - k * 1.2, cy);
                    pb.line_to(cx + k * 1.2, cy);
                }
            }
            if let Some(p) = pb.finish() {
                pm.stroke_path(&p, &paint(white), &thick(s * 0.12), id, None);
            }
        }
        StampKind::Star => {
            if let Some(p) = poly(&star_points(cx, cy + r * 0.05, r, r * 0.45, 5)) {
                pm.fill_path(
                    &p,
                    &paint([0xFF, 0xC1, 0x07, 255]),
                    FillRule::Winding,
                    id,
                    None,
                );
                pm.stroke_path(
                    &p,
                    &paint([0xE0, 0x9A, 0x00, 255]),
                    &thick(s * 0.03),
                    id,
                    None,
                );
            }
        }
        StampKind::Warning => {
            let pts = [
                (cx, cy - r * 0.9),
                (cx + r, cy + r * 0.82),
                (cx - r, cy + r * 0.82),
            ];
            if let Some(p) = poly(&pts) {
                pm.fill_path(
                    &p,
                    &paint([0xFF, 0xB3, 0x00, 255]),
                    FillRule::Winding,
                    id,
                    None,
                );
                pm.stroke_path(
                    &p,
                    &paint([0xFF, 0xB3, 0x00, 255]),
                    &thick(s * 0.08),
                    id,
                    None,
                );
            }
            let r2 = Rect::from_xywh(
                rect.left(),
                rect.top() + s * 0.12,
                rect.width(),
                rect.height(),
            )
            .unwrap_or(rect);
            glyph(pm, "!", [0x33, 0x33, 0x33, 255]);
            let _ = r2;
        }
        StampKind::Info => {
            circle(pm, [0x1E, 0x88, 0xE5, 255]);
            glyph(pm, "i", white);
        }
        StampKind::Question => {
            circle(pm, [0x8E, 0x24, 0xAA, 255]);
            glyph(pm, "?", white);
        }
        StampKind::Exclamation => {
            circle(pm, [0xE5, 0x39, 0x35, 255]);
            glyph(pm, "!", white);
        }
        StampKind::Heart => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy + r * 0.85);
            pb.cubic_to(
                cx - r * 1.3,
                cy - r * 0.1,
                cx - r * 0.6,
                cy - r * 1.1,
                cx,
                cy - r * 0.4,
            );
            pb.cubic_to(
                cx + r * 0.6,
                cy - r * 1.1,
                cx + r * 1.3,
                cy - r * 0.1,
                cx,
                cy + r * 0.85,
            );
            pb.close();
            if let Some(p) = pb.finish() {
                pm.fill_path(
                    &p,
                    &paint([0xE9, 0x1E, 0x63, 255]),
                    FillRule::Winding,
                    id,
                    None,
                );
            }
        }
        StampKind::ThumbUp => {
            circle(pm, [0x1E, 0x88, 0xE5, 255]);
            let u = r / 10.0;
            let hand = [
                (cx - 4.0 * u, cy - 0.5 * u),
                (cx - 1.0 * u, cy - 0.5 * u),
                (cx + 0.5 * u, cy - 5.5 * u),
                (cx + 2.2 * u, cy - 5.0 * u),
                (cx + 1.6 * u, cy - 1.2 * u),
                (cx + 5.0 * u, cy - 1.2 * u),
                (cx + 5.3 * u, cy + 0.6 * u),
                (cx + 4.0 * u, cy + 5.0 * u),
                (cx - 1.0 * u, cy + 5.0 * u),
                (cx - 4.0 * u, cy + 5.0 * u),
            ];
            if let Some(p) = poly(&hand) {
                pm.fill_path(&p, &paint(white), FillRule::Winding, id, None);
            }
        }
        StampKind::ArrowRight
        | StampKind::ArrowLeft
        | StampKind::ArrowUp
        | StampKind::ArrowDown => {
            circle(pm, [0x37, 0x47, 0x4F, 255]);
            let (dx, dy) = match kind {
                StampKind::ArrowRight => (1.0, 0.0),
                StampKind::ArrowLeft => (-1.0, 0.0),
                StampKind::ArrowUp => (0.0, -1.0),
                _ => (0.0, 1.0),
            };
            let st = Style {
                fg: white,
                stroke: s * 0.1,
                end: Cap::Equilateral,
                ..Default::default()
            };
            draw_line(
                pm,
                [cx - dx * r * 0.55, cy - dy * r * 0.55],
                [cx + dx * r * 0.6, cy + dy * r * 0.6],
                &st,
                0.0,
                0.0,
            );
        }
        StampKind::Badge => {
            if let Some(p) = poly(&star_points(cx, cy, r, r * 0.82, 12)) {
                pm.fill_path(
                    &p,
                    &paint([0xE5, 0x39, 0x35, 255]),
                    FillRule::Winding,
                    id,
                    None,
                );
            }
            let spec = TextSpec {
                text: "NEU",
                family: "Arial",
                size_pt: s * 0.24,
                bold: true,
                italic: false,
                underline: false,
                color: white,
                outline: [0, 0, 0, 0],
                outline_w: 0.0,
                halign: HAlign::Center,
                valign: VAlign::Center,
                wrap: false,
            };
            draw_text(pm, &spec, rect);
        }
    }
}

pub fn cursor_path(x: f32, y: f32, k: f32) -> Option<Path> {
    let pts = [
        (0.0, 0.0),
        (0.0, 22.0),
        (5.2, 17.0),
        (9.2, 26.0),
        (12.6, 24.6),
        (8.8, 15.8),
        (15.6, 15.8),
    ];
    let v: Vec<(f32, f32)> = pts.iter().map(|p| (x + p.0 * k, y + p.1 * k)).collect();
    poly(&v)
}

// ---------------------------------------------------------------- callouts

fn callout_body(kind: CalloutKind, rect: Rect) -> Option<Path> {
    match kind {
        CalloutKind::RoundRectArrow => rrect_path(rect, (rect.height() * 0.22).min(14.0)),
        CalloutKind::Rect => Some(PathBuilder::from_rect(rect)),
        CalloutKind::Speech | CalloutKind::Thought => PathBuilder::from_oval(rect),
        CalloutKind::Cloud => rrect_path(rect, (rect.height() * 0.5).min(rect.width() * 0.5)),
        CalloutKind::ArrowBox => {
            let tip = (rect.height() * 0.45).min(rect.width() * 0.4);
            poly(&[
                (rect.left(), rect.top()),
                (rect.right() - tip, rect.top()),
                (rect.right(), (rect.top() + rect.bottom()) / 2.0),
                (rect.right() - tip, rect.bottom()),
                (rect.left(), rect.bottom()),
            ])
        }
    }
}

fn callout_tail(kind: CalloutKind, rect: Rect, tail: (f32, f32)) -> Vec<Path> {
    let (cx, cy) = (
        (rect.left() + rect.right()) / 2.0,
        (rect.top() + rect.bottom()) / 2.0,
    );
    let inside = tail.0 >= rect.left()
        && tail.0 <= rect.right()
        && tail.1 >= rect.top()
        && tail.1 <= rect.bottom();
    if inside || kind == CalloutKind::ArrowBox {
        return vec![];
    }
    let (dx, dy) = (tail.0 - cx, tail.1 - cy);
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let (px, py) = (-dy / len, dx / len);
    match kind {
        CalloutKind::Thought => {
            let mut v = Vec::new();
            let base = rect.width().min(rect.height()) * 0.12;
            for (i, t) in [0.62f32, 0.8, 0.94].iter().enumerate() {
                let r = base * (1.0 - i as f32 * 0.3);
                let (x, y) = (cx + dx * t, cy + dy * t);
                if let Some(p) = PathBuilder::from_circle(x, y, r.max(2.0)) {
                    v.push(p);
                }
            }
            v
        }
        _ => {
            let bw = (rect.width().min(rect.height())
                * if kind == CalloutKind::Speech {
                    0.22
                } else {
                    0.32
                })
            .clamp(8.0, 46.0);
            // tail base sits inside the body so the shapes merge
            let k = 0.35;
            let (bx, by) = (cx + dx * k * 0.5, cy + dy * k * 0.5);
            poly(&[
                (bx + px * bw / 2.0, by + py * bw / 2.0),
                tail,
                (bx - px * bw / 2.0, by - py * bw / 2.0),
            ])
            .into_iter()
            .collect()
        }
    }
}

// ---------------------------------------------------------------- objects

/// Draws one object (without shadow/opacity) into `pm`, offset by (ox, oy).
pub fn draw_obj_raw(pm: &mut Pixmap, obj: &Obj, base: &Pixmap, ox: f32, oy: f32) {
    let st = &obj.style;
    let id = Transform::identity();
    match &obj.kind {
        ObjKind::Arrow { a, b } | ObjKind::Line { a, b } => draw_line(pm, *a, *b, st, ox, oy),
        ObjKind::Shape { r, pts } => {
            let Some(rect) = rect_of(*r, ox, oy) else {
                return;
            };
            if let Some(path) = shape_path(st.shape, rect, pts, ox, oy) {
                if st.bg[3] > 0 {
                    pm.fill_path(&path, &paint(st.bg), FillRule::Winding, id, None);
                }
                if st.fg[3] > 0 && st.stroke > 0.0 {
                    let mut s = Stroke {
                        width: st.stroke,
                        line_join: LineJoin::Miter,
                        ..Default::default()
                    };
                    s.dash = dash_for(st.dash, st.stroke);
                    pm.stroke_path(&path, &paint(st.fg), &s, id, None);
                }
            }
        }
        ObjKind::Highlight { r } => {
            if let Some(rect) = rect_of(*r, ox, oy) {
                let mut c = st.bg;
                c[3] = 255;
                pm.fill_rect(rect, &paint(c), id, None);
            }
        }
        ObjKind::Simplify { r, color } => {
            if let Some(rect) = rect_of(*r, ox, oy) {
                if let Some(p) = shape_path(st.shape, rect, &[], ox, oy) {
                    pm.fill_path(&p, &paint(*color), FillRule::Winding, id, None);
                }
            }
        }
        ObjKind::Pen { pts } => {
            if pts.is_empty() {
                return;
            }
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0][0] + ox, pts[0][1] + oy);
            if pts.len() == 1 {
                pb.line_to(pts[0][0] + ox + 0.01, pts[0][1] + oy);
            } else if st.smoothing && pts.len() > 2 {
                for i in 1..pts.len() - 1 {
                    let m = [
                        (pts[i][0] + pts[i + 1][0]) / 2.0,
                        (pts[i][1] + pts[i + 1][1]) / 2.0,
                    ];
                    pb.quad_to(pts[i][0] + ox, pts[i][1] + oy, m[0] + ox, m[1] + oy);
                }
                let l = pts[pts.len() - 1];
                pb.line_to(l[0] + ox, l[1] + oy);
            } else {
                for p in &pts[1..] {
                    pb.line_to(p[0] + ox, p[1] + oy);
                }
            }
            if let Some(path) = pb.finish() {
                let s = Stroke {
                    width: st.stroke.max(0.5),
                    line_cap: if st.pen_round {
                        LineCap::Round
                    } else {
                        LineCap::Square
                    },
                    line_join: if st.pen_round {
                        LineJoin::Round
                    } else {
                        LineJoin::Miter
                    },
                    ..Default::default()
                };
                pm.stroke_path(&path, &paint(st.fg), &s, id, None);
            }
        }
        ObjKind::Text { r, text } => {
            let Some(rect) = rect_of(*r, ox, oy) else {
                return;
            };
            if st.bg[3] > 0 {
                pm.fill_rect(rect, &paint(st.bg), id, None);
            }
            if st.fg[3] > 0 && st.stroke > 0.0 {
                let s = Stroke {
                    width: st.stroke,
                    ..Default::default()
                };
                pm.stroke_path(&PathBuilder::from_rect(rect), &paint(st.fg), &s, id, None);
            }
            let pad = st.padding;
            let inner = Rect::from_ltrb(
                rect.left() + pad,
                rect.top() + pad,
                rect.right() - pad,
                rect.bottom() - pad,
            )
            .unwrap_or(rect);
            draw_text(pm, &text_spec(st, text), inner);
        }
        ObjKind::Callout { r, tail, text } => {
            let Some(rect) = rect_of(*r, ox, oy) else {
                return;
            };
            let t = (tail[0] + ox, tail[1] + oy);
            let mut parts: Vec<Path> = callout_body(st.callout, rect).into_iter().collect();
            parts.extend(callout_tail(st.callout, rect, t));
            if st.fg[3] > 0 && st.stroke > 0.0 {
                let s = Stroke {
                    width: st.stroke * 2.0,
                    line_join: LineJoin::Round,
                    ..Default::default()
                };
                for p in &parts {
                    pm.stroke_path(p, &paint(st.fg), &s, id, None);
                }
            }
            let fill = if st.bg[3] > 0 {
                st.bg
            } else {
                [255, 255, 255, 0]
            };
            for p in &parts {
                pm.fill_path(p, &paint(fill), FillRule::Winding, id, None);
            }
            let inset = match st.callout {
                CalloutKind::Speech | CalloutKind::Thought => 0.15,
                CalloutKind::Cloud => 0.08,
                _ => 0.0,
            };
            let pad = st.padding + st.stroke * 0.5;
            let mut right = rect.right() - rect.width() * inset - pad;
            if st.callout == CalloutKind::ArrowBox {
                right -= (rect.height() * 0.45).min(rect.width() * 0.4) * 0.6;
            }
            let inner = Rect::from_ltrb(
                rect.left() + rect.width() * inset + pad,
                rect.top() + rect.height() * inset * 0.7 + pad,
                right,
                rect.bottom() - rect.height() * inset * 0.7 - pad,
            )
            .unwrap_or(rect);
            draw_text(pm, &text_spec(st, text), inner);
        }
        ObjKind::Step { c, label } => {
            let d = st.step_size.max(8.0);
            let (cx, cy) = (c[0] + ox, c[1] + oy);
            let Some(rect) = Rect::from_xywh(cx - d / 2.0, cy - d / 2.0, d, d) else {
                return;
            };
            let body = match st.step_style {
                StepStyle::Circle | StepStyle::CirclePointed => {
                    PathBuilder::from_circle(cx, cy, d / 2.0)
                }
                StepStyle::Square | StepStyle::SquarePointed => rrect_path(rect, d * 0.12),
            };
            let col = paint(st.bg);
            if let Some(p) = body {
                pm.fill_path(&p, &col, FillRule::Winding, id, None);
            }
            if matches!(
                st.step_style,
                StepStyle::CirclePointed | StepStyle::SquarePointed
            ) {
                // a point towards the lower right, like a map pin
                if let Some(p) = poly(&[
                    (cx + d * 0.5, cy),
                    (cx + d * 0.62, cy + d * 0.62),
                    (cx, cy + d * 0.5),
                ]) {
                    pm.fill_path(&p, &col, FillRule::Winding, id, None);
                }
                if st.step_style == StepStyle::CirclePointed {
                    if let Some(p) = poly(&[
                        (cx, cy),
                        (cx + d * 0.5, cy),
                        (cx + d * 0.5, cy + d * 0.5),
                        (cx, cy + d * 0.5),
                    ]) {
                        pm.fill_path(&p, &col, FillRule::Winding, id, None);
                    }
                }
            }
            let spec = TextSpec {
                text: label,
                family: &st.font,
                size_pt: d * 0.42 * (if label.chars().count() > 2 { 0.7 } else { 1.0 }),
                bold: true,
                italic: false,
                underline: false,
                color: st.fg,
                outline: [0, 0, 0, 0],
                outline_w: 0.0,
                halign: HAlign::Center,
                valign: VAlign::Center,
                wrap: false,
            };
            draw_text(pm, &spec, rect);
        }
        ObjKind::Stamp { r } => {
            if let Some(rect) = rect_of(*r, ox, oy) {
                let s = rect.width().min(rect.height());
                let sq = Rect::from_xywh(
                    (rect.left() + rect.right() - s) / 2.0,
                    (rect.top() + rect.bottom() - s) / 2.0,
                    s.max(2.0),
                    s.max(2.0),
                )
                .unwrap_or(rect);
                draw_stamp(pm, st.stamp, sq);
            }
        }
        ObjKind::Blur { r } => {
            let n = norm(*r);
            match st.blur {
                BlurKind::Solid => {
                    // Cover every touched pixel, including fractional edges at non-integer zoom.
                    let cover = [n[0].floor(), n[1].floor(), n[2].ceil(), n[3].ceil()];
                    if let Some(rect) = rect_of(cover, ox, oy) {
                        let mut c = st.bg;
                        c[3] = 255;
                        let mut fill = paint(c);
                        fill.anti_alias = false;
                        pm.fill_rect(rect, &fill, id, None);
                    }
                }
                BlurKind::Smooth | BlurKind::Pixelate => {
                    // A drag at a very small zoom can run far beyond the image.
                    // Only allocate the part of the sample that intersects it.
                    let (x, y) = (n[0].floor().max(0.) as i32, n[1].floor().max(0.) as i32);
                    let right = (n[2].ceil() as u32).min(base.width());
                    let bottom = (n[3].ceil() as u32).min(base.height());
                    if x as u32 >= right || y as u32 >= bottom {
                        return;
                    }
                    let (w, h) = (right - x as u32, bottom - y as u32);
                    let margin = 24i32;
                    let Some(mut sub) = sub_pixmap(
                        base,
                        x - margin,
                        y - margin,
                        w + 2 * margin as u32,
                        h + 2 * margin as u32,
                    ) else {
                        return;
                    };
                    let amt = st.blur_amount.clamp(1.0, 100.0);
                    if st.blur == BlurKind::Smooth {
                        box_blur(&mut sub, (2.0 + amt / 6.0) as u32, 3);
                    } else {
                        pixelate(&mut sub, (4.0 + amt / 4.0) as u32);
                    }
                    let mut mask = Mask::new(pm.width(), pm.height()).unwrap();
                    if let Some(rect) = rect_of(*r, ox, oy) {
                        mask.fill_path(&PathBuilder::from_rect(rect), FillRule::Winding, false, id);
                    }
                    pm.draw_pixmap(
                        x - margin + ox as i32,
                        y - margin + oy as i32,
                        sub.as_ref(),
                        &PixmapPaint::default(),
                        id,
                        Some(&mask),
                    );
                }
            }
        }
        ObjKind::Magnify { r, src } => {
            let Some(rect) = rect_of(*r, ox, oy) else {
                return;
            };
            let k = (st.magnify / 100.0).max(1.0);
            let n = norm(*r);
            let sx0 = src[0] - rw(n) / k / 2.0;
            let sy0 = src[1] - rh(n) / k / 2.0;
            let t =
                Transform::from_row(k, 0.0, 0.0, k, rect.left() - sx0 * k, rect.top() - sy0 * k);
            let shader = Pattern::new(
                base.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.0,
                t,
            );
            let p = Paint {
                shader,
                anti_alias: true,
                ..Default::default()
            };
            let shape = if st.shape == ShapeKind::Ellipse {
                ShapeKind::Ellipse
            } else {
                ShapeKind::Rect
            };
            if let Some(path) = shape_path(shape, rect, &[], ox, oy) {
                if st.bg[3] > 0 {
                    pm.fill_path(&path, &paint(st.bg), FillRule::Winding, id, None);
                }
                pm.fill_path(&path, &p, FillRule::Winding, id, None);
                if st.fg[3] > 0 && st.stroke > 0.0 {
                    let s = Stroke {
                        width: st.stroke,
                        ..Default::default()
                    };
                    pm.stroke_path(&path, &paint(st.fg), &s, id, None);
                }
            }
        }
        ObjKind::Cursor { p } => {
            let (x, y) = (p[0] + ox, p[1] + oy);
            if st.bg[3] > 0 {
                if let Some(c) = PathBuilder::from_circle(x + 2.0, y + 2.0, 20.0) {
                    let mut col = st.bg;
                    col[3] = (st.opacity as u32 * 255 / 100) as u8;
                    pm.fill_path(&c, &paint(col), FillRule::Winding, id, None);
                }
            }
            if let Some(path) = cursor_path(x, y, 1.15) {
                let s = Stroke {
                    width: 1.8,
                    line_join: LineJoin::Miter,
                    ..Default::default()
                };
                pm.fill_path(&path, &paint([0, 0, 0, 255]), FillRule::Winding, id, None);
                pm.stroke_path(&path, &paint([255, 255, 255, 255]), &s, id, None);
            }
        }
        ObjKind::Image { r, img } => {
            let Some(rect) = rect_of(*r, ox, oy) else {
                return;
            };
            let ipm = to_pixmap(&img.0);
            let sx = rect.width() / ipm.width() as f32;
            let sy = rect.height() / ipm.height() as f32;
            let t = Transform::from_row(sx, 0.0, 0.0, sy, rect.left(), rect.top());
            let shader = Pattern::new(
                ipm.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.0,
                t,
            );
            let p = Paint {
                shader,
                ..Default::default()
            };
            pm.fill_rect(rect, &p, id, None);
        }
    }
}

pub fn text_spec<'a>(st: &'a Style, text: &'a str) -> TextSpec<'a> {
    TextSpec {
        text,
        family: &st.font,
        size_pt: st.font_size,
        bold: st.bold,
        italic: st.italic,
        underline: st.underline,
        color: st.text,
        outline: st.outline,
        outline_w: st.outline_w,
        halign: st.halign,
        valign: st.valign,
        wrap: true,
    }
}

/// Drop shadow of the original's quick styles: offset (0, 4), blur 2, black at 50 %.
pub const SHADOW_DX: f32 = 0.0;
pub const SHADOW_DY: f32 = 4.0;
pub const SHADOW_BLUR: u32 = 2;
pub const SHADOW_OPACITY: f32 = 0.5;

/// Draws an object with its shadow, opacity and blend mode.
pub fn draw_obj(pm: &mut Pixmap, obj: &Obj, base: &Pixmap) {
    // pixel-reading objects and objects without effects draw directly
    let b = obj.bounds();
    let margin = 10.0;
    let x0 = (b[0] - margin).floor();
    let y0 = (b[1] - margin).floor();
    let w = ((b[2] - b[0]) + margin * 2.0).ceil().clamp(1.0, 12000.0) as u32;
    let h = ((b[3] - b[1]) + margin * 2.0).ceil().clamp(1.0, 12000.0) as u32;
    let is_highlight = matches!(obj.kind, ObjKind::Highlight { .. });
    if matches!(obj.kind, ObjKind::Blur { .. }) && obj.style.blur == BlurKind::Solid {
        // A cover is opaque even for project files with a reduced style opacity.
        draw_obj_raw(pm, obj, base, 0.0, 0.0);
        return;
    }
    let needs_layer = obj.style.shadow || obj.style.opacity < 100 || is_highlight;
    let is_cursor = matches!(obj.kind, ObjKind::Cursor { .. });
    if !needs_layer || (is_cursor && !obj.style.shadow) {
        draw_obj_raw(pm, obj, base, 0.0, 0.0);
        return;
    }
    let Some(mut layer) = Pixmap::new(w, h) else {
        return;
    };
    draw_obj_raw(&mut layer, obj, base, -x0, -y0);
    if obj.style.shadow && !is_highlight {
        let mut sh = layer.clone();
        for px in sh.pixels_mut() {
            let a = (px.alpha() as f32 * SHADOW_OPACITY) as u8;
            *px = PremultipliedColorU8::from_rgba(0, 0, 0, a).unwrap();
        }
        box_blur(&mut sh, SHADOW_BLUR, 2);
        pm.draw_pixmap(
            (x0 + SHADOW_DX) as i32,
            (y0 + SHADOW_DY) as i32,
            sh.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    let opacity = if is_cursor {
        1.0
    } else {
        obj.style.opacity as f32 / 100.0
    };
    let paint = PixmapPaint {
        opacity,
        blend_mode: if is_highlight {
            BlendMode::Multiply
        } else {
            BlendMode::SourceOver
        },
        quality: FilterQuality::Nearest,
    };
    pm.draw_pixmap(
        x0 as i32,
        y0 as i32,
        layer.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
}

pub fn has_cover(objs: &[Obj]) -> bool {
    objs.iter()
        .any(|o| matches!(o.kind, ObjKind::Blur { .. }) && o.style.blur == BlurKind::Solid)
}

/// Render covers onto the sampling source as well. A magnifier or blur must
/// never reintroduce the original pixels, regardless of the stacking order.
pub fn covered_source(base: &Pixmap, objs: &[Obj]) -> Pixmap {
    let mut covered = base.clone();
    for o in objs {
        if matches!(o.kind, ObjKind::Blur { .. }) && o.style.blur == BlurKind::Solid {
            draw_obj_raw(&mut covered, o, base, 0., 0.);
        }
    }
    covered
}

/// Renders the whole document. `skip` leaves one object out (the one being dragged).
pub fn render_doc(base_pm: &Pixmap, objs: &[Obj], skip: Option<usize>) -> Pixmap {
    let mut pm = base_pm.clone();
    let reads_base = objs.iter().any(|o| {
        matches!(o.kind, ObjKind::Magnify { .. })
            || (matches!(o.kind, ObjKind::Blur { .. }) && o.style.blur != BlurKind::Solid)
    });
    let covered = (reads_base && has_cover(objs)).then(|| covered_source(base_pm, objs));
    let source = covered.as_ref().unwrap_or(base_pm);
    for (i, o) in objs.iter().enumerate() {
        if Some(i) == skip {
            continue;
        }
        draw_obj(&mut pm, o, source);
    }
    pm
}

pub fn flatten(base: &RgbaImage, objs: &[Obj]) -> RgbaImage {
    if objs.is_empty() {
        return base.clone();
    }
    let bp = to_pixmap(base);
    from_pixmap(&render_doc(&bp, objs, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_cover_and_magnifier_in_either_order_hide_the_same_pixels() {
        let base = RgbaImage::from_pixel(48, 24, image::Rgba([255, 0, 0, 255]));
        let cover = Obj {
            kind: ObjKind::Blur {
                r: [2.8, 2.8, 18.1, 18.1],
            },
            style: Style {
                blur: BlurKind::Solid,
                shadow: false,
                bg: [0; 4],
                opacity: 1,
                ..Default::default()
            },
        };
        let lens = Obj {
            kind: ObjKind::Magnify {
                r: [24., 2., 40., 18.],
                src: [10., 10.],
            },
            style: Style {
                shadow: false,
                stroke: 0.,
                ..Default::default()
            },
        };
        for objs in [[lens.clone(), cover.clone()], [cover, lens]] {
            let flat = flatten(&base, &objs);
            for (x, y) in [(2, 2), (18, 18), (32, 10)] {
                assert_eq!(flat.get_pixel(x, y).0, [0, 0, 0, 255]);
            }
            assert_eq!(flat.get_pixel(19, 19), base.get_pixel(19, 19));
        }
    }
}
