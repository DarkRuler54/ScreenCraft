//! Image effects (the original's effect list: filter, border, shadow, caption, colour
//! replacement, scale, edge, trim, colour adjustment, rotation, watermark, page curl,
//! spotlight). Each takes the flattened image and returns a new one.

use crate::doc::*;
use crate::render::{self, draw_text, from_pixmap, to_pixmap, TextSpec};
use image::{imageops, Rgba, RgbaImage};
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Border,
    Shadow,
    Edge,
    Filter,
    Caption,
    ColorAdjust,
    ColorReplace,
    Resize,
    Rotate,
    Watermark,
    Trim,
    PageCurl,
    Spotlight,
}

impl Effect {
    pub fn all() -> &'static [Effect] {
        &[
            Effect::Border,
            Effect::Shadow,
            Effect::Edge,
            Effect::Filter,
            Effect::Caption,
            Effect::ColorAdjust,
            Effect::ColorReplace,
            Effect::Resize,
            Effect::Rotate,
            Effect::Watermark,
            Effect::Trim,
            Effect::PageCurl,
            Effect::Spotlight,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            Effect::Border => "Rahmen",
            Effect::Shadow => "Schatten",
            Effect::Edge => "Kanten",
            Effect::Filter => "Filter",
            Effect::Caption => "Beschriftung",
            Effect::ColorAdjust => "Farbanpassung",
            Effect::ColorReplace => "Farbe ersetzen",
            Effect::Resize => "Bildgröße",
            Effect::Rotate => "Drehen / Spiegeln",
            Effect::Watermark => "Wasserzeichen",
            Effect::Trim => "Automatisch zuschneiden",
            Effect::PageCurl => "Seitenwellung",
            Effect::Spotlight => "Spotlight",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeKind {
    Torn,
    Wave,
    Saw,
    Sharktooth,
    Fade,
}
impl EdgeKind {
    pub fn all() -> &'static [EdgeKind] {
        &[
            EdgeKind::Torn,
            EdgeKind::Wave,
            EdgeKind::Saw,
            EdgeKind::Sharktooth,
            EdgeKind::Fade,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            EdgeKind::Torn => "Gerissen",
            EdgeKind::Wave => "Welle",
            EdgeKind::Saw => "Säge",
            EdgeKind::Sharktooth => "Haifischzahn",
            EdgeKind::Fade => "Verblassen",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterKind {
    Soften,
    Sharpen,
    Opacity,
    Monochrome,
    Grayscale,
    Invert,
    Sepia,
}
impl FilterKind {
    pub fn all() -> &'static [FilterKind] {
        &[
            FilterKind::Soften,
            FilterKind::Sharpen,
            FilterKind::Opacity,
            FilterKind::Monochrome,
            FilterKind::Grayscale,
            FilterKind::Invert,
            FilterKind::Sepia,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            FilterKind::Soften => "Weichzeichnen",
            FilterKind::Sharpen => "Schärfen",
            FilterKind::Opacity => "Deckkraft",
            FilterKind::Monochrome => "Schwarzweiß",
            FilterKind::Grayscale => "Graustufen",
            FilterKind::Invert => "Invertieren",
            FilterKind::Sepia => "Sepia",
        }
    }
}

/// Parameters of every effect, kept in the side panel between uses.
#[derive(Clone)]
pub struct EffectParams {
    pub border_w: u32,
    pub border_col: Col,
    pub shadow_dx: i32,
    pub shadow_dy: i32,
    pub shadow_blur: u32,
    pub shadow_op: u8,
    pub edge: EdgeKind,
    pub edge_size: u32,
    pub edge_sides: [bool; 4],
    pub edge_shadow: bool,
    pub filter: FilterKind,
    pub filter_amount: f32,
    pub caption: String,
    pub caption_top: bool,
    pub caption_size: f32,
    pub caption_fg: Col,
    pub caption_bg: Col,
    pub bright: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
    pub gamma: f32,
    pub rep_from: Col,
    pub rep_to: Col,
    pub rep_tol: f32,
    pub rep_swap: bool,
    pub scale_pct: f32,
    pub scale_w: u32,
    pub scale_h: u32,
    pub scale_by_pct: bool,
    pub keep_ratio: bool,
    pub angle: f32,
    pub watermark: String,
    pub watermark_op: u8,
    pub watermark_tile: bool,
    pub curl_size: f32,
    pub spot_dim: u8,
    pub spot_blur: bool,
}

impl Default for EffectParams {
    fn default() -> Self {
        EffectParams {
            border_w: 4,
            border_col: [0x2F, 0x33, 0x34, 255],
            shadow_dx: 6,
            shadow_dy: 6,
            shadow_blur: 8,
            shadow_op: 60,
            edge: EdgeKind::Torn,
            edge_size: 14,
            edge_sides: [false, false, true, false],
            edge_shadow: true,
            filter: FilterKind::Grayscale,
            filter_amount: 50.0,
            caption: "Beschriftung".into(),
            caption_top: false,
            caption_size: 14.0,
            caption_fg: [0x22, 0x22, 0x22, 255],
            caption_bg: [255, 255, 255, 255],
            bright: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            hue: 0.0,
            gamma: 1.0,
            rep_from: [255, 255, 255, 255],
            rep_to: [0xFC, 0x42, 0x42, 255],
            rep_tol: 10.0,
            rep_swap: false,
            scale_pct: 50.0,
            scale_w: 800,
            scale_h: 600,
            scale_by_pct: true,
            keep_ratio: true,
            angle: 90.0,
            watermark: "ScreenCraft".into(),
            watermark_op: 30,
            watermark_tile: true,
            curl_size: 18.0,
            spot_dim: 60,
            spot_blur: true,
        }
    }
}

pub fn border(img: &RgbaImage, w: u32, col: Col) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(img.width() + 2 * w, img.height() + 2 * w, Rgba(col));
    imageops::overlay(&mut out, img, w as i64, w as i64);
    out
}

pub fn shadow(img: &RgbaImage, dx: i32, dy: i32, blur: u32, op: u8) -> RgbaImage {
    let pad = (blur * 2) as i32 + dx.abs().max(dy.abs());
    let (w, h) = (img.width() as i32 + pad * 2, img.height() as i32 + pad * 2);
    let mut sh = Pixmap::new(w as u32, h as u32).unwrap();
    let src = to_pixmap(img);
    // shadow silhouette from the image's alpha
    let mut sil = src.clone();
    for p in sil.pixels_mut() {
        let a = (p.alpha() as u32 * op as u32 / 100) as u8;
        *p = PremultipliedColorU8::from_rgba(0, 0, 0, a).unwrap();
    }
    sh.draw_pixmap(
        pad + dx,
        pad + dy,
        sil.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    render::box_blur(&mut sh, (blur / 2).max(1), 3);
    sh.draw_pixmap(
        pad,
        pad,
        src.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    from_pixmap(&sh)
}

/// Pseudo random but repeatable numbers for torn edges.
fn noise(i: u32) -> f32 {
    let mut x = i.wrapping_mul(747796405).wrapping_add(2891336453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
    ((x >> 22) ^ x) as f32 / u32::MAX as f32
}

fn edge_profile(kind: EdgeKind, t: u32, size: f32) -> f32 {
    let s = size;
    match kind {
        EdgeKind::Torn => {
            let a = noise(t / 3) * 0.6 + noise(t / 9 + 1000) * 0.4;
            let b = noise(t / 3 + 1) * 0.6 + noise(t / 9 + 1001) * 0.4;
            let f = (t % 3) as f32 / 3.0;
            s * 0.25 + (a * (1.0 - f) + b * f) * s * 0.75
        }
        EdgeKind::Wave => s * 0.5 + (t as f32 / (s * 1.6)).sin() * s * 0.45,
        EdgeKind::Saw => {
            let p = s * 1.4;
            let f = (t as f32 % p) / p;
            s * (0.1 + 0.85 * f)
        }
        EdgeKind::Sharktooth => {
            let p = s * 1.6;
            let f = (t as f32 % p) / p;
            s * (0.1 + 0.85 * (1.0 - (f * 2.0 - 1.0).abs()))
        }
        EdgeKind::Fade => s,
    }
}

/// Edge effect: cuts a decorative edge on the chosen sides (top, left, bottom, right).
pub fn edge(
    img: &RgbaImage,
    kind: EdgeKind,
    size: u32,
    sides: [bool; 4],
    with_shadow: bool,
) -> RgbaImage {
    let mut out = img.clone();
    let (w, h) = (img.width(), img.height());
    let s = size.max(2) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut alpha = 1.0f32;
            // top, left, bottom, right
            let dists = [y as f32, x as f32, (h - 1 - y) as f32, (w - 1 - x) as f32];
            let along = [x, y, x, y];
            for i in 0..4 {
                if !sides[i] {
                    continue;
                }
                let d = dists[i];
                if d > s * 1.2 {
                    continue;
                }
                if kind == EdgeKind::Fade {
                    alpha = alpha.min((d / s).clamp(0.0, 1.0));
                } else {
                    let lim = edge_profile(kind, along[i] + i as u32 * 7919, s);
                    let a = (d - lim + 0.5).clamp(0.0, 1.0);
                    alpha = alpha.min(a);
                }
            }
            if alpha < 1.0 {
                let p = out.get_pixel_mut(x, y);
                p.0[3] = (p.0[3] as f32 * alpha) as u8;
            }
        }
    }
    if with_shadow {
        shadow(&out, 3, 3, 6, 45)
    } else {
        out
    }
}

pub fn filter(img: &RgbaImage, kind: FilterKind, amount: f32) -> RgbaImage {
    let mut out = img.clone();
    match kind {
        FilterKind::Soften => {
            let mut pm = to_pixmap(img);
            render::box_blur(&mut pm, (1.0 + amount / 25.0) as u32, 2);
            return from_pixmap(&pm);
        }
        FilterKind::Sharpen => {
            let k = amount / 50.0;
            let blurred = {
                let mut pm = to_pixmap(img);
                render::box_blur(&mut pm, 1, 2);
                from_pixmap(&pm)
            };
            for (o, (a, b)) in out.pixels_mut().zip(img.pixels().zip(blurred.pixels())) {
                for c in 0..3 {
                    let v = a.0[c] as f32 + (a.0[c] as f32 - b.0[c] as f32) * k * 1.5;
                    o.0[c] = v.clamp(0.0, 255.0) as u8;
                }
            }
        }
        FilterKind::Opacity => {
            for p in out.pixels_mut() {
                p.0[3] = (p.0[3] as f32 * (amount / 100.0).clamp(0.0, 1.0)) as u8;
            }
        }
        FilterKind::Monochrome => {
            let th = (amount / 100.0 * 255.0) as u8;
            for p in out.pixels_mut() {
                let l = luma(p.0);
                let v = if l >= th { 255 } else { 0 };
                p.0[0] = v;
                p.0[1] = v;
                p.0[2] = v;
            }
        }
        FilterKind::Grayscale => {
            for p in out.pixels_mut() {
                let l = luma(p.0);
                p.0[0] = l;
                p.0[1] = l;
                p.0[2] = l;
            }
        }
        FilterKind::Invert => {
            for p in out.pixels_mut() {
                for channel in &mut p.0[..3] {
                    *channel = 255 - *channel;
                }
            }
        }
        FilterKind::Sepia => {
            for p in out.pixels_mut() {
                let (r, g, b) = (p.0[0] as f32, p.0[1] as f32, p.0[2] as f32);
                p.0[0] = (r * 0.393 + g * 0.769 + b * 0.189).min(255.0) as u8;
                p.0[1] = (r * 0.349 + g * 0.686 + b * 0.168).min(255.0) as u8;
                p.0[2] = (r * 0.272 + g * 0.534 + b * 0.131).min(255.0) as u8;
            }
        }
    }
    out
}

fn luma(c: [u8; 4]) -> u8 {
    (0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32) as u8
}

pub fn caption(img: &RgbaImage, text: &str, top: bool, size: f32, fg: Col, bg: Col) -> RgbaImage {
    let px = render::pt_to_px(size);
    let (font, _, _) = render::get_font("Segoe UI", false, false);
    let padding = (img.width().saturating_sub(1) / 2).min(10) as f32;
    let width = img.width() as f32 - 2. * padding;
    let lay = render::layout_text(&font, px, text, Some(width));
    let band = (lay.line_h * lay.lines.len() as f32 + 16.0).ceil() as u32;
    let mut out = RgbaImage::from_pixel(img.width(), img.height() + band, Rgba(bg));
    imageops::overlay(&mut out, img, 0, if top { band as i64 } else { 0 });
    let mut pm = to_pixmap(&out);
    let y0 = if top { 0.0 } else { img.height() as f32 };
    let Some(area) = Rect::from_xywh(padding, y0 + 8.0, width, band as f32 - 16.0) else {
        return out;
    };
    let spec = TextSpec {
        text,
        family: "Segoe UI",
        size_pt: size,
        bold: false,
        italic: false,
        underline: false,
        color: fg,
        outline: [0, 0, 0, 0],
        outline_w: 0.0,
        halign: HAlign::Center,
        valign: VAlign::Center,
        wrap: true,
    };
    draw_text(&mut pm, &spec, area);
    from_pixmap(&pm)
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        if t < 0.0 {
            t += 1.0
        }
        if t > 1.0 {
            t -= 1.0
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

/// brightness/contrast/saturation in −100…100, hue in degrees, gamma 0.1…5.
pub fn color_adjust(
    img: &RgbaImage,
    bright: f32,
    contrast: f32,
    sat: f32,
    hue: f32,
    gamma: f32,
) -> RgbaImage {
    let mut out = img.clone();
    let c = (100.0 + contrast) / 100.0;
    for p in out.pixels_mut() {
        let mut r = p.0[0] as f32 / 255.0;
        let mut g = p.0[1] as f32 / 255.0;
        let mut b = p.0[2] as f32 / 255.0;
        if sat != 0.0 || hue != 0.0 {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            let h2 = (h + hue / 360.0).rem_euclid(1.0);
            let s2 = (s * (1.0 + sat / 100.0)).clamp(0.0, 1.0);
            let (r2, g2, b2) = hsl_to_rgb(h2, s2, l);
            r = r2;
            g = g2;
            b = b2;
        }
        for v in [&mut r, &mut g, &mut b] {
            *v = (*v - 0.5) * c * c + 0.5 + bright / 100.0;
            *v = v.clamp(0.0, 1.0).powf(1.0 / gamma.max(0.1));
        }
        p.0[0] = (r * 255.0) as u8;
        p.0[1] = (g * 255.0) as u8;
        p.0[2] = (b * 255.0) as u8;
    }
    out
}

pub fn color_close(a: [u8; 4], b: Col, tol: f32) -> bool {
    let t = tol * 2.55;
    (a[0] as f32 - b[0] as f32).abs() <= t
        && (a[1] as f32 - b[1] as f32).abs() <= t
        && (a[2] as f32 - b[2] as f32).abs() <= t
}

pub fn color_replace(img: &RgbaImage, from: Col, to: Col, tol: f32, swap: bool) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        if color_close(p.0, from, tol) {
            p.0 = [to[0], to[1], to[2], p.0[3].min(to[3].max(1))];
            if to[3] == 0 {
                p.0[3] = 0;
            }
        } else if swap && color_close(p.0, to, tol) {
            p.0 = [from[0], from[1], from[2], p.0[3]];
        }
    }
    out
}

pub fn scaled_size(w: u32, h: u32, percent: f32) -> (u32, u32) {
    let scale = |n: u32| ((n as f32 * percent / 100.).round() as u32).max(1);
    (scale(w), scale(h))
}

/// Bound both axes, including the dimension calculated from the aspect ratio.
pub fn proportional_size(w: u32, h: u32, requested_w: u32) -> (u32, u32) {
    let k = (requested_w as f64 / w.max(1) as f64).min(16000. / w.max(h).max(1) as f64);
    let scale = |n: u32| ((n as f64 * k).round() as u32).clamp(1, 16000);
    (scale(w), scale(h))
}

pub fn resize(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    imageops::resize(img, w.max(1), h.max(1), imageops::FilterType::Lanczos3)
}

pub fn rotate_any(img: &RgbaImage, deg: f32) -> RgbaImage {
    let d = deg.rem_euclid(360.0);
    if (d - 90.0).abs() < 0.01 {
        return imageops::rotate90(img);
    }
    if (d - 180.0).abs() < 0.01 {
        return imageops::rotate180(img);
    }
    if (d - 270.0).abs() < 0.01 {
        return imageops::rotate270(img);
    }
    if d.abs() < 0.01 {
        return img.clone();
    }
    let rad = d.to_radians();
    let (w, h) = (img.width() as f32, img.height() as f32);
    let nw = (w * rad.cos().abs() + h * rad.sin().abs()).ceil();
    let nh = (w * rad.sin().abs() + h * rad.cos().abs()).ceil();
    let mut out = Pixmap::new(nw as u32, nh as u32).unwrap();
    let src = to_pixmap(img);
    let t = Transform::from_translate(nw / 2.0, nh / 2.0)
        .pre_rotate(d)
        .pre_translate(-w / 2.0, -h / 2.0);
    out.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        },
        t,
        None,
    );
    from_pixmap(&out)
}

pub fn watermark(img: &RgbaImage, text: &str, op: u8, tile: bool) -> RgbaImage {
    let mut pm = to_pixmap(img);
    let (w, h) = (img.width() as f32, img.height() as f32);
    let size = (w.min(h) / 10.0).clamp(10.0, 96.0);
    let col = [255, 255, 255, (op as u32 * 255 / 100) as u8];
    let outline = [0, 0, 0, (op as u32 * 160 / 100) as u8];
    let spec = TextSpec {
        text,
        family: "Arial",
        size_pt: size,
        bold: true,
        italic: false,
        underline: false,
        color: col,
        outline,
        outline_w: 1.0,
        halign: HAlign::Center,
        valign: VAlign::Center,
        wrap: false,
    };
    if tile {
        let mut layer = Pixmap::new(img.width(), img.height()).unwrap();
        let step_x = size * text.chars().count().max(4) as f32 * 0.9;
        let step_y = size * 3.0;
        let mut y = -step_y;
        let mut row = 0;
        while y < h + step_y {
            let mut x = -step_x + if row % 2 == 1 { step_x / 2.0 } else { 0.0 };
            while x < w + step_x {
                if let Some(r) = Rect::from_xywh(x, y, step_x, step_y) {
                    draw_text(&mut layer, &spec, r);
                }
                x += step_x;
            }
            y += step_y;
            row += 1;
        }
        pm.draw_pixmap(
            0,
            0,
            layer.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    } else if let Some(r) = Rect::from_xywh(0.0, 0.0, w, h) {
        draw_text(&mut pm, &spec, r);
    }
    from_pixmap(&pm)
}

/// Auto trim: removes uniform borders of the same colour as the corner pixel.
pub fn trim(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    if w < 3 || h < 3 {
        return img.clone();
    }
    let c = img.get_pixel(0, 0).0;
    let same = |x: u32, y: u32| {
        let p = img.get_pixel(x, y).0;
        (0..4).all(|i| (p[i] as i32 - c[i] as i32).abs() <= 6)
    };
    let mut top = 0;
    while top < h - 1 && (0..w).all(|x| same(x, top)) {
        top += 1;
    }
    if top == h - 1 && (0..w).all(|x| same(x, top)) {
        return img.clone();
    }
    let mut bottom = h - 1;
    while bottom > top && (0..w).all(|x| same(x, bottom)) {
        bottom -= 1;
    }
    let mut left = 0;
    while left < w - 1 && (top..=bottom).all(|y| same(left, y)) {
        left += 1;
    }
    let mut right = w - 1;
    while right > left && (top..=bottom).all(|y| same(right, y)) {
        right -= 1;
    }
    imageops::crop_imm(img, left, top, right - left + 1, bottom - top + 1).to_image()
}

pub fn page_curl(img: &RgbaImage, size_pct: f32) -> RgbaImage {
    let mut pm = to_pixmap(img);
    let (w, h) = (img.width() as f32, img.height() as f32);
    let s = w.min(h) * size_pct / 100.0;
    // cut the corner away
    let mut pb = PathBuilder::new();
    pb.move_to(w - s, h);
    pb.line_to(w, h - s);
    pb.line_to(w, h);
    pb.close();
    if let Some(p) = pb.finish() {
        let paint = Paint {
            blend_mode: BlendMode::Clear,
            ..Default::default()
        };
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
    // the curled flap
    let mut pb = PathBuilder::new();
    pb.move_to(w - s, h);
    pb.quad_to(w - s * 0.55, h - s * 0.55, w, h - s);
    pb.quad_to(w - s * 0.75, h - s * 0.75, w - s, h);
    pb.close();
    if let Some(p) = pb.finish() {
        let grad = LinearGradient::new(
            Point::from_xy(w - s, h - s),
            Point::from_xy(w - s * 0.5, h - s * 0.5),
            vec![
                GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 255)),
                GradientStop::new(1.0, Color::from_rgba8(170, 170, 170, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        );
        let mut paint = Paint::default();
        if let Some(g) = grad {
            paint.shader = g;
        }
        paint.anti_alias = true;
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        let st = Stroke {
            width: 1.0,
            ..Default::default()
        };
        pm.stroke_path(
            &p,
            &render::paint([120, 120, 120, 200]),
            &st,
            Transform::identity(),
            None,
        );
    }
    from_pixmap(&pm)
}

/// Spotlight: dims (and optionally blurs) everything outside the rectangle.
pub fn spotlight(img: &RgbaImage, r: R, dim: u8, blur: bool) -> RgbaImage {
    let n = norm(r);
    let mut outside = to_pixmap(img);
    if blur {
        render::box_blur(&mut outside, 4, 3);
    }
    let a = (dim as u32 * 255 / 100) as u8;
    let mut dark = Pixmap::new(img.width(), img.height()).unwrap();
    dark.fill(Color::from_rgba8(0, 0, 0, a));
    outside.draw_pixmap(
        0,
        0,
        dark.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    let src = to_pixmap(img);
    let mut mask = Mask::new(img.width(), img.height()).unwrap();
    if let Some(rect) = Rect::from_ltrb(n[0], n[1], n[2], n[3]) {
        mask.fill_path(
            &PathBuilder::from_rect(rect),
            FillRule::Winding,
            true,
            Transform::identity(),
        );
    }
    outside.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        Some(&mask),
    );
    from_pixmap(&outside)
}

/// Flood fill on the image starting at (x, y) with tolerance in percent (Fill tool).
pub fn flood_mask(img: &RgbaImage, x: u32, y: u32, tol: f32) -> Vec<bool> {
    let (w, h) = (img.width(), img.height());
    let mut mask = vec![false; (w * h) as usize];
    if x >= w || y >= h {
        return mask;
    }
    let target = img.get_pixel(x, y).0;
    let t = tol * 2.55;
    let close = |p: [u8; 4]| (0..4).all(|i| (p[i] as f32 - target[i] as f32).abs() <= t);
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        let idx = (cy * w + cx) as usize;
        if mask[idx] || !close(img.get_pixel(cx, cy).0) {
            continue;
        }
        // scanline
        let mut lx = cx;
        while lx > 0 && !mask[(cy * w + lx - 1) as usize] && close(img.get_pixel(lx - 1, cy).0) {
            lx -= 1;
        }
        let mut rx = cx;
        while rx + 1 < w && !mask[(cy * w + rx + 1) as usize] && close(img.get_pixel(rx + 1, cy).0)
        {
            rx += 1;
        }
        for xx in lx..=rx {
            mask[(cy * w + xx) as usize] = true;
            if cy > 0 && !mask[((cy - 1) * w + xx) as usize] {
                stack.push((xx, cy - 1));
            }
            if cy + 1 < h && !mask[((cy + 1) * w + xx) as usize] {
                stack.push((xx, cy + 1));
            }
        }
    }
    mask
}

/// Cut Out tool: removes the rows (horizontal band) or columns (vertical band) between a and b
/// and joins the two parts with the chosen edge.
pub fn cut_out(
    img: &RgbaImage,
    horizontal_band: bool,
    a: u32,
    b: u32,
    edge_kind: CutEdge,
) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    let (a, b) = (a.min(b), a.max(b));
    let out = if horizontal_band {
        let b = b.min(h);
        let a = a.min(b);
        let nh = h - (b - a);
        let mut out = RgbaImage::new(w, nh.max(1));
        imageops::overlay(
            &mut out,
            &imageops::crop_imm(img, 0, 0, w, a).to_image(),
            0,
            0,
        );
        imageops::overlay(
            &mut out,
            &imageops::crop_imm(img, 0, b, w, h - b).to_image(),
            0,
            a as i64,
        );
        out
    } else {
        let b = b.min(w);
        let a = a.min(b);
        let nw = w - (b - a);
        let mut out = RgbaImage::new(nw.max(1), h);
        imageops::overlay(
            &mut out,
            &imageops::crop_imm(img, 0, 0, a, h).to_image(),
            0,
            0,
        );
        imageops::overlay(
            &mut out,
            &imageops::crop_imm(img, b, 0, w - b, h).to_image(),
            a as i64,
            0,
        );
        out
    };
    if edge_kind == CutEdge::None {
        return out;
    }
    // draw the seam: a gap of the chosen edge shape along the join line
    let mut out = out;
    let seam = a as i32;
    let amp = 6.0f32;
    let len = if horizontal_band {
        out.width()
    } else {
        out.height()
    };
    for t in 0..len {
        let off = match edge_kind {
            CutEdge::Tear => (noise(t / 2) - 0.5) * amp * 2.0,
            CutEdge::Wave => (t as f32 / 9.0).sin() * amp,
            CutEdge::Saw => ((t as f32 % 16.0) / 16.0 - 0.5) * amp * 2.0,
            CutEdge::Sharktooth => (1.0 - ((t as f32 % 18.0) / 9.0 - 1.0).abs() - 0.5) * amp * 2.0,
            _ => 0.0,
        };
        let gap = if edge_kind == CutEdge::Fade { 10 } else { 3 };
        for g in -gap..=gap {
            let pos = seam + off as i32 + g;
            let (x, y) = if horizontal_band {
                (t as i32, pos)
            } else {
                (pos, t as i32)
            };
            if x >= 0 && y >= 0 && (x as u32) < out.width() && (y as u32) < out.height() {
                let p = out.get_pixel_mut(x as u32, y as u32);
                if edge_kind == CutEdge::Fade {
                    let f = (g.abs() as f32 / gap as f32).clamp(0.0, 1.0);
                    for channel in &mut p.0[..3] {
                        *channel = (*channel as f32 * f + 255.0 * (1.0 - f)) as u8;
                    }
                } else {
                    p.0 = [0; 4];
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_crops_accept_captions_and_uniform_auto_trim_preserves_dimensions() {
        for w in [1, 2, 8, 19, 20, 21, 100] {
            let img = RgbaImage::from_pixel(w, 16, Rgba([40, 100, 160, 255]));
            assert_eq!(trim(&img), img);
            for top in [true, false] {
                let labeled = caption(&img, "Schritt 1", top, 12., [255; 4], [0, 0, 0, 255]);
                assert_eq!(labeled.width(), w);
                assert!(labeled.height() > img.height());
            }
            for filter_kind in FilterKind::all() {
                assert_eq!(
                    filter(&img, *filter_kind, 50.).dimensions(),
                    img.dimensions()
                );
            }
            for edge_kind in EdgeKind::all() {
                assert_eq!(
                    edge(&img, *edge_kind, 10, [true; 4], false).dimensions(),
                    img.dimensions()
                );
            }
        }
    }
}
