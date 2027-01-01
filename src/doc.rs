//! Document model: the captured image, the annotation objects drawn on top of it, undo/redo
//! and the project file format (.scraft).

use base64::Engine;
use image::RgbaImage;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

pub type Col = [u8; 4];
pub type P = [f32; 2];
/// Rectangle as x0, y0, x1, y1 (not necessarily normalised while dragging).
pub type R = [f32; 4];

pub fn norm(r: R) -> R {
    [
        r[0].min(r[2]),
        r[1].min(r[3]),
        r[0].max(r[2]),
        r[1].max(r[3]),
    ]
}
pub fn rw(r: R) -> f32 {
    (r[2] - r[0]).abs()
}
pub fn rh(r: R) -> f32 {
    (r[3] - r[1]).abs()
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Hash)]
pub enum Tool {
    Favorites,
    Arrow,
    Text,
    Callout,
    Shape,
    Stamp,
    Step,
    Highlight,
    Blur,
    Crop,
    Selection,
    Move,
    Pen,
    Line,
    Fill,
    Eraser,
    Magnify,
    MagicWand,
    CutOut,
    Simplify,
    Cursor,
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Favorites => "Favoriten",
            Tool::Arrow => "Pfeil",
            Tool::Text => "Text",
            Tool::Callout => "Legende",
            Tool::Shape => "Form",
            Tool::Stamp => "Stempel",
            Tool::Step => "Schritt",
            Tool::Highlight => "Marker",
            Tool::Blur => "Unschärfe",
            Tool::Crop => "Zuschneiden",
            Tool::Selection => "Auswahl",
            Tool::Move => "Verschieben",
            Tool::Pen => "Stift",
            Tool::Line => "Linie",
            Tool::Fill => "Füllen",
            Tool::Eraser => "Radierer",
            Tool::Magnify => "Lupe",
            Tool::MagicWand => "Zauberstab",
            Tool::CutOut => "Ausschneiden",
            Tool::Simplify => "Vereinfachen",
            Tool::Cursor => "Cursor",
        }
    }
    pub fn hint(&self) -> &'static str {
        match self {
            Tool::Favorites => "Ihre markierten Lieblings-Schnellstile aller Werkzeuge",
            Tool::Arrow => "Ziehen, um einen Pfeil zu zeichnen",
            Tool::Text => "Ziehen oder klicken, um ein Textfeld anzulegen",
            Tool::Callout => "Ziehen, um eine Legende (Sprechblase) anzulegen; den gelben Griff an die Spitze ziehen",
            Tool::Shape => "Ziehen, um ein Rechteck, eine Ellipse oder ein Vieleck zu zeichnen",
            Tool::Stamp => "Klicken oder ziehen, um einen Stempel zu setzen",
            Tool::Step => "Klicken, um nummerierte Schritte zu setzen (zählt automatisch weiter)",
            Tool::Highlight => "Ziehen, um einen Bereich farbig hervorzuheben",
            Tool::Blur => "Ziehen, um einen Bereich unkenntlich zu machen",
            Tool::Crop => "Ziehen und Eingabe drücken, um das Bild zuzuschneiden",
            Tool::Selection => "Bereich auswählen; Entf löscht, Ziehen verschiebt, Strg+C kopiert",
            Tool::Move => "Objekte anklicken, verschieben, in der Größe ändern",
            Tool::Pen => "Freihand zeichnen",
            Tool::Line => "Ziehen, um eine gerade Linie zu zeichnen",
            Tool::Fill => "Klicken, um eine Fläche mit Farbe zu füllen",
            Tool::Eraser => "Ziehen, um Bildteile transparent zu radieren",
            Tool::Magnify => "Ziehen, um einen Bereich vergrößert darzustellen",
            Tool::MagicWand => "Klicken, um gleichfarbige Flächen auszuwählen (Umschalt: hinzufügen)",
            Tool::CutOut => "Waagrecht oder senkrecht ziehen, um einen Streifen herauszuschneiden",
            Tool::Simplify => "Ziehen, um Bereiche durch einfarbige Flächen zu ersetzen",
            Tool::Cursor => "Klicken, um einen Mauszeiger einzufügen",
        }
    }
    /// Tools shown directly in the toolbar; the rest live under "Mehr".
    pub fn main_tools() -> &'static [Tool] {
        &[
            Tool::Favorites,
            Tool::Arrow,
            Tool::Text,
            Tool::Callout,
            Tool::Shape,
            Tool::Stamp,
            Tool::Step,
            Tool::Highlight,
            Tool::Blur,
            Tool::Crop,
            Tool::Selection,
            Tool::Move,
        ]
    }
    pub fn more_tools() -> &'static [Tool] {
        &[
            Tool::Pen,
            Tool::Line,
            Tool::Fill,
            Tool::Eraser,
            Tool::Magnify,
            Tool::MagicWand,
            Tool::CutOut,
            Tool::Simplify,
            Tool::Cursor,
        ]
    }
    /// Tools that work on the pixels of the image rather than creating objects.
    pub fn is_pixel_tool(&self) -> bool {
        matches!(
            self,
            Tool::Crop
                | Tool::Selection
                | Tool::Fill
                | Tool::Eraser
                | Tool::MagicWand
                | Tool::CutOut
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[expect(
    clippy::enum_variant_names,
    reason = "Dash, DashDot and DashDotDot are stored verbatim in existing .scraft projects and user styles"
)]
pub enum Dash {
    Solid,
    Dash,
    Dot,
    DashDot,
    DashDotDot,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Cap {
    Flat,
    Round,
    RoundAnchor,
    SquareAnchor,
    DiamondAnchor,
    TArrow,
    Equilateral,
    Barbed,
    LineArrow,
    Rounded,
}
impl Cap {
    pub fn all() -> &'static [Cap] {
        &[
            Cap::Flat,
            Cap::Round,
            Cap::Equilateral,
            Cap::Barbed,
            Cap::LineArrow,
            Cap::Rounded,
            Cap::RoundAnchor,
            Cap::SquareAnchor,
            Cap::DiamondAnchor,
            Cap::TArrow,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            Cap::Flat => "Keine",
            Cap::Round => "Rund",
            Cap::RoundAnchor => "Kreis",
            Cap::SquareAnchor => "Quadrat",
            Cap::DiamondAnchor => "Raute",
            Cap::TArrow => "T-Balken",
            Cap::Equilateral => "Pfeil (gleichseitig)",
            Cap::Barbed => "Pfeil (Widerhaken)",
            Cap::LineArrow => "Pfeil (Linie)",
            Cap::Rounded => "Pfeil (abgerundet)",
        }
    }
    pub fn is_arrow(&self) -> bool {
        matches!(self, Cap::Equilateral | Cap::Barbed | Cap::Rounded)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ShapeKind {
    Rect,
    RoundRect,
    Ellipse,
    Polygon,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum CalloutKind {
    RoundRectArrow,
    Speech,
    Thought,
    ArrowBox,
    Rect,
    Cloud,
}
impl CalloutKind {
    pub fn all() -> &'static [CalloutKind] {
        &[
            CalloutKind::RoundRectArrow,
            CalloutKind::Speech,
            CalloutKind::Thought,
            CalloutKind::ArrowBox,
            CalloutKind::Rect,
            CalloutKind::Cloud,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            CalloutKind::RoundRectArrow => "Abgerundet mit Spitze",
            CalloutKind::Speech => "Sprechblase",
            CalloutKind::Thought => "Gedankenblase",
            CalloutKind::ArrowBox => "Pfeilfeld",
            CalloutKind::Rect => "Rechteck mit Spitze",
            CalloutKind::Cloud => "Rahmen (Ballon)",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum StepStyle {
    Circle,
    Square,
    CirclePointed,
    SquarePointed,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SeqType {
    Number,
    Upper,
    Lower,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum BlurKind {
    Smooth,
    Pixelate,
    Solid,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum HAlign {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum VAlign {
    Top,
    Center,
    Bottom,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SelShape {
    Rect,
    Ellipse,
    Freehand,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum CutEdge {
    None,
    Fade,
    Tear,
    Sharktooth,
    Wave,
    Saw,
}
impl CutEdge {
    pub fn all() -> &'static [CutEdge] {
        &[
            CutEdge::None,
            CutEdge::Fade,
            CutEdge::Tear,
            CutEdge::Sharktooth,
            CutEdge::Wave,
            CutEdge::Saw,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            CutEdge::None => "Glatt",
            CutEdge::Fade => "Verblassen",
            CutEdge::Tear => "Gerissen",
            CutEdge::Sharktooth => "Haifischzahn",
            CutEdge::Wave => "Welle",
            CutEdge::Saw => "Säge",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum StampKind {
    Check,
    Cross,
    Star,
    Warning,
    Info,
    Question,
    Heart,
    ThumbUp,
    ArrowRight,
    ArrowLeft,
    ArrowUp,
    ArrowDown,
    Plus,
    Minus,
    Exclamation,
    Badge,
}
impl StampKind {
    pub fn all() -> &'static [StampKind] {
        &[
            StampKind::Check,
            StampKind::Cross,
            StampKind::Star,
            StampKind::Warning,
            StampKind::Info,
            StampKind::Question,
            StampKind::Heart,
            StampKind::ThumbUp,
            StampKind::ArrowRight,
            StampKind::ArrowLeft,
            StampKind::ArrowUp,
            StampKind::ArrowDown,
            StampKind::Plus,
            StampKind::Minus,
            StampKind::Exclamation,
            StampKind::Badge,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            StampKind::Check => "Haken",
            StampKind::Cross => "Kreuz",
            StampKind::Star => "Stern",
            StampKind::Warning => "Warnung",
            StampKind::Info => "Info",
            StampKind::Question => "Frage",
            StampKind::Heart => "Herz",
            StampKind::ThumbUp => "Daumen hoch",
            StampKind::ArrowRight => "Pfeil rechts",
            StampKind::ArrowLeft => "Pfeil links",
            StampKind::ArrowUp => "Pfeil hoch",
            StampKind::ArrowDown => "Pfeil runter",
            StampKind::Plus => "Plus",
            StampKind::Minus => "Minus",
            StampKind::Exclamation => "Achtung",
            StampKind::Badge => "Neu",
        }
    }
}

/// Every property a tool or an object can carry (one struct for all tools, like the
/// original's quick-style records).
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Style {
    pub fg: Col,
    pub bg: Col,
    pub text: Col,
    pub outline: Col,
    pub stroke: f32,
    pub opacity: u8,
    pub dash: Dash,
    pub start: Cap,
    pub end: Cap,
    pub shadow: bool,
    pub font: String,
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub outline_w: f32,
    pub halign: HAlign,
    pub valign: VAlign,
    pub shape: ShapeKind,
    pub callout: CalloutKind,
    pub step_style: StepStyle,
    pub seq: SeqType,
    pub step_size: f32,
    pub blur: BlurKind,
    pub blur_amount: f32,
    pub magnify: f32,
    pub tolerance: f32,
    pub pen_round: bool,
    pub smoothing: bool,
    pub padding: f32,
    pub stamp: StampKind,
    pub cut_edge: CutEdge,
    pub sel_shape: SelShape,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fg: [0xFC, 0x42, 0x42, 255],
            bg: [0, 0, 0, 0],
            text: [255, 255, 255, 255],
            outline: [255, 255, 255, 255],
            stroke: 4.0,
            opacity: 100,
            dash: Dash::Solid,
            start: Cap::Flat,
            end: Cap::Flat,
            shadow: true,
            font: "Arial".into(),
            font_size: 14.0,
            bold: false,
            italic: false,
            underline: false,
            outline_w: 0.0,
            halign: HAlign::Center,
            valign: VAlign::Center,
            shape: ShapeKind::Rect,
            callout: CalloutKind::RoundRectArrow,
            step_style: StepStyle::Circle,
            seq: SeqType::Number,
            step_size: 36.0,
            blur: BlurKind::Smooth,
            blur_amount: 50.0,
            magnify: 200.0,
            tolerance: 10.0,
            pen_round: true,
            smoothing: false,
            padding: 6.0,
            stamp: StampKind::Check,
            cut_edge: CutEdge::Saw,
            sel_shape: SelShape::Rect,
        }
    }
}

/// An image carried inside an object (a moved piece of the capture, a pasted picture).
#[derive(Clone)]
pub struct SImg(pub Arc<RgbaImage>);

impl Serialize for SImg {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let png = png_b64(&self.0).map_err(serde::ser::Error::custom)?;
        s.serialize_str(&png)
    }
}
impl<'de> Deserialize<'de> for SImg {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        let img = png_from_b64(&s).map_err(serde::de::Error::custom)?;
        Ok(SImg(Arc::new(img)))
    }
}

fn png_b64(img: &RgbaImage) -> image::ImageResult<String> {
    let mut buf = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
    Ok(base64::engine::general_purpose::STANDARD.encode(buf))
}
pub fn png_from_b64(s: &str) -> Result<RgbaImage, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(s)
        .map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    Ok(img.to_rgba8())
}

#[derive(Clone, Serialize, Deserialize)]
pub enum ObjKind {
    Arrow { a: P, b: P },
    Line { a: P, b: P },
    Shape { r: R, pts: Vec<P> },
    Highlight { r: R },
    Pen { pts: Vec<P> },
    Text { r: R, text: String },
    Callout { r: R, tail: P, text: String },
    Step { c: P, label: String },
    Stamp { r: R },
    Blur { r: R },
    Magnify { r: R, src: P },
    Cursor { p: P },
    Image { r: R, img: SImg },
    Simplify { r: R, color: Col },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Obj {
    pub kind: ObjKind,
    pub style: Style,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    /// Rectangle corner/edge handles: 0..8 = tl, t, tr, r, br, b, bl, l
    Rect(u8),
    A,
    B,
    Tail,
    Src,
}

impl Obj {
    pub fn rect(&self) -> Option<R> {
        match &self.kind {
            ObjKind::Shape { r, .. }
            | ObjKind::Highlight { r }
            | ObjKind::Text { r, .. }
            | ObjKind::Callout { r, .. }
            | ObjKind::Stamp { r }
            | ObjKind::Blur { r }
            | ObjKind::Magnify { r, .. }
            | ObjKind::Image { r, .. }
            | ObjKind::Simplify { r, .. } => Some(*r),
            _ => None,
        }
    }
    pub fn set_rect(&mut self, nr: R) {
        match &mut self.kind {
            ObjKind::Shape { r, pts } => {
                // scale polygon points with the rect
                if !pts.is_empty() {
                    let o = norm(*r);
                    let n = norm(nr);
                    let sx = if rw(o) > 0.0 { rw(n) / rw(o) } else { 1.0 };
                    let sy = if rh(o) > 0.0 { rh(n) / rh(o) } else { 1.0 };
                    for p in pts.iter_mut() {
                        p[0] = n[0] + (p[0] - o[0]) * sx;
                        p[1] = n[1] + (p[1] - o[1]) * sy;
                    }
                }
                *r = nr;
            }
            ObjKind::Highlight { r }
            | ObjKind::Text { r, .. }
            | ObjKind::Callout { r, .. }
            | ObjKind::Stamp { r }
            | ObjKind::Blur { r }
            | ObjKind::Image { r, .. }
            | ObjKind::Simplify { r, .. } => *r = nr,
            ObjKind::Magnify { r, src } => {
                let oc = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
                let off = [src[0] - oc[0], src[1] - oc[1]];
                *r = nr;
                let nc = [(nr[0] + nr[2]) / 2.0, (nr[1] + nr[3]) / 2.0];
                *src = [nc[0] + off[0], nc[1] + off[1]];
            }
            _ => {}
        }
    }

    pub fn bounds(&self) -> R {
        let pad = self.style.stroke.max(1.0);
        match &self.kind {
            ObjKind::Arrow { a, b } | ObjKind::Line { a, b } => {
                let h = pad * 2.2 + 4.0;
                [
                    a[0].min(b[0]) - h,
                    a[1].min(b[1]) - h,
                    a[0].max(b[0]) + h,
                    a[1].max(b[1]) + h,
                ]
            }
            ObjKind::Pen { pts } => {
                let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for p in pts {
                    r[0] = r[0].min(p[0]);
                    r[1] = r[1].min(p[1]);
                    r[2] = r[2].max(p[0]);
                    r[3] = r[3].max(p[1]);
                }
                if pts.is_empty() {
                    return [0.0; 4];
                }
                [r[0] - pad, r[1] - pad, r[2] + pad, r[3] + pad]
            }
            ObjKind::Callout { r, tail, .. } => {
                let n = norm(*r);
                [
                    n[0].min(tail[0]) - pad,
                    n[1].min(tail[1]) - pad,
                    n[2].max(tail[0]) + pad,
                    n[3].max(tail[1]) + pad,
                ]
            }
            ObjKind::Step { c, .. } => {
                let s = self.style.step_size * 0.75;
                [c[0] - s, c[1] - s, c[0] + s, c[1] + s]
            }
            ObjKind::Cursor { p } => [p[0] - 22.0, p[1] - 22.0, p[0] + 26.0, p[1] + 34.0],
            ObjKind::Shape { r, .. } => {
                let n = norm(*r);
                [n[0] - pad, n[1] - pad, n[2] + pad, n[3] + pad]
            }
            _ => {
                let n = norm(self.rect().unwrap_or([0.0; 4]));
                [n[0] - pad, n[1] - pad, n[2] + pad, n[3] + pad]
            }
        }
    }

    pub fn hit(&self, p: P, tol: f32) -> bool {
        match &self.kind {
            ObjKind::Arrow { a, b } | ObjKind::Line { a, b } => {
                dist_seg(p, *a, *b) <= self.style.stroke / 2.0 + tol + 3.0
            }
            ObjKind::Pen { pts } => pts
                .windows(2)
                .any(|w| dist_seg(p, w[0], w[1]) <= self.style.stroke / 2.0 + tol + 2.0),
            ObjKind::Step { c, .. } => {
                let r = self.style.step_size / 2.0 + tol;
                (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) <= r * r
            }
            ObjKind::Cursor { p: c } => {
                p[0] >= c[0] - 6.0
                    && p[0] <= c[0] + 22.0
                    && p[1] >= c[1] - 6.0
                    && p[1] <= c[1] + 30.0
            }
            ObjKind::Callout { tail, .. } => {
                let n = norm(self.rect().unwrap());
                inside(p, n, tol)
                    || dist_seg(p, [(n[0] + n[2]) / 2.0, (n[1] + n[3]) / 2.0], *tail) < 8.0 + tol
            }
            ObjKind::Shape { r, .. } => {
                let n = norm(*r);
                let filled = self.style.bg[3] > 0;
                if filled {
                    inside(p, n, tol)
                } else {
                    let s = self.style.stroke / 2.0 + tol + 3.0;
                    inside(p, n, s) && !inside(p, [n[0] + s, n[1] + s, n[2] - s, n[3] - s], 0.0)
                }
            }
            _ => inside(p, norm(self.rect().unwrap_or([0.0; 4])), tol),
        }
    }

    pub fn translate(&mut self, d: P) {
        let mv = |q: &mut P| {
            q[0] += d[0];
            q[1] += d[1];
        };
        let mvr = |r: &mut R| {
            r[0] += d[0];
            r[1] += d[1];
            r[2] += d[0];
            r[3] += d[1];
        };
        match &mut self.kind {
            ObjKind::Arrow { a, b } | ObjKind::Line { a, b } => {
                mv(a);
                mv(b)
            }
            ObjKind::Pen { pts } => pts.iter_mut().for_each(mv),
            ObjKind::Shape { r, pts } => {
                mvr(r);
                pts.iter_mut().for_each(mv)
            }
            ObjKind::Callout { r, tail, .. } => {
                mvr(r);
                mv(tail)
            }
            ObjKind::Magnify { r, src } => {
                mvr(r);
                mv(src)
            }
            ObjKind::Step { c, .. } => mv(c),
            ObjKind::Cursor { p } => mv(p),
            ObjKind::Highlight { r }
            | ObjKind::Text { r, .. }
            | ObjKind::Stamp { r }
            | ObjKind::Blur { r }
            | ObjKind::Image { r, .. }
            | ObjKind::Simplify { r, .. } => mvr(r),
        }
    }

    pub fn handles(&self) -> Vec<(Handle, P)> {
        let mut v = Vec::new();
        match &self.kind {
            ObjKind::Arrow { a, b } | ObjKind::Line { a, b } => {
                v.push((Handle::A, *a));
                v.push((Handle::B, *b));
            }
            ObjKind::Pen { .. } | ObjKind::Step { .. } | ObjKind::Cursor { .. } => {}
            _ => {
                if let Some(r) = self.rect() {
                    let n = norm(r);
                    let (cx, cy) = ((n[0] + n[2]) / 2.0, (n[1] + n[3]) / 2.0);
                    let pts = [
                        [n[0], n[1]],
                        [cx, n[1]],
                        [n[2], n[1]],
                        [n[2], cy],
                        [n[2], n[3]],
                        [cx, n[3]],
                        [n[0], n[3]],
                        [n[0], cy],
                    ];
                    for (i, p) in pts.iter().enumerate() {
                        v.push((Handle::Rect(i as u8), *p));
                    }
                }
                if let ObjKind::Callout { tail, .. } = &self.kind {
                    v.push((Handle::Tail, *tail));
                }
                if let ObjKind::Magnify { src, .. } = &self.kind {
                    v.push((Handle::Src, *src));
                }
            }
        }
        v
    }

    pub fn drag_handle(&mut self, h: Handle, p: P) {
        match h {
            Handle::A => {
                if let ObjKind::Arrow { a, .. } | ObjKind::Line { a, .. } = &mut self.kind {
                    *a = p
                }
            }
            Handle::B => {
                if let ObjKind::Arrow { b, .. } | ObjKind::Line { b, .. } = &mut self.kind {
                    *b = p
                }
            }
            Handle::Tail => {
                if let ObjKind::Callout { tail, .. } = &mut self.kind {
                    *tail = p
                }
            }
            Handle::Src => {
                if let ObjKind::Magnify { src, .. } = &mut self.kind {
                    *src = p
                }
            }
            Handle::Rect(i) => {
                if let Some(r) = self.rect() {
                    let mut n = norm(r);
                    match i {
                        0 => {
                            n[0] = p[0];
                            n[1] = p[1]
                        }
                        1 => n[1] = p[1],
                        2 => {
                            n[2] = p[0];
                            n[1] = p[1]
                        }
                        3 => n[2] = p[0],
                        4 => {
                            n[2] = p[0];
                            n[3] = p[1]
                        }
                        5 => n[3] = p[1],
                        6 => {
                            n[0] = p[0];
                            n[3] = p[1]
                        }
                        _ => n[0] = p[0],
                    }
                    self.set_rect(n);
                }
            }
        }
    }

    pub fn text_mut(&mut self) -> Option<&mut String> {
        match &mut self.kind {
            ObjKind::Text { text, .. } | ObjKind::Callout { text, .. } => Some(text),
            _ => None,
        }
    }
    pub fn is_text(&self) -> bool {
        matches!(self.kind, ObjKind::Text { .. } | ObjKind::Callout { .. })
    }
    pub fn tool(&self) -> Tool {
        match self.kind {
            ObjKind::Arrow { .. } => Tool::Arrow,
            ObjKind::Line { .. } => Tool::Line,
            ObjKind::Shape { .. } => Tool::Shape,
            ObjKind::Highlight { .. } => Tool::Highlight,
            ObjKind::Pen { .. } => Tool::Pen,
            ObjKind::Text { .. } => Tool::Text,
            ObjKind::Callout { .. } => Tool::Callout,
            ObjKind::Step { .. } => Tool::Step,
            ObjKind::Stamp { .. } => Tool::Stamp,
            ObjKind::Blur { .. } => Tool::Blur,
            ObjKind::Magnify { .. } => Tool::Magnify,
            ObjKind::Cursor { .. } => Tool::Cursor,
            ObjKind::Image { .. } => Tool::Move,
            ObjKind::Simplify { .. } => Tool::Simplify,
        }
    }
}

pub fn inside(p: P, r: R, tol: f32) -> bool {
    p[0] >= r[0] - tol && p[0] <= r[2] + tol && p[1] >= r[1] - tol && p[1] <= r[3] + tol
}
pub fn dist_seg(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()
}

/// Step labels: 1,2,3 / A,B,C / a,b,c
pub fn step_label(seq: SeqType, n: usize) -> String {
    match seq {
        SeqType::Number => format!("{}", n),
        SeqType::Upper | SeqType::Lower => {
            let mut n = n;
            let mut s = Vec::new();
            while n > 0 {
                let r = (n - 1) % 26;
                s.push((b'A' + r as u8) as char);
                n = (n - 1) / 26;
            }
            let s: String = s.into_iter().rev().collect();
            if seq == SeqType::Lower {
                s.to_lowercase()
            } else {
                s
            }
        }
    }
}

#[derive(Clone)]
pub struct Snap {
    pub base: Arc<RgbaImage>,
    pub objs: Vec<Obj>,
    gif_frames: Vec<(Arc<RgbaImage>, u16)>,
    rev: u64,
}

#[derive(Clone, PartialEq)]
pub enum DocKind {
    Image,
    Gif,
}

pub struct Doc {
    pub id: u64,
    pub name: String,
    /// Library path without extension (…/Bibliothek/Aufnahme_2026-11-23_15-20-11)
    pub lib_path: PathBuf,
    pub base: Arc<RgbaImage>,
    pub objs: Vec<Obj>,
    pub undo: Vec<Snap>,
    pub redo: Vec<Snap>,
    pub rev: u64,
    // Revisions identify content, even after undo and a new branch of edits.
    next_rev: u64,
    pub base_rev: u64,
    pub saved_rev: u64,
    pub last_change: Instant,
    pub kind: DocKind,
    pub gif_frames: Vec<(Arc<RgbaImage>, u16)>,
    pub external_path: Option<PathBuf>,
}

pub const MAX_UNDO: usize = 40;

impl Doc {
    pub fn new(id: u64, name: String, lib_path: PathBuf, img: RgbaImage) -> Doc {
        Doc {
            id,
            name,
            lib_path,
            base: Arc::new(img),
            objs: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            rev: 1,
            next_rev: 2,
            base_rev: 1,
            saved_rev: 0,
            last_change: Instant::now(),
            kind: DocKind::Image,
            gif_frames: Vec::new(),
            external_path: None,
        }
    }
    pub fn w(&self) -> u32 {
        self.base.width()
    }
    pub fn h(&self) -> u32 {
        self.base.height()
    }
    fn snapshot(&self) -> Snap {
        Snap {
            base: self.base.clone(),
            objs: self.objs.clone(),
            gif_frames: self.gif_frames.clone(),
            rev: self.rev,
        }
    }
    fn restore(&mut self, s: Snap) {
        if !Arc::ptr_eq(&s.base, &self.base) {
            self.base_rev += 1;
        }
        self.base = s.base;
        self.objs = s.objs;
        self.gif_frames = s.gif_frames;
        self.rev = s.rev;
        self.last_change = Instant::now();
    }
    /// Store the current state for undo; call before every change.
    pub fn checkpoint(&mut self) {
        self.undo.push(self.snapshot());
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn touch(&mut self) {
        self.rev = self.next_rev;
        self.next_rev += 1;
        self.last_change = Instant::now();
    }
    pub fn touch_base(&mut self) {
        self.base_rev += 1;
        self.touch();
    }
    pub fn discard_change(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.restore(s);
        }
    }
    pub fn undo(&mut self) -> bool {
        if let Some(s) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.restore(s);
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(s) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.restore(s);
            true
        } else {
            false
        }
    }
    pub fn dirty(&self) -> bool {
        self.rev != self.saved_rev
    }
    pub fn next_step_label(&self, seq: SeqType) -> String {
        let used: std::collections::HashSet<_> = self
            .objs
            .iter()
            .filter_map(|o| match &o.kind {
                ObjKind::Step { label, .. } if o.style.seq == seq => Some(label.as_str()),
                _ => None,
            })
            .collect();
        let mut n = used.len() + 1;
        loop {
            let label = step_label(seq, n);
            if !used.contains(label.as_str()) {
                return label;
            }
            n += 1;
        }
    }
}

/// Project file (.scraft): the capture plus its editable objects.
#[derive(Serialize, Deserialize)]
pub struct Project {
    pub app: String,
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub base: SImg,
    pub objs: Vec<Obj>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Doc {
        Doc::new(1, String::new(), PathBuf::new(), RgbaImage::new(12, 8))
    }

    #[test]
    fn save_point_follows_undo_redo_and_never_matches_a_new_branch() {
        let mut d = document();
        d.saved_rev = d.rev;
        d.checkpoint();
        d.base = Arc::new(RgbaImage::new(6, 4));
        d.touch_base();
        assert!(d.dirty());
        assert!(d.undo() && !d.dirty());
        assert_eq!(d.base.dimensions(), (12, 8));
        assert!(d.redo() && d.dirty());
        d.saved_rev = d.rev;
        assert!(d.undo() && d.dirty());
        assert!(d.redo() && !d.dirty());
        assert!(d.undo());
        d.checkpoint();
        d.touch();
        assert!(d.dirty());
        assert!(!d.redo());
        for _ in 0..MAX_UNDO + 5 {
            d.checkpoint();
            d.touch();
        }
        assert_eq!(d.undo.len(), MAX_UNDO);
    }

    #[test]
    fn removed_step_does_not_duplicate_a_later_label() {
        let mut d = document();
        for seq in [SeqType::Number, SeqType::Upper, SeqType::Lower] {
            for n in 1..=28 {
                if n != 2 {
                    d.objs.push(Obj {
                        kind: ObjKind::Step {
                            c: [1., 1.],
                            label: step_label(seq, n),
                        },
                        style: Style {
                            seq,
                            ..Default::default()
                        },
                    });
                }
            }
            assert_eq!(d.next_step_label(seq), step_label(seq, 29));
        }
    }

    #[test]
    fn unencodable_image_fails_project_serialization() {
        let invalid = SImg(Arc::new(RgbaImage::new(0, 0)));
        assert!(serde_json::to_string(&invalid).is_err());
    }
}
