//! Quick styles for annotations. The colour, stroke, type and opacity defaults
//! follow the three observed style palettes. ScreenCraft constructs its own
//! editable objects for each preset.

use crate::doc::*;

pub fn hex(s: &str) -> Col {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).unwrap_or(0xFF000000);
    if s.len() == 8 {
        [(v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8]
    } else {
        [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
    }
}

pub struct ThemeDef {
    pub name: &'static str,
    pub colors: [&'static str; 4],
    pub font: &'static str,
    pub arrow_stroke: f32,
    pub arrow_end: Cap,
    pub shape_stroke: f32,
    pub line_stroke: f32,
    pub pen_stroke: f32,
    pub callout_font: f32,
    pub text_fonts: [f32; 2],
    pub highlight: [&'static str; 4],
    pub magnify_stroke: f32,
    pub step_stroke: f32,
}

pub const THEMES: [ThemeDef; 3] = [
    ThemeDef {
        name: "Basis",
        colors: ["#FC4242", "#632289", "#06AF8F", "#F7AC08"],
        font: "Arial",
        arrow_stroke: 10.0,
        arrow_end: Cap::Equilateral,
        shape_stroke: 3.0,
        line_stroke: 7.0,
        pen_stroke: 7.0,
        callout_font: 14.0,
        text_fonts: [24.0, 72.0],
        highlight: ["#FF5B5B", "#BB44FF", "#00FFCC", "#FFF000"],
        magnify_stroke: 4.0,
        step_stroke: 1.0,
    },
    ThemeDef {
        name: "Industrie",
        colors: ["#F4BD21", "#F58662", "#2C3649", "#998494"],
        font: "Trebuchet MS",
        arrow_stroke: 4.0,
        arrow_end: Cap::Equilateral,
        shape_stroke: 2.0,
        line_stroke: 4.0,
        pen_stroke: 4.0,
        callout_font: 24.0,
        text_fonts: [36.0, 72.0],
        highlight: ["#F0D01A", "#F58662", "#9FD3F0", "#B6E3A8"],
        magnify_stroke: 4.0,
        step_stroke: 1.0,
    },
    ThemeDef {
        name: "Einsteiger",
        colors: ["#E80808", "#60C447", "#199CF4", "#FBDF1B"],
        font: "Arial",
        arrow_stroke: 10.0,
        arrow_end: Cap::Rounded,
        shape_stroke: 5.0,
        line_stroke: 5.0,
        pen_stroke: 10.0,
        callout_font: 24.0,
        text_fonts: [16.0, 24.0],
        highlight: ["#FFE895", "#B8F5A8", "#A8DBFF", "#FFC2C2"],
        magnify_stroke: 5.0,
        step_stroke: 5.0,
    },
];

const GREYS: [&str; 4] = ["#FFFFFF", "#A4A4A4", "#444444", "#000000"];

fn base(t: &ThemeDef) -> Style {
    Style {
        font: t.font.to_string(),
        ..Default::default()
    }
}

/// The quick styles of one tool in one theme.
pub fn quick_styles(theme: usize, tool: Tool) -> Vec<Style> {
    let t = &THEMES[theme.min(THEMES.len() - 1)];
    let c: Vec<Col> = t.colors.iter().map(|s| hex(s)).collect();
    let all8: Vec<Col> = c
        .iter()
        .cloned()
        .chain(GREYS.iter().map(|s| hex(s)))
        .collect();
    let white = hex("#FFFFFF");
    let black = hex("#000000");
    let clear = hex("#00FFFFFF");
    let mut v = Vec::new();
    match tool {
        Tool::Arrow => {
            for dash in [Dash::Solid, Dash::Dash, Dash::Dot] {
                for col in &c {
                    v.push(Style {
                        fg: *col,
                        bg: black,
                        stroke: t.arrow_stroke,
                        end: t.arrow_end,
                        start: Cap::Flat,
                        dash,
                        shadow: true,
                        ..base(t)
                    });
                }
            }
        }
        Tool::Line => {
            for col in &all8 {
                v.push(Style {
                    fg: *col,
                    stroke: t.line_stroke,
                    shadow: true,
                    ..base(t)
                });
            }
        }
        Tool::Pen => {
            for col in &all8 {
                v.push(Style {
                    fg: *col,
                    stroke: t.pen_stroke,
                    shadow: false,
                    pen_round: true,
                    ..base(t)
                });
            }
        }
        Tool::Shape => {
            for col in &c {
                v.push(Style {
                    fg: *col,
                    bg: clear,
                    stroke: t.shape_stroke,
                    shape: ShapeKind::Rect,
                    ..base(t)
                });
            }
            v.push(Style {
                fg: c[0],
                bg: clear,
                stroke: t.shape_stroke,
                shape: ShapeKind::Ellipse,
                ..base(t)
            });
            v.push(Style {
                fg: c[1],
                bg: clear,
                stroke: t.shape_stroke,
                shape: ShapeKind::Ellipse,
                ..base(t)
            });
            v.push(Style {
                fg: c[2],
                bg: clear,
                stroke: t.shape_stroke,
                shape: ShapeKind::RoundRect,
                ..base(t)
            });
            v.push(Style {
                fg: c[3],
                bg: clear,
                stroke: t.shape_stroke,
                shape: ShapeKind::RoundRect,
                ..base(t)
            });
            v.push(Style {
                fg: clear,
                bg: black,
                stroke: t.shape_stroke,
                shadow: false,
                ..base(t)
            });
            v.push(Style {
                fg: clear,
                bg: white,
                stroke: t.shape_stroke,
                shadow: false,
                ..base(t)
            });
            v.push(Style {
                fg: black,
                bg: clear,
                stroke: t.shape_stroke,
                ..base(t)
            });
            v.push(Style {
                fg: white,
                bg: clear,
                stroke: t.shape_stroke,
                ..base(t)
            });
            v.push(Style {
                fg: black,
                bg: clear,
                stroke: t.shape_stroke,
                shape: ShapeKind::Polygon,
                ..base(t)
            });
            v.push(Style {
                fg: white,
                bg: clear,
                stroke: t.shape_stroke,
                shape: ShapeKind::Polygon,
                ..base(t)
            });
        }
        Tool::Highlight => {
            for h in t.highlight {
                let col = hex(h);
                v.push(Style {
                    fg: col,
                    bg: col,
                    stroke: 1.0,
                    opacity: 65,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::Fill => {
            for col in &all8 {
                v.push(Style {
                    fg: *col,
                    bg: *col,
                    stroke: 1.0,
                    shadow: false,
                    tolerance: 10.0,
                    ..base(t)
                });
            }
        }
        Tool::Step => {
            for (style, seq) in [
                (StepStyle::Circle, SeqType::Number),
                (StepStyle::CirclePointed, SeqType::Number),
                (StepStyle::Circle, SeqType::Upper),
                (StepStyle::CirclePointed, SeqType::Upper),
            ] {
                for col in &c {
                    v.push(Style {
                        fg: white,
                        bg: *col,
                        text: white,
                        stroke: t.step_stroke,
                        step_style: style,
                        seq,
                        shadow: true,
                        bold: true,
                        ..base(t)
                    });
                }
            }
            for col in &c {
                v.push(Style {
                    fg: white,
                    bg: *col,
                    text: white,
                    step_style: StepStyle::Square,
                    seq: SeqType::Lower,
                    shadow: true,
                    bold: true,
                    ..base(t)
                });
            }
        }
        Tool::Text => {
            let combos: [(Col, Col, f32); 8] = [
                (c[0], white, 4.0),
                (c[1], white, 4.0),
                (c[2], white, 4.0),
                (c[3], white, 4.0),
                (white, black, 4.0),
                (hex("#444444"), white, 4.0),
                (black, white, 0.0),
                (hex("#A4A4A4"), white, 0.0),
            ];
            for size in t.text_fonts {
                for (txt, outl, ow) in combos {
                    v.push(Style {
                        fg: clear,
                        bg: clear,
                        text: txt,
                        outline: outl,
                        outline_w: ow,
                        font_size: size,
                        shadow: true,
                        padding: 5.0,
                        ..base(t)
                    });
                }
            }
        }
        Tool::Callout => {
            for col in &c[..2] {
                v.push(Style {
                    fg: clear,
                    bg: *col,
                    text: white,
                    stroke: 4.0,
                    font_size: t.callout_font,
                    callout: CalloutKind::RoundRectArrow,
                    shadow: true,
                    ..base(t)
                });
            }
            for col in &c[2..] {
                v.push(Style {
                    fg: *col,
                    bg: white,
                    text: black,
                    stroke: 6.0,
                    font_size: t.callout_font,
                    callout: CalloutKind::RoundRectArrow,
                    shadow: true,
                    ..base(t)
                });
            }
            for kind in [
                CalloutKind::Speech,
                CalloutKind::ArrowBox,
                CalloutKind::Thought,
            ] {
                for col in &c {
                    v.push(Style {
                        fg: clear,
                        bg: *col,
                        text: white,
                        stroke: 4.0,
                        font_size: t.callout_font,
                        callout: kind,
                        shadow: true,
                        padding: 5.0,
                        ..base(t)
                    });
                }
            }
            for col in &c {
                v.push(Style {
                    fg: *col,
                    bg: white,
                    text: black,
                    stroke: 4.0,
                    font_size: t.callout_font,
                    callout: CalloutKind::Cloud,
                    shadow: true,
                    ..base(t)
                });
            }
            for col in &c {
                v.push(Style {
                    fg: clear,
                    bg: *col,
                    text: white,
                    stroke: 4.0,
                    font_size: t.callout_font,
                    callout: CalloutKind::Rect,
                    shadow: true,
                    ..base(t)
                });
            }
        }
        Tool::Magnify => {
            let cols = [c[0], c[1], c[2], black];
            for shape in [ShapeKind::Ellipse, ShapeKind::Rect] {
                for col in cols {
                    v.push(Style {
                        fg: col,
                        bg: white,
                        stroke: t.magnify_stroke,
                        shape,
                        magnify: 200.0,
                        shadow: false,
                        ..base(t)
                    });
                }
            }
        }
        Tool::Cursor => {
            for col in &c {
                v.push(Style {
                    fg: *col,
                    bg: *col,
                    opacity: 65,
                    shadow: false,
                    ..base(t)
                });
            }
            v.push(Style {
                fg: clear,
                bg: clear,
                opacity: 100,
                shadow: true,
                ..base(t)
            });
        }
        Tool::Blur => {
            for (kind, amount) in [
                (BlurKind::Smooth, 30.0),
                (BlurKind::Smooth, 70.0),
                (BlurKind::Pixelate, 30.0),
                (BlurKind::Pixelate, 70.0),
                (BlurKind::Solid, 100.0),
            ] {
                v.push(Style {
                    blur: kind,
                    blur_amount: amount,
                    fg: black,
                    bg: black,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::Stamp => {
            for s in StampKind::all() {
                v.push(Style {
                    stamp: *s,
                    shadow: true,
                    ..base(t)
                });
            }
        }
        Tool::Simplify => {
            for shape in [ShapeKind::Rect, ShapeKind::RoundRect, ShapeKind::Ellipse] {
                v.push(Style {
                    shape,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::Eraser => {
            for size in [10.0, 20.0, 40.0, 80.0] {
                v.push(Style {
                    stroke: size,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::CutOut => {
            for e in CutEdge::all() {
                v.push(Style {
                    cut_edge: *e,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::MagicWand => {
            for tol in [5.0, 10.0, 25.0, 50.0] {
                v.push(Style {
                    tolerance: tol,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::Selection => {
            for s in [SelShape::Rect, SelShape::Ellipse, SelShape::Freehand] {
                v.push(Style {
                    sel_shape: s,
                    shadow: false,
                    ..base(t)
                });
            }
        }
        Tool::Crop | Tool::Move | Tool::Favorites => {}
    }
    v
}

/// The style a tool starts with: the first quick style of the theme.
pub fn default_style(theme: usize, tool: Tool) -> Style {
    let mut s = quick_styles(theme, tool)
        .into_iter()
        .next()
        .unwrap_or_default();
    if tool == Tool::Eraser {
        s.stroke = 20.0;
    }
    if tool == Tool::Selection {
        s.shadow = false;
    }
    s
}
