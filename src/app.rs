//! The main window: menus, toolbar, side panel, canvas, tray, library and dialogs.

use crate::capture::{self, Grab, Hotkey, HotkeyEvent, Recorder};
use crate::doc::*;
use crate::effects::{Effect, EffectParams};
use crate::render;
use crate::settings::*;
use crate::themes;
use crate::util;
use egui::{Color32, Context, RichText, TextureHandle};
use image::RgbaImage;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub enum Msg {
    Grabbed(Grab, CaptureOpts),
    ScrollDone(RgbaImage, CaptureOpts),
    OcrDone(Result<String, String>),
    LibThumb(u64, PathBuf, Option<RgbaImage>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Editor,
    Library,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SideTab {
    Properties,
    Effects,
}

pub enum Drag {
    None,
    Create { idx: usize, start: P },
    Move { idx: usize, last: P },
    Handle { idx: usize, h: Handle },
    Pen { idx: usize },
    Eraser { last: P },
    Crop { start: P },
    CropHandle { h: u8 },
    CutOut { start: P },
    Sel { start: P },
    Lasso { pts: Vec<P> },
    Pan,
}

pub struct PixSel {
    pub mask: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub bbox: [u32; 4],
    pub outline: Vec<P>,
    pub closed_rect: Option<R>,
}

pub struct Overlay {
    pub grab: Grab,
    pub tex: TextureHandle,
    pub opts: CaptureOpts,
    pub start: Option<P>,
    pub cur: P,
    pub sel: Option<[i32; 4]>,
    pub lasso: Vec<P>,
    pub frames: u32,
    pub dragging: bool,
}

pub struct RecUi {
    pub rec: Option<Recorder>,
    pub countdown_until: Option<Instant>,
    pub rect: capture::ScreenRect,
    pub fps: u32,
    pub path: Option<PathBuf>,
    pub cursor: bool,
    pub restore: Option<egui::Rect>,
    pub maximized: bool,
    pub finishing: bool,
}

pub struct ShotState {
    pub path: PathBuf,
    pub frames: u32,
    pub requested: bool,
}

pub struct GifPlay {
    pub frame: usize,
    pub playing: bool,
    pub next: Instant,
    pub tex: Option<(usize, TextureHandle)>,
    pub cut_from: usize,
    pub cut_to: usize,
}

#[derive(Default)]
pub struct Dialogs {
    pub about: bool,
    pub shortcuts: bool,
    pub settings: bool,
    pub settings_tab: u8,
    pub new_image: bool,
    pub new_w: u32,
    pub new_h: u32,
    pub new_col: [u8; 4],
    pub canvas: bool,
    pub canvas_w: u32,
    pub canvas_h: u32,
    pub canvas_col: [u8; 4],
    pub resize: bool,
    pub ocr: Option<String>,
    pub ocr_busy: bool,
    pub preset_name: String,
    pub confirm_delete: Option<PathBuf>,
}

pub struct App {
    pub hwnd: isize,
    pub settings: Settings,
    pub docs: Vec<Doc>,
    pub cur: Option<usize>,
    pub next_id: u64,
    pub page: Page,
    pub tool: Tool,
    pub styles: HashMap<Tool, Style>,
    pub selected: Option<usize>,
    pub drag: Drag,
    pub drag_seq: u64,
    pub editing_text: Option<usize>,
    pub text_focus: bool,
    pub pixsel: Option<PixSel>,
    pub pixsel_tex: Option<TextureHandle>,
    pub crop: Option<R>,
    pub poly: Vec<P>,
    pub cut_preview: Option<[P; 2]>,
    pub sel_preview: Option<R>,
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub fit_pending: bool,
    pub canvas_rect: egui::Rect,
    // render caches
    pub base_cache: Option<(u64, u64, Arc<tiny_skia::Pixmap>)>,
    pub layer_cache: Option<(u64, usize, u64, u64, tiny_skia::Pixmap)>,
    pub tex: Option<TextureHandle>,
    pub tex_key: (u64, u64, u64),
    pub tex_scale: f32,
    pub checker: Option<TextureHandle>,
    pub thumbs: HashMap<u64, (u64, TextureHandle)>,
    pub preview_cache: HashMap<String, TextureHandle>,
    pub saving: HashMap<u64, crate::storage::LibrarySave>,
    // library
    pub lib_entries: Vec<util::LibEntry>,
    pub lib_thumbs: HashMap<PathBuf, TextureHandle>,
    pub lib_requested: std::collections::HashSet<PathBuf>,
    pub lib_generation: u64,
    pub lib_in_flight: usize,
    pub lib_filter: u8,
    pub lib_search: String,
    pub lib_dirty: bool,
    // capture
    pub capture_open: bool,
    pub cap_busy: bool,
    pub focus_after_capture: bool,
    pub overlay: Option<Overlay>,
    pub rec: Option<RecUi>,
    pub scroll_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub tx: Sender<Msg>,
    pub rx: Receiver<Msg>,
    pub hk_rx: Receiver<HotkeyEvent>,
    pub hk_tx: Option<Sender<Hotkey>>,
    pub hotkey_ok: bool,
    // ui
    pub side_tab: SideTab,
    pub effect: Option<Effect>,
    pub fx: EffectParams,
    pub dialogs: Dialogs,
    pub status: String,
    pub status_time: Instant,
    pub shot: Option<ShotState>,
    pub frame_no: u64,
    pub gif: HashMap<u64, GifPlay>,
    pub last_prop_edit: Instant,
    pub applied_theme: Option<UiTheme>,
    pub dark: bool,
    pub settings_dirty: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> App {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let hwnd = cc
            .window_handle()
            .ok()
            .and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                _ => None,
            })
            .unwrap_or(0);
        install_fonts(&cc.egui_ctx);
        let settings = if screenshot.is_some() {
            Settings::default()
        } else {
            Settings::load()
        };
        Self::create(hwnd, settings, screenshot, Some(cc.egui_ctx.clone()))
    }

    pub(crate) fn create(
        hwnd: isize,
        settings: Settings,
        screenshot: Option<PathBuf>,
        context: Option<Context>,
    ) -> App {
        let (tx, rx) = mpsc::channel();
        let (hk_ev_tx, hk_rx) = mpsc::channel();
        let hk_tx = if screenshot.is_none() {
            context.map(|ctx| capture::hotkey_thread(settings.hotkey, hk_ev_tx, ctx))
        } else {
            None
        };
        let mut styles = HashMap::new();
        for t in Tool::main_tools().iter().chain(Tool::more_tools()) {
            styles.insert(*t, themes::default_style(settings.quick_theme, *t));
        }
        let capture_open = settings.show_capture_on_start && screenshot.is_none();
        App {
            hwnd,
            settings,
            docs: Vec::new(),
            cur: None,
            next_id: 1,
            page: Page::Editor,
            tool: Tool::Arrow,
            styles,
            selected: None,
            drag: Drag::None,
            drag_seq: 0,
            editing_text: None,
            text_focus: false,
            pixsel: None,
            pixsel_tex: None,
            crop: None,
            poly: Vec::new(),
            cut_preview: None,
            sel_preview: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            fit_pending: true,
            canvas_rect: egui::Rect::NOTHING,
            base_cache: None,
            layer_cache: None,
            tex: None,
            tex_key: (0, 0, 0),
            tex_scale: 1.0,
            checker: None,
            thumbs: HashMap::new(),
            preview_cache: HashMap::new(),
            saving: Default::default(),
            lib_entries: Vec::new(),
            lib_thumbs: HashMap::new(),
            lib_requested: Default::default(),
            lib_generation: 0,
            lib_in_flight: 0,
            lib_filter: 0,
            lib_search: String::new(),
            lib_dirty: true,
            capture_open,
            cap_busy: false,
            focus_after_capture: false,
            overlay: None,
            rec: None,
            scroll_cancel: None,
            tx,
            rx,
            hk_rx,
            hk_tx,
            hotkey_ok: true,
            side_tab: SideTab::Properties,
            effect: None,
            fx: EffectParams::default(),
            dialogs: Dialogs {
                new_w: 800,
                new_h: 600,
                new_col: [255, 255, 255, 255],
                canvas_col: [255, 255, 255, 0],
                ..Default::default()
            },
            status: String::new(),
            status_time: Instant::now(),
            shot: screenshot.map(|p| ShotState {
                path: p,
                frames: 0,
                requested: false,
            }),
            frame_no: 0,
            gif: HashMap::new(),
            last_prop_edit: Instant::now() - Duration::from_secs(10),
            applied_theme: None,
            dark: true,
            settings_dirty: false,
        }
    }

    pub fn set_status(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.status_time = Instant::now();
    }

    pub fn doc(&self) -> Option<&Doc> {
        self.cur.and_then(|i| self.docs.get(i))
    }
    pub fn doc_mut(&mut self) -> Option<&mut Doc> {
        match self.cur {
            Some(i) => self.docs.get_mut(i),
            None => None,
        }
    }

    pub fn style(&self) -> Style {
        self.styles.get(&self.tool).cloned().unwrap_or_default()
    }

    pub fn set_tool(&mut self, t: Tool) {
        if self.tool != t {
            self.finish_poly();
            self.tool = t;
            self.editing_text = None;
            if t != Tool::Crop {
                self.crop = None;
            }
            if !matches!(t, Tool::Selection | Tool::MagicWand) {
                self.clear_pixsel();
            }
            if t == Tool::Crop {
                if let Some(d) = self.doc() {
                    self.crop = Some([0.0, 0.0, d.w() as f32, d.h() as f32]);
                }
            }
            // keep the selection only when it matches the tool
            if let (Some(i), Some(d)) = (self.selected, self.doc()) {
                if d.objs.get(i).map(|o| o.tool() != t).unwrap_or(true) && t != Tool::Move {
                    self.selected = None;
                }
            }
        }
    }

    pub fn clear_pixsel(&mut self) {
        self.pixsel = None;
        self.pixsel_tex = None;
    }

    // ------------------------------------------------------------------ documents

    pub fn add_doc(&mut self, img: RgbaImage, name: Option<String>) -> usize {
        let lib = self.settings.library();
        let base = util::unique_base(&lib, &self.settings.file_prefix);
        let name = name.unwrap_or_else(|| {
            base.file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        });
        let mut d = Doc::new(self.next_id, name, base, img);
        self.next_id += 1;
        d.last_change = Instant::now() - Duration::from_secs(10);
        self.docs.push(d);
        let i = self.docs.len() - 1;
        self.switch_doc(i);
        self.lib_dirty = true;
        i
    }

    pub fn switch_doc(&mut self, i: usize) {
        if i < self.docs.len() {
            self.cur = Some(i);
            self.reset_edit_state();
            self.fit_pending = true;
            self.page = Page::Editor;
        }
    }

    fn reset_edit_state(&mut self) {
        self.selected = None;
        self.editing_text = None;
        self.text_focus = false;
        self.last_prop_edit = Instant::now() - Duration::from_secs(10);
        self.clear_pixsel();
        self.drag = Drag::None;
        self.cut_preview = None;
        self.sel_preview = None;
        self.poly.clear();
        self.crop = self
            .doc()
            .filter(|d| self.tool == Tool::Crop && d.kind == DocKind::Image)
            .map(|d| [0.0, 0.0, d.w() as f32, d.h() as f32]);
    }

    pub fn forget_doc(&mut self, i: usize) {
        let id = self.docs.remove(i).id;
        self.thumbs.remove(&id);
        self.gif.remove(&id);
        if let Some(active) = self.cur.filter(|&active| active != i) {
            self.cur = Some(if active > i { active - 1 } else { active });
            return;
        }
        self.cur = None;
        self.reset_edit_state();
        self.tex = None;
        self.base_cache = None;
        self.layer_cache = None;
        if !self.docs.is_empty() {
            self.switch_doc(i.min(self.docs.len() - 1));
        }
    }

    pub fn open_recording(&mut self, frames: Vec<(RgbaImage, u16)>, path: Option<PathBuf>) {
        if frames.is_empty() {
            return;
        }
        let lib = self.settings.library();
        let base = path
            .as_ref()
            .filter(|p| p.parent() == Some(lib.as_path()))
            .map(|p| p.with_extension(""))
            .unwrap_or_else(|| util::unique_base(&lib, "Video"));
        let name = path
            .as_ref()
            .and_then(|p| p.file_stem())
            .or_else(|| base.file_name())
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut d = Doc::new(self.next_id, name, base, RgbaImage::new(0, 0));
        self.next_id += 1;
        d.kind = DocKind::Gif;
        d.gif_frames = frames
            .into_iter()
            .map(|(i, dl)| (Arc::new(i), dl))
            .collect();
        d.base = d.gif_frames[0].0.clone();
        if path.is_some() {
            d.saved_rev = d.rev;
        }
        d.external_path = path;
        self.gif.insert(
            d.id,
            GifPlay {
                frame: 0,
                playing: true,
                next: Instant::now(),
                tex: None,
                cut_from: 0,
                cut_to: d.gif_frames.len() - 1,
            },
        );
        self.docs.push(d);
        self.switch_doc(self.docs.len() - 1);
    }

    pub fn open_path(&mut self, p: PathBuf) {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let in_lib = p.parent() == Some(self.settings.library().as_path());
        if let Some(i) = self.docs.iter().position(|d| {
            d.external_path.as_ref() == Some(&p)
                || (in_lib
                    && matches!(ext.as_str(), "scraft" | "gif")
                    && d.lib_path == p.with_extension("")
                    && (d.kind == DocKind::Gif) == (ext == "gif"))
        }) {
            self.switch_doc(i);
            return;
        }
        match ext.as_str() {
            "scraft" => match util::load_project(&p) {
                Ok((img, objs)) => {
                    let mut d = Doc::new(
                        self.next_id,
                        p.file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default(),
                        p.with_extension(""),
                        img,
                    );
                    self.next_id += 1;
                    if !in_lib {
                        d.lib_path =
                            util::unique_base(&self.settings.library(), &self.settings.file_prefix);
                    }
                    d.external_path = Some(p);
                    d.objs = objs;
                    d.saved_rev = d.rev;
                    self.docs.push(d);
                    let i = self.docs.len() - 1;
                    self.switch_doc(i);
                }
                Err(e) => self.set_status(e),
            },
            "gif" => match util::load_gif_frames(&p) {
                Ok(mut frames) if frames.len() == 1 => {
                    let i = self.add_doc(
                        frames.remove(0).0,
                        p.file_stem().map(|s| s.to_string_lossy().to_string()),
                    );
                    self.docs[i].external_path = Some(p);
                    self.docs[i].saved_rev = self.docs[i].rev;
                }
                Ok(frames) => self.open_recording(frames, Some(p)),
                Err(e) => self.set_status(format!("GIF konnte nicht geöffnet werden: {}", e)),
            },
            _ => match image::open(&p) {
                Ok(img) => {
                    let name = p.file_stem().map(|s| s.to_string_lossy().to_string());
                    let i = self.add_doc(img.to_rgba8(), name);
                    self.docs[i].saved_rev = self.docs[i].rev;
                    self.docs[i].external_path = Some(p);
                }
                Err(e) => self.set_status(format!("Datei konnte nicht geöffnet werden: {}", e)),
            },
        }
    }

    pub fn flattened(&self) -> Option<RgbaImage> {
        let d = self.doc()?;
        if d.kind == DocKind::Gif {
            let f = self.gif.get(&d.id).map(|g| g.frame).unwrap_or(0);
            return d.gif_frames.get(f).map(|x| (*x.0).clone());
        }
        Some(util::flatten_doc(d))
    }

    pub fn copy_image(&mut self, img: &RgbaImage) -> bool {
        let res = arboard::Clipboard::new().and_then(|mut c| {
            c.set_image(arboard::ImageData {
                width: img.width() as usize,
                height: img.height() as usize,
                bytes: std::borrow::Cow::Borrowed(img.as_raw()),
            })
        });
        match res {
            Ok(_) => {
                self.set_status("In die Zwischenablage kopiert");
                true
            }
            Err(e) => {
                self.set_status(format!("Zwischenablage: {}", e));
                false
            }
        }
    }

    pub fn copy_all(&mut self) {
        if let Some(img) = self.flattened() {
            self.copy_image(&img);
        }
    }

    pub fn clipboard_image() -> Option<RgbaImage> {
        let mut c = arboard::Clipboard::new().ok()?;
        let d = c.get_image().ok()?;
        RgbaImage::from_raw(d.width as u32, d.height as u32, d.bytes.into_owned())
    }

    pub fn paste(&mut self) {
        let Some(img) = App::clipboard_image() else {
            self.set_status("Die Zwischenablage enthält kein Bild");
            return;
        };
        self.paste_image(img);
    }

    pub(crate) fn paste_image(&mut self, img: RgbaImage) {
        let can_place = self
            .doc()
            .map(|d| d.kind == DocKind::Image)
            .unwrap_or(false)
            && self.page == Page::Editor;
        if !can_place {
            self.add_doc(img, None);
            return;
        }
        self.set_tool(Tool::Move);
        self.clear_pixsel();
        self.editing_text = None;
        let (dw, dh) = {
            let d = self.doc().unwrap();
            (d.w() as f32, d.h() as f32)
        };
        let (w, h) = (img.width() as f32, img.height() as f32);
        let x = ((dw - w) / 2.0).max(0.0);
        let y = ((dh - h) / 2.0).max(0.0);
        let st = Style {
            shadow: false,
            ..Default::default()
        };
        let d = self.doc_mut().unwrap();
        d.checkpoint();
        d.objs.push(Obj {
            kind: ObjKind::Image {
                r: [x, y, x + w, y + h],
                img: SImg(Arc::new(img)),
            },
            style: st,
        });
        d.touch();
        let n = d.objs.len() - 1;
        self.selected = Some(n);
    }

    pub fn save_as(&mut self) {
        let Some(d) = self.doc() else { return };
        let is_gif = d.kind == DocKind::Gif;
        let name = d.name.clone();
        let mut dlg = rfd::FileDialog::new()
            .set_file_name(&name)
            .set_directory(self.settings.output_dir());
        if is_gif {
            dlg = dlg.add_filter("GIF-Animation", &["gif"]);
        } else {
            let def = self.settings.save_format;
            dlg = dlg.add_filter(def.label(), &[def.ext()]);
            for f in SaveFormat::all() {
                if *f != def {
                    dlg = dlg.add_filter(f.label(), &[f.ext()]);
                }
            }
        }
        let Some(mut path) = dlg.save_file() else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension(if is_gif {
                "gif"
            } else {
                self.settings.save_format.ext()
            });
        }
        self.write_to(path);
    }

    pub fn write_to(&mut self, path: PathBuf) {
        let Some(i) = self.cur else { return };
        self.wait_for_save(i);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_lowercase();
        let Some(d) = self.doc() else { return };
        if (d.kind == DocKind::Gif && ext != "gif") || SaveFormat::from_ext(&ext).is_none() {
            self.set_status("Bitte eine passende Dateiendung wählen");
            return;
        }
        if self.docs.iter().enumerate().any(|(index, other)| {
            index != i && other.external_path.as_deref() == Some(path.as_path())
        }) {
            self.set_status("Diese Datei ist bereits in einem anderen Dokument geöffnet.");
            return;
        }
        let in_library = path.parent() == Some(self.settings.library().as_path());
        let res = if d.kind == DocKind::Gif {
            util::save_gif(&d.gif_frames, &path)
        } else if in_library
            && ext == "scraft"
            && d.lib_path == path.with_extension("")
            && path.with_extension("png").is_file()
        {
            util::save_library_image(&d.lib_path, &d.base, &d.objs).map(|_| ())
        } else if ext == "scraft" {
            util::save_project(&path, &d.base, &d.objs)
        } else {
            let fmt = SaveFormat::from_ext(&ext).unwrap_or(SaveFormat::Png);
            util::save_image(
                &util::flatten_doc(d),
                &path,
                fmt,
                self.settings.jpeg_quality,
            )
        };
        match res {
            Ok(_) => {
                self.set_status(format!("Gespeichert: {}", path.display()));
                self.lib_dirty |= in_library;
                if let Some(d) = self.doc_mut() {
                    d.saved_rev = d.rev;
                    d.external_path = Some(path);
                }
            }
            Err(e) => self.set_status(format!("Speichern fehlgeschlagen: {}", e)),
        }
    }

    pub fn save(&mut self) {
        let ext_path = self.doc().and_then(|d| d.external_path.clone());
        match ext_path {
            Some(p) => self.write_to(p),
            None => self.save_as(),
        }
    }

    pub fn open_dialog(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter(
                "Bilder und Projekte",
                &[
                    "png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp", "ico", "tga",
                    "scraft",
                ],
            )
            .add_filter("Alle Dateien", &["*"])
            .pick_files()
        {
            for f in files {
                self.open_path(f);
            }
        }
    }

    /// Applies a whole-image change (effects, rotate, resize): annotations are merged first.
    pub fn apply_image_op(&mut self, f: impl FnOnce(&RgbaImage) -> RgbaImage) {
        let Some(d) = self.doc_mut() else { return };
        if d.kind != DocKind::Image {
            return;
        }
        d.checkpoint();
        let flat = render::flatten(&d.base, &d.objs);
        let out = f(&flat);
        d.base = Arc::new(out);
        d.objs.clear();
        d.touch_base();
        self.reset_edit_state();
        self.fit_pending = true;
    }

    pub fn delete_selected(&mut self) {
        if let Some(i) = self.selected {
            if let Some(d) = self.doc_mut() {
                if i < d.objs.len() {
                    d.checkpoint();
                    d.objs.remove(i);
                    d.touch();
                }
            }
            self.selected = None;
            self.editing_text = None;
            return;
        }
        if self.pixsel.is_some() {
            self.delete_pixsel();
        }
    }

    pub fn undo(&mut self) {
        self.restore_history(false);
    }
    pub fn redo(&mut self) {
        self.restore_history(true);
    }

    fn restore_history(&mut self, redo: bool) {
        let Some(d) = self.doc_mut() else { return };
        let size = (d.w(), d.h());
        let changed = if redo { d.redo() } else { d.undo() };
        if changed {
            let id = d.id;
            let is_gif = d.kind == DocKind::Gif;
            self.fit_pending |= size != (d.w(), d.h());
            if is_gif {
                self.gif.remove(&id);
            }
            self.reset_edit_state();
        }
    }

    pub fn run_ocr(&mut self, img: RgbaImage) {
        if self.dialogs.ocr_busy {
            return;
        }
        self.dialogs.ocr = Some(String::new());
        self.dialogs.ocr_busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::OcrDone(crate::ocr::recognize(&img)));
        });
    }

    // ------------------------------------------------------------------ frame

    fn handle_messages(&mut self, ctx: &Context) {
        self.finish_library_saves();
        while let Ok(ev) = self.hk_rx.try_recv() {
            match ev {
                HotkeyEvent::Pressed => {
                    if self.overlay.is_none() && self.rec.is_none() && !self.cap_busy {
                        let opts = self.settings.capture.clone();
                        self.start_capture(ctx, opts);
                    }
                }
                HotkeyEvent::Registered(ok) => {
                    self.hotkey_ok = ok;
                    if !ok {
                        self.set_status(format!(
                            "Tastenkürzel {} ist von einem anderen Programm belegt – bitte in den Einstellungen ein anderes wählen",
                            self.settings.hotkey.label()
                        ));
                    }
                }
            }
        }
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Grabbed(g, opts) => self.on_grabbed(ctx, g, opts),
                Msg::ScrollDone(img, opts) => {
                    self.cap_busy = false;
                    self.scroll_cancel = None;
                    self.finish_image(img, &opts);
                }
                Msg::OcrDone(res) => {
                    self.dialogs.ocr_busy = false;
                    if self.dialogs.ocr.is_none() {
                        continue;
                    }
                    match res {
                        Ok(t) => {
                            let t = if t.trim().is_empty() {
                                "(Kein Text gefunden)".to_string()
                            } else {
                                t
                            };
                            self.dialogs.ocr = Some(t);
                        }
                        Err(e) => self.dialogs.ocr = Some(e),
                    }
                }
                Msg::LibThumb(generation, p, img) => {
                    self.lib_in_flight = self.lib_in_flight.saturating_sub(1);
                    if generation != self.lib_generation || !self.lib_requested.contains(&p) {
                        continue;
                    }
                    let Some(img) = img else { continue };
                    let tex = ctx.load_texture(
                        format!("lib{}", p.display()),
                        util::to_color_image(&img),
                        egui::TextureOptions::LINEAR,
                    );
                    self.lib_thumbs.insert(p, tex);
                }
            }
        }
    }

    pub(crate) fn autosave(&mut self) {
        if self.shot.is_some() || !self.settings.auto_library {
            return;
        }
        for i in 0..self.docs.len() {
            let d = &self.docs[i];
            if d.dirty()
                && d.last_change.elapsed() > Duration::from_millis(1500)
                && matches!(self.drag, Drag::None)
            {
                self.save_doc_bg(i);
            }
        }
    }

    pub fn apply_visuals(&mut self, ctx: &Context) {
        if self.applied_theme == Some(self.settings.theme) {
            return;
        }
        self.applied_theme = Some(self.settings.theme);
        let dark_v = crate::style::visuals(true);
        let light_v = crate::style::visuals(false);
        ctx.set_visuals_of(egui::Theme::Dark, dark_v);
        ctx.set_visuals_of(egui::Theme::Light, light_v);
        ctx.options_mut(|o| {
            o.theme_preference = match self.settings.theme {
                UiTheme::Dark => egui::ThemePreference::Dark,
                UiTheme::Light => egui::ThemePreference::Light,
                UiTheme::System => egui::ThemePreference::System,
            }
        });
        ctx.style_mut_of(egui::Theme::Dark, crate::style::spacing);
        ctx.style_mut_of(egui::Theme::Light, crate::style::spacing);
    }

    fn screenshot_step(&mut self, ctx: &Context) {
        let Some(shot) = &mut self.shot else { return };
        shot.frames += 1;
        ctx.request_repaint();
        if shot.frames >= 120 && !shot.requested {
            shot.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            if let egui::Event::Screenshot { image, .. } = e {
                let path = shot.path.clone();
                let img = RgbaImage::from_raw(
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image.as_raw().to_vec(),
                );
                if let Some(img) = img {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = img.save(&path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if shot.frames > 600 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub(crate) fn keyboard(&mut self, ctx: &Context) {
        let image_paste = crate::IMAGE_PASTE.take() == Some(self.hwnd);
        if ctx.wants_keyboard_input()
            || self.overlay.is_some()
            || self.dialogs.confirm_delete.is_some()
        {
            return;
        }
        let (z, y, c, v, x, s, shift, del, esc, enter, o, a, plus, minus, zero, n, arrows) = ctx
            .input(|i| {
                let cmd = i.modifiers.command;
                (
                    cmd && i.key_pressed(egui::Key::Z) && !i.modifiers.shift,
                    cmd && (i.key_pressed(egui::Key::Y)
                        || (i.key_pressed(egui::Key::Z) && i.modifiers.shift)),
                    (cmd && i.key_pressed(egui::Key::C)) || i.events.contains(&egui::Event::Copy),
                    (cmd && i.key_pressed(egui::Key::V)) || image_paste,
                    (cmd && i.key_pressed(egui::Key::X)) || i.events.contains(&egui::Event::Cut),
                    cmd && i.key_pressed(egui::Key::S),
                    i.modifiers.shift,
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                    cmd && i.key_pressed(egui::Key::O),
                    cmd && i.key_pressed(egui::Key::A),
                    cmd && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                    cmd && i.key_pressed(egui::Key::Minus),
                    cmd && i.key_pressed(egui::Key::Num0),
                    cmd && i.key_pressed(egui::Key::N),
                    (
                        i.key_pressed(egui::Key::ArrowLeft),
                        i.key_pressed(egui::Key::ArrowRight),
                        i.key_pressed(egui::Key::ArrowUp),
                        i.key_pressed(egui::Key::ArrowDown),
                    ),
                )
            });
        let cap_shortcut = c && shift;
        if cap_shortcut {
            let opts = self.settings.capture.clone();
            self.start_capture(ctx, opts);
            return;
        }
        if self.page != Page::Editor {
            if o {
                self.open_dialog();
            }
            if n {
                self.capture_open = true;
            }
            if v {
                self.paste();
            }
            return;
        }
        if z {
            self.undo();
        }
        if y {
            self.redo();
        }
        if c && !shift {
            self.copy_selection_or_all();
        }
        if x {
            self.cut_selection();
        }
        if v {
            self.paste();
        }
        if s {
            if shift {
                self.save_as()
            } else {
                self.save()
            }
        }
        if o {
            self.open_dialog();
        }
        if n {
            self.capture_open = true;
        }
        if a {
            self.select_all_pixels();
        }
        if del {
            self.delete_selected();
        }
        if esc {
            if matches!(
                self.drag,
                Drag::Create { .. }
                    | Drag::Move { .. }
                    | Drag::Handle { .. }
                    | Drag::Pen { .. }
                    | Drag::Eraser { .. }
            ) {
                if let Some(d) = self.doc_mut() {
                    d.discard_change();
                }
            }
            self.reset_edit_state();
            if self.tool == Tool::Crop {
                self.set_tool(Tool::Arrow);
            }
        }
        if enter {
            if self.tool == Tool::Crop {
                self.apply_crop();
            } else if !self.poly.is_empty() {
                self.finish_poly();
            }
        }
        if plus {
            self.zoom_by(1.25);
        }
        if minus {
            self.zoom_by(0.8);
        }
        if zero {
            self.fit_pending = true;
        }
        let (l, r, u, d) = arrows;
        if (l || r || u || d) && self.selected.is_some() {
            let step = if shift { 10.0 } else { 1.0 };
            let dv = [
                if l {
                    -step
                } else if r {
                    step
                } else {
                    0.0
                },
                if u {
                    -step
                } else if d {
                    step
                } else {
                    0.0
                },
            ];
            let i = self.selected.unwrap();
            let recent = self.last_prop_edit.elapsed() < Duration::from_millis(800);
            if let Some(doc) = self.doc_mut() {
                if i < doc.objs.len() {
                    if !recent || !doc.dirty() || !doc.redo.is_empty() {
                        doc.checkpoint();
                    }
                    doc.objs[i].translate(dv);
                    doc.touch();
                }
            }
            self.last_prop_edit = Instant::now();
        }
        // single-key tool shortcuts (only without modifiers)
        let keys = ctx.input(|i| {
            if i.modifiers.any() {
                return None;
            }
            for (k, t) in [
                (egui::Key::A, Tool::Arrow),
                (egui::Key::T, Tool::Text),
                (egui::Key::L, Tool::Callout),
                (egui::Key::R, Tool::Shape),
                (egui::Key::S, Tool::Stamp),
                (egui::Key::N, Tool::Step),
                (egui::Key::H, Tool::Highlight),
                (egui::Key::B, Tool::Blur),
                (egui::Key::C, Tool::Crop),
                (egui::Key::M, Tool::Selection),
                (egui::Key::V, Tool::Move),
                (egui::Key::P, Tool::Pen),
                (egui::Key::E, Tool::Eraser),
                (egui::Key::F, Tool::Fill),
                (egui::Key::W, Tool::MagicWand),
                (egui::Key::G, Tool::Magnify),
            ] {
                if i.key_pressed(k) {
                    return Some(t);
                }
            }
            None
        });
        if let Some(t) = keys {
            if self.page == Page::Editor && self.editing_text.is_none() {
                self.set_tool(t);
            }
        }
    }

    pub fn zoom_by(&mut self, k: f32) {
        let c = self.canvas_rect.center();
        self.zoom_at(k, c);
    }
    pub fn zoom_at(&mut self, k: f32, at: egui::Pos2) {
        let old = self.zoom;
        self.zoom = (self.zoom * k).clamp(0.001, 16.0);
        let real = self.zoom / old;
        let origin = self.canvas_rect.min + self.pan;
        let rel = at - origin;
        self.pan += rel - rel * real;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame_no += 1;
        self.apply_visuals(ctx);
        self.dark = ctx.style().visuals.dark_mode;
        self.handle_messages(ctx);
        self.restore_after_capture(ctx);
        self.screenshot_step(ctx);

        if self.rec.is_some() {
            crate::IMAGE_PASTE.take();
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            self.recording_ui(ctx);
            return;
        }

        self.keyboard(ctx);
        self.top_bar(ctx);
        if self.page == Page::Editor {
            self.tool_bar(ctx);
        }
        self.status_bar(ctx);
        if self.page == Page::Editor {
            if self.settings.show_tray {
                self.tray(ctx);
            }
            if self.settings.show_side {
                self.side_panel(ctx);
            }
            self.canvas(ctx);
        } else {
            self.library_page(ctx);
        }
        self.dialogs(ctx);
        self.capture_window(ctx);
        self.overlay_viewport(ctx);
        if self.focus_after_capture {
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
        self.autosave();
        if self.settings_dirty {
            self.settings_dirty = false;
            if self.shot.is_none() {
                if let Err(e) = self.settings.save() {
                    self.set_status(format!("Einstellungen nicht gespeichert: {e}"));
                }
            }
        }
        // drop files onto the window to open them
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for p in dropped {
            self.open_path(p);
        }
        if self.shot.is_none()
            && ctx.input(|i| i.viewport().close_requested())
            && !self.allow_exit()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // keep GIF playback and status fading alive
        if self.doc().map(|d| d.kind == DocKind::Gif).unwrap_or(false) || self.cap_busy {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        if self.dialogs.ocr_busy
            || !self.saving.is_empty()
            || (self.settings.auto_library
                && self
                    .docs
                    .iter()
                    .any(|d| d.dirty() && d.kind == DocKind::Image))
        {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}

// ------------------------------------------------------------------ small UI helpers

/// Uses the Windows UI font (Segoe UI) and its symbol font so every symbol shows.
fn install_fonts(ctx: &Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let dir = std::path::Path::new(&windir).join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    let mut added = Vec::new();
    for (name, file) in [
        ("segoe", "segoeui.ttf"),
        ("segoe_sym", "seguisym.ttf"),
        ("segoe_emoji", "seguiemj.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(
                name.to_string(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            added.push(name);
        }
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        if added.contains(&"segoe") {
            list.insert(0, "segoe".into());
        }
        for n in ["segoe_sym", "segoe_emoji"] {
            if added.contains(&n) {
                list.push(n.into());
            }
        }
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        for n in ["segoe_sym", "segoe_emoji"] {
            if added.contains(&n) {
                list.push(n.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

pub fn accent() -> Color32 {
    Color32::from_rgb(0x06, 0x99, 0xEF)
}
pub fn capture_red() -> Color32 {
    Color32::from_rgb(0xE8, 0x3D, 0x30)
}
pub fn c32(c: Col) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}
pub fn col_of(c: Color32) -> Col {
    c.to_srgba_unmultiplied()
}

pub fn heading(ui: &mut egui::Ui, s: &str) {
    ui.label(RichText::new(s).strong().size(13.0));
}
