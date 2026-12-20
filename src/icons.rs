//! Toolbar icons drawn with simple shapes (no image files).

use crate::doc::Tool;
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

fn p(r: Rect, x: f32, y: f32) -> Pos2 {
    pos2(r.left() + r.width() * x, r.top() + r.height() * y)
}

pub fn star(c: Pos2, ro: f32, ri: f32) -> Vec<Pos2> {
    (0..10)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / 5.0 - std::f32::consts::FRAC_PI_2;
            let r = if i % 2 == 0 { ro } else { ri };
            pos2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect()
}

pub fn tool_icon(painter: &Painter, r: Rect, tool: Tool, col: Color32, accent: Color32) {
    let s = Stroke::new(1.8_f32, col);
    let thick = Stroke::new(2.6_f32, col);
    match tool {
        Tool::Favorites => {
            let pts = star(r.center(), r.width() * 0.45, r.width() * 0.2);
            painter.add(Shape::closed_line(pts, s));
        }
        Tool::Arrow => {
            painter.line_segment([p(r, 0.15, 0.85), p(r, 0.78, 0.22)], thick);
            painter.add(Shape::convex_polygon(
                vec![p(r, 0.9, 0.1), p(r, 0.5, 0.2), p(r, 0.8, 0.5)],
                accent,
                Stroke::NONE,
            ));
        }
        Tool::Text => {
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "A",
                egui::FontId::proportional(r.height() * 0.95),
                col,
            );
        }
        Tool::Callout => {
            let body = Rect::from_min_max(p(r, 0.05, 0.12), p(r, 0.95, 0.66));
            painter.rect_stroke(body, 4.0, s, egui::StrokeKind::Middle);
            painter.add(Shape::line(
                vec![p(r, 0.3, 0.66), p(r, 0.22, 0.92), p(r, 0.5, 0.66)],
                s,
            ));
        }
        Tool::Shape => {
            painter.rect_stroke(
                Rect::from_min_max(p(r, 0.05, 0.1), p(r, 0.62, 0.67)),
                0.0,
                s,
                egui::StrokeKind::Middle,
            );
            painter.circle_stroke(p(r, 0.64, 0.64), r.width() * 0.28, s);
        }
        Tool::Stamp => {
            painter.circle_stroke(r.center(), r.width() * 0.44, s);
            painter.add(Shape::line(
                vec![p(r, 0.28, 0.52), p(r, 0.44, 0.68), p(r, 0.74, 0.36)],
                thick,
            ));
        }
        Tool::Step => {
            painter.circle_filled(
                r.center(),
                r.width() * 0.46,
                if accent == Color32::WHITE {
                    crate::app::capture_red()
                } else {
                    accent
                },
            );
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "1",
                egui::FontId::proportional(r.height() * 0.62),
                Color32::WHITE,
            );
        }
        Tool::Highlight => {
            let rr = Rect::from_min_max(p(r, 0.0, 0.35), p(r, 1.0, 0.7));
            painter.rect_filled(rr, 2.0, Color32::from_rgba_unmultiplied(255, 240, 0, 150));
            painter.line_segment(
                [p(r, 0.1, 0.52), p(r, 0.9, 0.52)],
                Stroke::new(1.5_f32, col),
            );
        }
        Tool::Blur => {
            let n = 4;
            for i in 0..n {
                for j in 0..n {
                    if (i + j) % 2 == 0 {
                        let cell = Rect::from_min_size(
                            pos2(
                                r.left() + r.width() * i as f32 / n as f32,
                                r.top() + r.height() * j as f32 / n as f32,
                            ),
                            vec2(r.width() / n as f32, r.height() / n as f32),
                        );
                        painter.rect_filled(cell, 0.0, col.gamma_multiply(0.85));
                    }
                }
            }
        }
        Tool::Crop => {
            painter.add(Shape::line(
                vec![p(r, 0.25, 0.0), p(r, 0.25, 0.75), p(r, 1.0, 0.75)],
                thick,
            ));
            painter.add(Shape::line(
                vec![p(r, 0.0, 0.25), p(r, 0.75, 0.25), p(r, 0.75, 1.0)],
                thick,
            ));
        }
        Tool::Selection => {
            let rr = Rect::from_min_max(p(r, 0.05, 0.12), p(r, 0.95, 0.88));
            let pts = vec![
                rr.left_top(),
                rr.right_top(),
                rr.right_bottom(),
                rr.left_bottom(),
                rr.left_top(),
            ];
            painter.extend(Shape::dashed_line(&pts, s, 3.0, 2.5));
        }
        Tool::Move => {
            let c = r.center();
            let k = r.width() * 0.45;
            painter.line_segment([pos2(c.x - k, c.y), pos2(c.x + k, c.y)], s);
            painter.line_segment([pos2(c.x, c.y - k), pos2(c.x, c.y + k)], s);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let tip = pos2(c.x + dx * k, c.y + dy * k);
                let back = pos2(c.x + dx * k * 0.6, c.y + dy * k * 0.6);
                painter.add(Shape::convex_polygon(
                    vec![
                        tip,
                        pos2(back.x + dy * 4.0, back.y + dx * 4.0),
                        pos2(back.x - dy * 4.0, back.y - dx * 4.0),
                    ],
                    col,
                    Stroke::NONE,
                ));
            }
        }
        Tool::Pen => {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    p(r, 0.05 + t * 0.9, 0.5 + (t * 6.5).sin() * 0.25)
                })
                .collect();
            painter.add(Shape::line(pts, thick));
        }
        Tool::Line => {
            painter.line_segment([p(r, 0.1, 0.85), p(r, 0.9, 0.15)], thick);
        }
        Tool::Fill => {
            painter.add(Shape::convex_polygon(
                vec![
                    p(r, 0.15, 0.45),
                    p(r, 0.5, 0.1),
                    p(r, 0.85, 0.45),
                    p(r, 0.5, 0.8),
                ],
                Color32::TRANSPARENT,
                s,
            ));
            painter.circle_filled(p(r, 0.88, 0.78), r.width() * 0.12, accent);
        }
        Tool::Eraser => {
            painter.add(Shape::convex_polygon(
                vec![
                    p(r, 0.1, 0.6),
                    p(r, 0.5, 0.2),
                    p(r, 0.9, 0.55),
                    p(r, 0.5, 0.95),
                ],
                Color32::TRANSPARENT,
                s,
            ));
            painter.line_segment([p(r, 0.3, 0.4), p(r, 0.7, 0.78)], s);
        }
        Tool::Magnify => {
            painter.circle_stroke(p(r, 0.42, 0.42), r.width() * 0.32, thick);
            painter.line_segment(
                [p(r, 0.65, 0.65), p(r, 0.95, 0.95)],
                Stroke::new(3.2_f32, col),
            );
        }
        Tool::MagicWand => {
            painter.line_segment([p(r, 0.1, 0.9), p(r, 0.62, 0.38)], thick);
            let pts = star(p(r, 0.72, 0.28), r.width() * 0.26, r.width() * 0.1);
            painter.add(Shape::convex_polygon(pts, accent, Stroke::NONE));
        }
        Tool::CutOut => {
            painter.circle_stroke(p(r, 0.25, 0.75), r.width() * 0.15, s);
            painter.circle_stroke(p(r, 0.75, 0.75), r.width() * 0.15, s);
            painter.line_segment([p(r, 0.33, 0.63), p(r, 0.8, 0.05)], s);
            painter.line_segment([p(r, 0.67, 0.63), p(r, 0.2, 0.05)], s);
        }
        Tool::Simplify => {
            painter.rect_filled(
                Rect::from_min_max(p(r, 0.0, 0.1), p(r, 0.45, 0.45)),
                2.0,
                col,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(r, 0.55, 0.1), p(r, 1.0, 0.45)),
                2.0,
                s,
                egui::StrokeKind::Middle,
            );
            painter.rect_filled(
                Rect::from_min_max(p(r, 0.0, 0.58), p(r, 1.0, 0.9)),
                2.0,
                accent,
            );
        }
        Tool::Cursor => {
            let pts = vec![
                p(r, 0.25, 0.05),
                p(r, 0.25, 0.85),
                p(r, 0.43, 0.67),
                p(r, 0.58, 0.97),
                p(r, 0.68, 0.92),
                p(r, 0.54, 0.62),
                p(r, 0.8, 0.62),
            ];
            painter.add(Shape::closed_line(pts, s));
        }
    }
}

pub use crate::icon_px::app_icon_rgba;
