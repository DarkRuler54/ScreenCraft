//! Synthetic input for the offline --selftest only. Never opened on startup.

use crate::doc::*;
use crate::render::{draw_text, from_pixmap, paint, rrect_path, TextSpec};
use crate::themes;
use image::RgbaImage;
use tiny_skia::*;

pub fn sample_image() -> RgbaImage {
    let (w, h) = (1100u32, 680u32);
    let mut pm = Pixmap::new(w, h).unwrap();
    let id = Transform::identity();
    // desktop gradient
    let g = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(w as f32, h as f32),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(0x2E, 0x71, 0x99, 255)),
            GradientStop::new(1.0, Color::from_rgba8(0x6B, 0x63, 0xB0, 255)),
        ],
        SpreadMode::Pad,
        id,
    )
    .unwrap();
    let p = Paint {
        shader: g,
        ..Default::default()
    };
    pm.fill_rect(
        Rect::from_xywh(0.0, 0.0, w as f32, h as f32).unwrap(),
        &p,
        id,
        None,
    );
    // window
    let win = Rect::from_xywh(40.0, 34.0, 1020.0, 610.0).unwrap();
    if let Some(path) = rrect_path(win, 8.0) {
        pm.fill_path(
            &path,
            &paint([248, 249, 250, 255]),
            FillRule::Winding,
            id,
            None,
        );
    }
    pm.fill_rect(
        Rect::from_xywh(40.0, 34.0, 1020.0, 40.0).unwrap(),
        &paint([0x2F, 0x33, 0x34, 255]),
        id,
        None,
    );
    for (i, c) in [
        [0xFF, 0x5F, 0x57, 255],
        [0xFE, 0xBC, 0x2E, 255],
        [0x28, 0xC8, 0x40, 255],
    ]
    .iter()
    .enumerate()
    {
        if let Some(path) = PathBuilder::from_circle(62.0 + i as f32 * 20.0, 54.0, 6.0) {
            pm.fill_path(&path, &paint(*c), FillRule::Winding, id, None);
        }
    }
    let t = |pm: &mut Pixmap, s: &str, x: f32, y: f32, w: f32, size: f32, col: Col, bold: bool| {
        let spec = TextSpec {
            text: s,
            family: "Segoe UI",
            size_pt: size,
            bold,
            italic: false,
            underline: false,
            color: col,
            outline: [0, 0, 0, 0],
            outline_w: 0.0,
            halign: HAlign::Left,
            valign: VAlign::Top,
            wrap: true,
        };
        draw_text(pm, &spec, Rect::from_xywh(x, y, w, size * 3.0).unwrap());
    };
    t(
        &mut pm,
        "Projektübersicht     /     Berichte",
        135.0,
        44.0,
        600.0,
        11.0,
        [230, 230, 230, 255],
        false,
    );
    t(
        &mut pm,
        "Juni 2026",
        956.0,
        44.0,
        97.0,
        11.0,
        [230, 230, 230, 255],
        false,
    );
    // sidebar
    pm.fill_rect(
        Rect::from_xywh(40.0, 74.0, 200.0, 570.0).unwrap(),
        &paint([0xEF, 0xF0, 0xF1, 255]),
        id,
        None,
    );
    for (i, s) in [
        "Start",
        "Berichte",
        "Aufgaben",
        "Kalender",
        "Team",
        "Einstellungen",
    ]
    .iter()
    .enumerate()
    {
        let y = 105.0 + i as f32 * 48.0;
        if i == 1 {
            pm.fill_rect(
                Rect::from_xywh(48.0, y - 8.0, 184.0, 36.0).unwrap(),
                &paint([0xD6, 0xEA, 0xFB, 255]),
                id,
                None,
            );
        }
        let glyph = if i == 1 {
            [20, 105, 182, 255]
        } else {
            [126, 140, 151, 255]
        };
        if i == 1 {
            for j in 0..3 {
                let ht = 7.0 + j as f32 * 4.0;
                pm.fill_rect(
                    Rect::from_xywh(65.0 + 6.0 * j as f32, y + 16.0 - ht, 4.0, ht).unwrap(),
                    &paint(glyph),
                    id,
                    None,
                );
            }
        } else if let Some(path) = rrect_path(
            Rect::from_xywh(66.0, y + 3.0, 13.0, 13.0).unwrap(),
            [4., 2., 3., 1., 7., 6.][i],
        ) {
            pm.stroke_path(
                &path,
                &paint(glyph),
                &Stroke {
                    width: 1.75,
                    ..Default::default()
                },
                id,
                None,
            );
        }
        t(
            &mut pm,
            s,
            95.0,
            y,
            137.0,
            12.0,
            [0x33, 0x3A, 0x3D, 255],
            i == 1,
        );
    }
    // header
    t(
        &mut pm,
        "Monatsbericht",
        270.0,
        96.0,
        400.0,
        20.0,
        [0x21, 0x24, 0x25, 255],
        true,
    );
    t(
        &mut pm,
        "Umsatz, Besucher und offene Aufgaben auf einen Blick",
        270.0,
        132.0,
        600.0,
        11.0,
        [0x6C, 0x76, 0x78, 255],
        false,
    );
    t(
        &mut pm,
        "01.06. – 30.06.",
        913.0,
        110.0,
        128.0,
        11.0,
        [83, 100, 114, 255],
        true,
    );
    // cards
    let cards = [
        ("Umsatz", "48.250 €", [0x06, 0xAF, 0x8F, 255]),
        ("Besucher", "12.904", [0x19, 0x9C, 0xF4, 255]),
        ("Offene Aufgaben", "17", [0xFC, 0x42, 0x42, 255]),
    ];
    for (i, (label, val, col)) in cards.iter().enumerate() {
        let x = 270.0 + i as f32 * 255.0;
        let r = Rect::from_xywh(x, 172.0, 235.0, 104.0).unwrap();
        if let Some(path) = rrect_path(r, 8.0) {
            pm.fill_path(
                &path,
                &paint([255, 255, 255, 255]),
                FillRule::Winding,
                id,
                None,
            );
            pm.stroke_path(
                &path,
                &paint([0xE2, 0xE4, 0xE5, 255]),
                &Stroke {
                    width: 1.0,
                    ..Default::default()
                },
                id,
                None,
            );
        }
        pm.fill_rect(
            Rect::from_xywh(x, 172.0, 6.0, 104.0).unwrap(),
            &paint(*col),
            id,
            None,
        );
        t(
            &mut pm,
            label,
            x + 22.0,
            188.0,
            200.0,
            12.0,
            [0x6C, 0x76, 0x78, 255],
            false,
        );
        t(
            &mut pm,
            val,
            x + 22.0,
            214.0,
            200.0,
            22.0,
            [0x21, 0x24, 0x25, 255],
            true,
        );
    }
    // chart
    let chart = Rect::from_xywh(270.0, 300.0, 490.0, 316.0).unwrap();
    if let Some(path) = rrect_path(chart, 8.0) {
        pm.fill_path(
            &path,
            &paint([255, 255, 255, 255]),
            FillRule::Winding,
            id,
            None,
        );
        pm.stroke_path(
            &path,
            &paint([0xE2, 0xE4, 0xE5, 255]),
            &Stroke {
                width: 1.0,
                ..Default::default()
            },
            id,
            None,
        );
    }
    t(
        &mut pm,
        "Besucher pro Woche",
        290.0,
        314.0,
        300.0,
        12.0,
        [0x21, 0x24, 0x25, 255],
        true,
    );
    for j in 0..5 {
        let y = 365.0 + j as f32 * 53.0;
        pm.fill_rect(
            Rect::from_xywh(292.0, y, 445.0, 1.0).unwrap(),
            &paint([221, 227, 233, 255]),
            id,
            None,
        );
    }
    let vals = [0.35f32, 0.5, 0.42, 0.66, 0.58, 0.8, 0.72, 0.92];
    for (i, v) in vals.iter().enumerate() {
        let bh = 210.0 * v;
        let x = 300.0 + i as f32 * 56.0;
        let r = Rect::from_xywh(x, 577.0 - bh, 34.0, bh).unwrap();
        t(
            &mut pm,
            &format!("KW {}", i + 20),
            x - 3.0,
            586.0,
            48.0,
            9.0,
            [91, 106, 117, 255],
            false,
        );
        if let Some(path) = rrect_path(r, 4.0) {
            let c = if i == 7 {
                [0xFC, 0x42, 0x42, 255]
            } else {
                [0x28, 0x93, 0xE2, 255]
            };
            pm.fill_path(&path, &paint(c), FillRule::Winding, id, None);
        }
    }
    // list
    let list = Rect::from_xywh(780.0, 300.0, 255.0, 316.0).unwrap();
    if let Some(path) = rrect_path(list, 8.0) {
        pm.fill_path(
            &path,
            &paint([255, 255, 255, 255]),
            FillRule::Winding,
            id,
            None,
        );
        pm.stroke_path(
            &path,
            &paint([0xE2, 0xE4, 0xE5, 255]),
            &Stroke {
                width: 1.0,
                ..Default::default()
            },
            id,
            None,
        );
    }
    t(
        &mut pm,
        "Aufgaben",
        800.0,
        314.0,
        200.0,
        12.0,
        [0x21, 0x24, 0x25, 255],
        true,
    );
    for (i, s) in [
        "Angebot prüfen",
        "Rechnung 1043",
        "Kundentermin",
        "Bericht senden",
        "Team-Meeting",
    ]
    .iter()
    .enumerate()
    {
        let y = 352.0 + i as f32 * 48.0;
        if let Some(path) = rrect_path(Rect::from_xywh(800.0, y + 3.0, 14.0, 14.0).unwrap(), 3.0) {
            pm.stroke_path(
                &path,
                &paint([156, 168, 177, 255]),
                &Stroke {
                    width: 1.5,
                    ..Default::default()
                },
                id,
                None,
            );
        }
        t(
            &mut pm,
            s,
            824.0,
            y,
            190.0,
            11.0,
            [0x33, 0x3A, 0x3D, 255],
            false,
        );
        t(
            &mut pm,
            "kontakt@example.org",
            824.0,
            y + 18.0,
            190.0,
            9.0,
            [0x9A, 0xA1, 0xA3, 255],
            false,
        );
    }
    from_pixmap(&pm)
}

/// Example annotations that show off a few tools.
pub fn sample_objects() -> Vec<Obj> {
    let th = 0;
    let mut v = Vec::new();
    let arrow = themes::default_style(th, Tool::Arrow);
    v.push(Obj {
        kind: ObjKind::Arrow {
            a: [592.0, 353.0],
            b: [698.0, 376.0],
        },
        style: arrow,
    });
    let mut call = themes::default_style(th, Tool::Callout);
    call.font_size = 14.0;
    v.push(Obj {
        kind: ObjKind::Callout {
            r: [390.0, 353.0, 553.0, 412.0],
            tail: [537.0, 366.0],
            text: "Neuer Rekord!".into(),
        },
        style: call,
    });
    let mut step = themes::default_style(th, Tool::Step);
    step.step_size = 36.0;
    for (i, p) in [[479.0f32, 197.0], [734.0, 197.0], [989.0, 197.0]]
        .iter()
        .enumerate()
    {
        v.push(Obj {
            kind: ObjKind::Step {
                c: *p,
                label: format!("{}", i + 1),
            },
            style: step.clone(),
        });
    }
    let hl = themes::default_style(th, Tool::Highlight);
    v.push(Obj {
        kind: ObjKind::Highlight {
            r: [266.0, 92.0, 474.0, 128.0],
        },
        style: {
            let mut s = hl;
            s.bg = themes::hex("#FFF000");
            s.fg = s.bg;
            s
        },
    });
    let blur = Style {
        blur: BlurKind::Pixelate,
        blur_amount: 30.0,
        shadow: false,
        ..Default::default()
    };
    for j in 0..5 {
        let y = 370.0 + 48.0 * j as f32;
        v.push(Obj {
            kind: ObjKind::Blur {
                r: [823., y, 948., y + 17.],
            },
            style: blur.clone(),
        });
    }
    let shape = themes::default_style(th, Tool::Shape);
    v.push(Obj {
        kind: ObjKind::Shape {
            r: [262.0, 165.0, 512.0, 284.0],
            pts: vec![],
        },
        style: shape,
    });
    v
}
