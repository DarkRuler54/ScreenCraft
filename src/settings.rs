//! Preferences and capture presets, stored as JSON in %LOCALAPPDATA%\ScreenCraft.

use crate::capture::Hotkey;
use crate::doc::{Style, Tool};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum CapMode {
    AllInOne,
    Image,
    Video,
}
impl CapMode {
    pub fn label(&self) -> &'static str {
        match self {
            CapMode::AllInOne => "Alles in einem",
            CapMode::Image => "Bild",
            CapMode::Video => "Video",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SelMode {
    Region,
    Window,
    Scrolling,
    Menu,
    Freehand,
    Fullscreen,
    AllScreens,
    Ocr,
    Clipboard,
    File,
}
impl SelMode {
    pub fn label(&self) -> &'static str {
        match self {
            SelMode::Region => "Bereich",
            SelMode::Window => "Fenster",
            SelMode::Scrolling => "Bildlauffenster",
            SelMode::Menu => "Menü",
            SelMode::Freehand => "Freihand",
            SelMode::Fullscreen => "Vollbild",
            SelMode::AllScreens => "Alle Bildschirme",
            SelMode::Ocr => "Text erfassen",
            SelMode::Clipboard => "Zwischenablage",
            SelMode::File => "Datei",
        }
    }
    pub fn for_mode(m: CapMode) -> &'static [SelMode] {
        match m {
            CapMode::AllInOne => &[SelMode::Region],
            CapMode::Image => &[
                SelMode::Region,
                SelMode::Window,
                SelMode::Scrolling,
                SelMode::Menu,
                SelMode::Freehand,
                SelMode::Fullscreen,
                SelMode::AllScreens,
                SelMode::Ocr,
                SelMode::Clipboard,
                SelMode::File,
            ],
            CapMode::Video => &[SelMode::Region, SelMode::Window, SelMode::Fullscreen],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ShareTo {
    None,
    Clipboard,
    File,
}
impl ShareTo {
    pub fn label(&self) -> &'static str {
        match self {
            ShareTo::None => "Keine Auswahl",
            ShareTo::Clipboard => "Zwischenablage",
            ShareTo::File => "Datei",
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct CaptureOpts {
    pub mode: CapMode,
    pub selection: SelMode,
    pub share: ShareTo,
    pub preview: bool,
    pub clipboard: bool,
    pub cursor: bool,
    pub delay_on: bool,
    pub delay: u32,
    pub fps: u32,
    pub countdown: bool,
}

impl Default for CaptureOpts {
    fn default() -> Self {
        CaptureOpts {
            mode: CapMode::AllInOne,
            selection: SelMode::Region,
            share: ShareTo::None,
            preview: true,
            clipboard: false,
            cursor: false,
            delay_on: false,
            delay: 5,
            fps: 10,
            countdown: true,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Preset {
    pub name: String,
    pub opts: CaptureOpts,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum UiTheme {
    Dark,
    Light,
    System,
}
impl UiTheme {
    pub fn label(&self) -> &'static str {
        match self {
            UiTheme::Dark => "Dunkel",
            UiTheme::Light => "Hell",
            UiTheme::System => "Wie Windows",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SaveFormat {
    Png,
    Jpeg,
    Bmp,
    Gif,
    Tiff,
    Webp,
    Ico,
    Tga,
    Scraft,
}
impl SaveFormat {
    pub fn all() -> &'static [SaveFormat] {
        &[
            SaveFormat::Png,
            SaveFormat::Jpeg,
            SaveFormat::Bmp,
            SaveFormat::Gif,
            SaveFormat::Tiff,
            SaveFormat::Webp,
            SaveFormat::Ico,
            SaveFormat::Tga,
            SaveFormat::Scraft,
        ]
    }
    pub fn ext(&self) -> &'static str {
        match self {
            SaveFormat::Png => "png",
            SaveFormat::Jpeg => "jpg",
            SaveFormat::Bmp => "bmp",
            SaveFormat::Gif => "gif",
            SaveFormat::Tiff => "tif",
            SaveFormat::Webp => "webp",
            SaveFormat::Ico => "ico",
            SaveFormat::Tga => "tga",
            SaveFormat::Scraft => "scraft",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            SaveFormat::Png => "PNG-Bild",
            SaveFormat::Jpeg => "JPEG-Bild",
            SaveFormat::Bmp => "Bitmap (BMP)",
            SaveFormat::Gif => "GIF-Bild",
            SaveFormat::Tiff => "TIFF-Bild",
            SaveFormat::Webp => "WebP-Bild",
            SaveFormat::Ico => "Symbol (ICO)",
            SaveFormat::Tga => "Targa (TGA)",
            SaveFormat::Scraft => "ScreenCraft-Projekt (bearbeitbar)",
        }
    }
    pub fn from_ext(e: &str) -> Option<SaveFormat> {
        let e = e.to_lowercase();
        SaveFormat::all().iter().copied().find(|f| {
            f.ext() == e
                || (e == "jpeg" && *f == SaveFormat::Jpeg)
                || (e == "tiff" && *f == SaveFormat::Tiff)
        })
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub auto_library: bool,
    pub theme: UiTheme,
    pub library_dir: Option<PathBuf>,
    pub hotkey: Hotkey,
    pub capture: CaptureOpts,
    pub presets: Vec<Preset>,
    pub magnifier: bool,
    pub crosshair: bool,
    pub save_format: SaveFormat,
    pub jpeg_quality: u8,
    pub file_prefix: String,
    pub auto_dir: Option<PathBuf>,
    pub quick_theme: usize,
    pub favorites: Vec<(Tool, Style)>,
    pub user_styles: Vec<(Tool, Style)>,
    pub show_tray: bool,
    pub show_side: bool,
    pub gif_max_width: u32,
    pub show_capture_on_start: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto_library: false,
            theme: UiTheme::Dark,
            library_dir: None,
            hotkey: Hotkey::PrintScreen,
            capture: CaptureOpts::default(),
            presets: default_presets(),
            magnifier: true,
            crosshair: true,
            save_format: SaveFormat::Png,
            jpeg_quality: 90,
            file_prefix: "Aufnahme".into(),
            auto_dir: None,
            quick_theme: 0,
            favorites: Vec::new(),
            user_styles: Vec::new(),
            show_tray: true,
            show_side: true,
            gif_max_width: 1280,
            show_capture_on_start: false,
        }
    }
}

pub fn default_presets() -> Vec<Preset> {
    vec![
        Preset {
            name: "Bereich in die Zwischenablage".into(),
            opts: CaptureOpts {
                mode: CapMode::Image,
                selection: SelMode::Region,
                preview: false,
                clipboard: true,
                ..Default::default()
            },
        },
        Preset {
            name: "Fenster mit Mauszeiger".into(),
            opts: CaptureOpts {
                mode: CapMode::Image,
                selection: SelMode::Window,
                cursor: true,
                ..Default::default()
            },
        },
        Preset {
            name: "Vollbild nach 5 Sekunden".into(),
            opts: CaptureOpts {
                mode: CapMode::Image,
                selection: SelMode::Fullscreen,
                delay_on: true,
                delay: 5,
                ..Default::default()
            },
        },
        Preset {
            name: "Bildlauf (lange Seite)".into(),
            opts: CaptureOpts {
                mode: CapMode::Image,
                selection: SelMode::Scrolling,
                ..Default::default()
            },
        },
        Preset {
            name: "Text erfassen".into(),
            opts: CaptureOpts {
                mode: CapMode::Image,
                selection: SelMode::Ocr,
                preview: false,
                clipboard: false,
                ..Default::default()
            },
        },
        Preset {
            name: "Video als GIF".into(),
            opts: CaptureOpts {
                mode: CapMode::Video,
                selection: SelMode::Region,
                ..Default::default()
            },
        },
    ]
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Local"))
        })
        .unwrap_or_else(|| PathBuf::from(r"\\.\NUL"));
    base.join("ScreenCraft")
}

impl Settings {
    pub fn load() -> Settings {
        Self::read_from(&config_dir())
    }

    fn read_from(dir: &std::path::Path) -> Self {
        let mut settings: Self = std::fs::read_to_string(dir.join("einstellungen.json"))
            .ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        settings.quick_theme = settings.quick_theme.min(crate::themes::THEMES.len() - 1);
        settings.gif_max_width = settings.gif_max_width.clamp(320, 3840);
        settings.jpeg_quality = settings.jpeg_quality.clamp(10, 100);
        for opts in std::iter::once(&mut settings.capture)
            .chain(settings.presets.iter_mut().map(|p| &mut p.opts))
        {
            opts.delay = opts.delay.clamp(1, 60);
            opts.fps = opts.fps.clamp(2, 30);
            if !SelMode::for_mode(opts.mode).contains(&opts.selection) {
                opts.selection = SelMode::Region;
            }
        }
        settings
    }

    pub fn save(&self) -> Result<(), String> {
        self.write_to(&config_dir())
    }

    fn write_to(&self, dir: &std::path::Path) -> Result<(), String> {
        use std::io::Write;
        let s = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::util::atomic_write(&dir.join("einstellungen.json"), |mut f| {
            f.write_all(&s).map_err(|e| e.to_string())
        })
    }

    pub fn library(&self) -> PathBuf {
        self.library_dir
            .clone()
            .unwrap_or_else(|| config_dir().join("Bibliothek"))
    }
    pub fn output_dir(&self) -> PathBuf {
        self.auto_dir.clone().unwrap_or_else(|| {
            let home = std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_else(config_dir);
            home.join("Pictures").join("ScreenCraft")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn older_capture_profiles_keep_preferences_and_normalize_ranges() {
        let dir = crate::util::test_dir("profiles");
        let path = dir.join("einstellungen.json");
        let data = r#"{"theme":"Light","hotkey":"None","capture":{"mode":"Image","selection":"Window","fps":0},
            "jpeg_quality":255, "presets":[{"name":"Archiv","opts":{"mode":"Video","selection":"File","delay":999}}]}"#;
        std::fs::write(&path, format!("\u{feff}{data}")).unwrap();
        let cfg = Settings::read_from(&dir);
        assert_eq!(cfg.theme, UiTheme::Light);
        assert_eq!(cfg.hotkey, Hotkey::None);
        assert!(cfg.capture.preview && !cfg.capture.clipboard && !cfg.auto_library);
        assert_eq!(
            (cfg.capture.selection, cfg.capture.fps),
            (SelMode::Window, 2)
        );
        assert_eq!(cfg.jpeg_quality, 100);
        assert_eq!(cfg.presets[0].opts.selection, SelMode::Region);
        assert_eq!(cfg.presets[0].opts.delay, 60);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn private_defaults_and_local_roundtrip() {
        let mut s = Settings::default();
        assert!(!s.auto_library && !s.capture.clipboard && s.capture.share == ShareTo::None);
        assert!(s.capture.preview);
        assert_eq!(
            config_dir(),
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("ScreenCraft")
        );
        assert_eq!(s.library(), config_dir().join("Bibliothek"));
        let dir = crate::util::test_dir("settings");
        s.write_to(&dir).unwrap();
        s.auto_library = true;
        s.quick_theme = 999;
        s.file_prefix = "Süd".into();
        s.write_to(&dir).unwrap();
        let loaded = Settings::read_from(&dir);
        assert!(loaded.auto_library);
        assert_eq!(loaded.file_prefix, "Süd");
        assert!(loaded.quick_theme < crate::themes::THEMES.len());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_file(dir.join("einstellungen.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
