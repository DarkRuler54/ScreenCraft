//! No live desktop, registry writes, real clipboard or user profile required.
use crate::{app::App, doc::*, settings::*, themes, util};
use image::{Rgba, RgbaImage};
use std::io::Write;
use std::sync::Arc;

fn sample() -> RgbaImage {
    RgbaImage::from_pixel(32, 24, Rgba([212, 81, 75, 255]))
}

#[test]
fn start_is_empty_even_with_capture_dialog_and_loads_only_requested_files() {
    let dir = util::test_dir("start");
    let file = dir.join("input.png");
    sample().save(&file).unwrap();
    for show_capture_on_start in [false, true] {
        let cfg = Settings {
            library_dir: Some(dir.clone()),
            show_capture_on_start,
            ..Default::default()
        };
        let mut app = App::create(0, cfg, None, None);
        assert!(app.docs.is_empty() && app.cur.is_none());
        assert_eq!(app.capture_open, show_capture_on_start);
        assert!(!app.focus_after_capture);
        app.open_path(file.clone());
        assert_eq!(app.docs.len(), 1);
        assert_eq!(app.cur, Some(0));
        assert_eq!(*app.doc().unwrap().base, sample());
        assert!(!app.focus_after_capture);
    }
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

fn grab() -> crate::capture::Grab {
    crate::capture::Grab {
        img: RgbaImage::from_pixel(800, 600, Rgba([10, 20, 30, 255])),
        origin: crate::capture::ScreenRect {
            x: 0,
            y: 0,
            w: 800,
            h: 600,
        },
        windows: vec![],
    }
}

// Exercise the actual selection and toolbar widgets without accessing a user's screen.
// With no native HWND the egui fallback exposes the exact root commands to the test.
fn overlay_frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> bool {
    use egui::{ViewportCommand as Cmd, ViewportId};
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800., 600.),
        )),
        events,
        ..Default::default()
    };
    let frame = ctx.run(raw, |ctx| {
        app.restore_after_capture(ctx);
        app.overlay_viewport(ctx);
    });
    let cmds = &frame.viewport_output[&ViewportId::ROOT].commands;
    if cmds.contains(&Cmd::Focus) {
        assert!(cmds.contains(&Cmd::Visible(true)));
        assert!(cmds.contains(&Cmd::Minimized(false)));
        return true;
    }
    false
}

#[test]
fn all_in_one_waits_for_bild_then_returns_to_editor_once() {
    use crate::app::Page;
    use egui::{pos2, Event, PointerButton};
    let ctx = egui::Context::default();
    ctx.set_embed_viewports(true);
    let mut app = App::create(0, Settings::default(), None, None);
    app.page = Page::Library;
    app.on_grabbed(&ctx, grab(), CaptureOpts::default());
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let start = pos2(100., 100.);
    let end = pos2(500., 300.);
    for events in [
        vec![],
        vec![Event::PointerMoved(start)],
        vec![button(start, true)],
        vec![Event::PointerMoved(end)],
        vec![button(end, false)],
        vec![],
        vec![],
    ] {
        assert!(!overlay_frame(&mut app, &ctx, events));
    }
    assert_eq!(
        app.overlay.as_ref().unwrap().sel,
        Some([100, 100, 500, 300])
    );
    assert!(app.docs.is_empty());
    let bild = pos2(120., 332.);
    for event in [
        Event::PointerMoved(bild),
        button(bild, true),
        button(bild, false),
    ] {
        assert!(!overlay_frame(&mut app, &ctx, vec![event]));
    }
    assert!(app.overlay.is_none());
    assert!(app.page == Page::Editor);
    assert_eq!(app.docs.len(), 1);
    assert_eq!(app.doc().unwrap().base.dimensions(), (400, 200));
    assert!(overlay_frame(&mut app, &ctx, vec![]));
    assert!(!overlay_frame(&mut app, &ctx, vec![]));
}

#[test]
fn repeated_fullscreen_capture_restores_only_when_ready_and_selects_latest() {
    let mut app = App::create(0, Settings::default(), None, None);
    let ctx = egui::Context::default();
    let opts = CaptureOpts {
        mode: CapMode::Image,
        selection: SelMode::Fullscreen,
        ..Default::default()
    };
    for i in 0..2 {
        app.cap_busy = true;
        assert!(!overlay_frame(&mut app, &ctx, vec![]));
        app.on_grabbed(&ctx, grab(), opts.clone());
        assert!(app.overlay.is_none() && !app.cap_busy);
        assert_eq!(app.docs.len(), i + 1);
        assert_eq!(app.cur, Some(i));
        assert_eq!(app.doc().unwrap().base.dimensions(), (800, 600));
        assert!(overlay_frame(&mut app, &ctx, vec![]));
        assert!(!overlay_frame(&mut app, &ctx, vec![]));
    }
}

#[test]
fn unattended_preview_never_opens_dialog_or_focuses_editor() {
    let settings = Settings {
        show_capture_on_start: true,
        ..Default::default()
    };
    let mut app = App::create(0, settings, Some("preview.png".into()), None);
    let ctx = egui::Context::default();
    app.start_capture(&ctx, CaptureOpts::default());
    assert!(app.docs.is_empty() && !app.cap_busy && !app.capture_open);
    app.focus_after_capture = true;
    assert!(!overlay_frame(&mut app, &ctx, vec![]));
    assert!(!app.focus_after_capture);
}

#[test]
fn default_capture_does_not_create_library_or_queue_a_write() {
    let dir = util::test_dir("offline");
    let cfg = Settings {
        library_dir: Some(dir.join("lib")),
        auto_dir: Some(dir.join("export")),
        ..Default::default()
    };
    let mut app = App::create(0, cfg, None, None);
    app.finish_image(sample(), &CaptureOpts::default());
    app.autosave();
    assert!(app.saving.is_empty());
    assert!(app.doc().unwrap().dirty());
    assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
    let saved = dir.join("first.png");
    app.write_to(saved.clone());
    assert!(!app.doc().unwrap().dirty());
    assert_eq!(image::open(&saved).unwrap().to_rgba8(), sample());
    std::fs::remove_file(saved).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn library_preserves_editable_base_and_exports_opaque_redaction() {
    let dir = util::test_dir("abdecken");
    let base = dir.join("bild.v2");
    let img = sample();
    let solid = Obj {
        kind: ObjKind::Blur {
            r: [4., 4., 22., 20.],
        },
        style: Style {
            blur: BlurKind::Solid,
            bg: [0, 0, 0, 8],
            opacity: 12,
            shadow: false,
            ..Default::default()
        },
    };
    util::save_library_image(&base, &img, &[solid]).unwrap();
    let png = dir.join("bild.v2.png");
    let project = dir.join("bild.v2.scraft");
    let export = image::open(&png).unwrap().to_rgba8();
    assert_eq!(export.get_pixel(10, 10).0, [0, 0, 0, 255]);
    assert_eq!(export.get_pixel(1, 1), img.get_pixel(1, 1));
    assert_eq!(util::load_project(&project).unwrap().0, img);
    let gif = dir.join("bild.v2.gif");
    util::save_gif(&[(Arc::new(img), 10)], &gif).unwrap();
    assert_eq!(util::list_library(&dir).len(), 2);
    assert_eq!(
        util::library_files(&project),
        vec![project.clone(), png.clone()]
    );
    assert_eq!(util::library_files(&gif), vec![gif.clone()]);
    let mut app = App::create(
        0,
        Settings {
            library_dir: Some(dir.clone()),
            ..Default::default()
        },
        None,
        None,
    );
    app.open_path(project.clone());
    app.remove_entry(&project, &util::library_files(&project));
    assert!(gif.exists() && !png.exists() && !project.exists());
    std::fs::remove_file(gif).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn external_project_stays_untouched_when_automatic_library_is_enabled() {
    let dir = util::test_dir("import");
    let lib = dir.join("privat");
    let path = dir.join("privat.v2.scraft");
    let original = sample();
    util::save_project(&path, &original, &[]).unwrap();
    let mut app = App::create(
        0,
        Settings {
            auto_library: true,
            library_dir: Some(lib.clone()),
            ..Default::default()
        },
        None,
        None,
    );
    app.open_path(path.clone());
    app.apply_image_op(image::imageops::rotate90);
    let i = app.cur.unwrap();
    let dest = app.docs[i].lib_path.clone();
    app.save_doc_bg(i);
    app.close_doc(i);
    assert_eq!(util::load_project(&path).unwrap().0, original);
    assert!(!path.with_extension("png").exists());
    let project = util::library_path(&dest, "scraft");
    assert_eq!(
        util::load_project(&project).unwrap().0.dimensions(),
        (24, 32)
    );
    assert_eq!(project.parent(), Some(lib.as_path()));
    for file in util::library_files(&project) {
        std::fs::remove_file(file).unwrap();
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(lib).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn partial_writes_preserve_existing_files_and_prefix_cannot_escape() {
    let dir = util::test_dir("writes");
    let stem = util::unique_base(&dir, r"..\..\image.final");
    assert_eq!(stem.parent(), Some(dir.as_path()));
    assert_eq!(stem.extension(), None);
    assert_ne!(stem, util::unique_base(&dir, r"..\..\image.final"));
    let file = stem.with_extension("png");
    std::fs::write(&file, b"original").unwrap();
    let fail = util::atomic_write(&file, |mut f| {
        f.write_all(b"partial").unwrap();
        Err("Test".to_owned())
    });
    assert!(fail.is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"original");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn quick_styles_and_undo_work_on_real_objects() {
    let style = |t| themes::default_style(0, t);
    assert_eq!(Tool::main_tools().len() + Tool::more_tools().len(), 21);
    assert_eq!(themes::quick_styles(0, Tool::Arrow).len(), 12);
    assert_eq!(style(Tool::Arrow).stroke, 10.);
    assert_eq!(style(Tool::Highlight).opacity, 65);
    assert_eq!(style(Tool::Magnify).magnify, 200.);
    let mut d = Doc::new(1, "Test".into(), Default::default(), sample());
    d.checkpoint();
    d.objs.push(Obj {
        kind: ObjKind::Arrow {
            a: [1., 1.],
            b: [30., 20.],
        },
        style: style(Tool::Arrow),
    });
    d.touch();
    assert_ne!(util::flatten_doc(&d), sample());
    assert!(d.undo());
    assert_eq!(util::flatten_doc(&d), sample());
    assert!(d.redo());
    assert_ne!(util::flatten_doc(&d), sample());
}
