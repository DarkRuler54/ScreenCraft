//! Dark and light window palettes with a grey ramp, blue accent and
//! contrasting selection colours.

use egui::{Color32, Stroke, Visuals};

pub struct Pal {
    pub bg0: Color32,
    pub bg1: Color32,
    pub bg2: Color32,
    pub bg3: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub canvas: Color32,
}

pub fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg0: Color32::from_rgb(0x21, 0x24, 0x25),
            bg1: Color32::from_rgb(0x2F, 0x33, 0x34),
            bg2: Color32::from_rgb(0x3C, 0x42, 0x43),
            bg3: Color32::from_rgb(0x55, 0x5C, 0x5E),
            border: Color32::from_rgb(0x14, 0x16, 0x16),
            text: Color32::from_rgb(0xE2, 0xE4, 0xE5),
            text_dim: Color32::from_rgb(0xA3, 0xA9, 0xAA),
            canvas: Color32::from_rgb(0x1A, 0x1C, 0x1D),
        }
    } else {
        Pal {
            bg0: Color32::from_rgb(0xEF, 0xF0, 0xF1),
            bg1: Color32::from_rgb(0xF8, 0xF9, 0xFA),
            bg2: Color32::from_rgb(0xE2, 0xE4, 0xE5),
            bg3: Color32::from_rgb(0xD1, 0xD4, 0xD5),
            border: Color32::from_rgb(0xB5, 0xBA, 0xBB),
            text: Color32::from_rgb(0x2F, 0x33, 0x34),
            text_dim: Color32::from_rgb(0x6C, 0x76, 0x78),
            canvas: Color32::from_rgb(0xD8, 0xDB, 0xDD),
        }
    }
}

pub fn visuals(dark: bool) -> Visuals {
    let p = pal(dark);
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let accent = Color32::from_rgb(0x06, 0x99, 0xEF);
    v.panel_fill = p.bg1;
    v.window_fill = p.bg1;
    v.extreme_bg_color = if dark {
        Color32::from_rgb(0x1A, 0x1C, 0x1D)
    } else {
        Color32::WHITE
    };
    v.faint_bg_color = p.bg0;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.selection.bg_fill = if dark {
        Color32::from_rgb(0x10, 0x59, 0x86)
    } else {
        Color32::from_rgb(0xCD, 0xE9, 0xFD)
    };
    v.selection.stroke = Stroke::new(
        1.0_f32,
        if dark {
            Color32::WHITE
        } else {
            Color32::from_rgb(0x04, 0x49, 0x73)
        },
    );
    v.hyperlink_color = accent;
    v.widgets.noninteractive.bg_fill = p.bg1;
    v.widgets.noninteractive.weak_bg_fill = p.bg1;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, if dark { p.bg2 } else { p.bg3 });
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.bg_fill = p.bg2;
    v.widgets.inactive.weak_bg_fill = p.bg2;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.bg_fill = p.bg3;
    v.widgets.hovered.weak_bg_fill = p.bg3;
    v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent);
    v.widgets.active.bg_fill = accent;
    v.widgets.active.weak_bg_fill = accent;
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, if dark { Color32::WHITE } else { p.text });
    v.widgets.open.bg_fill = p.bg3;
    v.widgets.open.weak_bg_fill = p.bg3;
    v
}

pub fn spacing(s: &mut egui::Style) {
    s.spacing.item_spacing = egui::vec2(6.0, 5.0);
    s.spacing.button_padding = egui::vec2(8.0, 4.0);
    s.spacing.interact_size.y = 24.0;
    s.text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.5));
    s.text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.5));
    s.text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
}
