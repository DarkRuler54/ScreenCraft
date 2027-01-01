//! ScreenCraft – free screen capture and image editor (full version, no account).
#![windows_subsystem = "windows"]

mod app;
mod canvas;
mod capture;
mod capui;
mod chrome;
mod demo;
mod doc;
mod effects;
mod icon_px;
mod icons;
mod ocr;
mod panels;
mod render;
mod settings;
mod storage;
mod style;
#[cfg(test)]
mod tests;
mod themes;
mod util;

use std::path::PathBuf;
use std::sync::Arc;

// egui-winit consumes Ctrl+V even when the clipboard has only an image and
// emits no Paste event in that case. Remember the shortcut on key-down in
// our own event loop. Do not intercept text input or other windows' actions.
thread_local! {
    static IMAGE_PASTE: std::cell::Cell<Option<isize>> = const { std::cell::Cell::new(None) };
}

fn image_paste_message(msg: &windows::Win32::UI::WindowsAndMessaging::MSG) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CONTROL, VK_INSERT, VK_SHIFT, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::WM_KEYDOWN;
    if msg.message != WM_KEYDOWN || msg.lParam.0 & (1 << 30) != 0 {
        return false;
    }
    let key = msg.wParam.0 as u16;
    unsafe {
        (key == VK_V.0 && GetKeyState(VK_CONTROL.0.into()) < 0)
            || (key == VK_INSERT.0 && GetKeyState(VK_SHIFT.0.into()) < 0)
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut screenshot: Option<PathBuf> = None;
    let mut open_files: Vec<PathBuf> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--selftest" && i + 1 < args.len() {
            selftest(PathBuf::from(&args[i + 1]));
            return Ok(());
        }
        if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        }
        open_files.push(PathBuf::from(&args[i]));
        i += 1;
    }
    run_gui(screenshot, open_files)
}

/// Checks the non-interactive parts and writes the results into `dir` (report.txt + pictures).
fn selftest(dir: PathBuf) {
    use std::fmt::Write;
    let _ = std::fs::create_dir_all(&dir);
    let mut rep = String::new();
    // Automated checks must never capture an actual desktop.
    let sample = demo::sample_image();
    let flat = render::flatten(&sample, &demo::sample_objects());
    let _ = flat.save(dir.join("flatten.png"));
    let _ = writeln!(
        rep,
        "ocr: {:?}",
        ocr::recognize(&image::imageops::crop_imm(&sample, 260, 80, 500, 80).to_image())
            .map(|s| s.replace('\n', " | "))
    );
    let fx = [
        ("border", effects::border(&flat, 6, [40, 40, 40, 255])),
        ("shadow", effects::shadow(&flat, 6, 6, 8, 60)),
        (
            "edge",
            effects::edge(
                &flat,
                effects::EdgeKind::Torn,
                14,
                [false, false, true, true],
                true,
            ),
        ),
        (
            "gray",
            effects::filter(&flat, effects::FilterKind::Grayscale, 50.0),
        ),
        (
            "caption",
            effects::caption(
                &flat,
                "Beschriftung",
                false,
                14.0,
                [20, 20, 20, 255],
                [255, 255, 255, 255],
            ),
        ),
        ("rotate", effects::rotate_any(&flat, 15.0)),
        (
            "watermark",
            effects::watermark(&flat, "ScreenCraft", 30, true),
        ),
        ("curl", effects::page_curl(&flat, 18.0)),
        (
            "cutout",
            effects::cut_out(&flat, true, 300, 380, doc::CutEdge::Saw),
        ),
    ];
    for (n, img) in fx.iter() {
        let _ = img.save(dir.join(format!("fx_{}.png", n)));
        let _ = writeln!(rep, "effect {}: {}x{}", n, img.width(), img.height());
    }
    let frames = [
        (Arc::new(util::thumb(&sample, 400)), 10),
        (Arc::new(util::thumb(&flat, 400)), 12),
    ];
    let gif = dir.join("video.gif");
    let _ = writeln!(
        rep,
        "gif: {:?}",
        util::save_gif(&frames, &gif)
            .and_then(|_| util::load_gif_frames(&gif))
            .map(|v| v.len())
    );
    let p = dir.join("project.scraft");
    let _ = writeln!(
        rep,
        "project save: {:?}",
        util::save_project(&p, &sample, &demo::sample_objects())
    );
    let _ = writeln!(
        rep,
        "project load: {:?}",
        util::load_project(&p).map(|(i, o)| (i.width(), o.len()))
    );
    for f in settings::SaveFormat::all() {
        if *f == settings::SaveFormat::Scraft {
            continue;
        }
        let path = dir.join(format!("save.{}", f.ext()));
        let _ = writeln!(
            rep,
            "save {}: {:?}",
            f.ext(),
            util::save_image(&flat, &path, *f, 90)
        );
    }
    let _ = std::fs::write(dir.join("report.txt"), rep);
}

fn editor_rect(work: egui::Rect) -> egui::Rect {
    // Leave room for non-client borders, the title bar and possible shadows.
    let size = (work.size() - egui::vec2(32., 64.))
        .max(egui::vec2(900., 560.))
        .min(egui::vec2(1360., 860.));
    let offset = ((work.size() - size - egui::vec2(16., 40.)) * 0.5).max(egui::Vec2::ZERO);
    egui::Rect::from_min_size(work.min + offset, size)
}

fn primary_work_area() -> Option<egui::Rect> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut work = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(std::ptr::addr_of_mut!(work).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
        let scale = GetDpiForSystem().max(96) as f32 / 96.;
        let pt = |x: i32, y: i32| egui::pos2(x as f32 / scale, y as f32 / scale);
        Some(egui::Rect::from_min_max(
            pt(work.left, work.top),
            pt(work.right, work.bottom),
        ))
    }
}

fn run_gui(screenshot: Option<PathBuf>, open_files: Vec<PathBuf>) -> eframe::Result<()> {
    let view = screenshot
        .as_ref()
        .and_then(|_| std::env::var("SCREENCRAFT_PREVIEW").ok())
        .unwrap_or_default();
    let icon = egui::IconData {
        rgba: icons::app_icon_rgba(64),
        width: 64,
        height: 64,
    };
    let mut vb = egui::ViewportBuilder::default()
        .with_title("ScreenCraft")
        .with_inner_size(if view == "compact" {
            [960.0, 620.0]
        } else {
            [1360.0, 860.0]
        })
        .with_min_inner_size([900.0, 560.0])
        .with_icon(Arc::new(icon))
        .with_drag_and_drop(true);
    if screenshot.is_some() {
        vb = vb.with_active(false);
        #[cfg(windows)]
        {
            vb = vb.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    } else if let Some(work) = primary_work_area() {
        let rect = editor_rect(work);
        vb = vb.with_inner_size(rect.size()).with_position(rect.min);
        if work.width() < 916. || work.height() < 600. {
            vb = vb.with_maximized(true);
        }
    }
    let options = eframe::NativeOptions {
        viewport: vb,
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_msg_hook(|message| {
                // winit passes a live MSG valid for the duration of this call.
                let msg =
                    unsafe { &*message.cast::<windows::Win32::UI::WindowsAndMessaging::MSG>() };
                if image_paste_message(msg) {
                    IMAGE_PASTE.set(Some(msg.hwnd.0 as isize));
                }
                false
            });
        })),
        ..Default::default()
    };
    eframe::run_native(
        "ScreenCraft",
        options,
        Box::new(move |cc| {
            let mut app = app::App::new(cc, screenshot);
            match view.as_str() {
                "privacy" => {
                    app.dialogs.settings = true;
                    app.dialogs.settings_tab = 4;
                }
                "capture" => {
                    app.capture_open = true;
                }
                "compact" => {
                    app.settings.theme = settings::UiTheme::Light;
                }
                _ => {}
            }
            for f in open_files {
                app.open_path(f);
            }
            Ok(Box::new(app))
        }),
    )
}
