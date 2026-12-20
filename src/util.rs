//! Files: names with date and time, saving in every format, the library folder.

use crate::doc::*;
use crate::render;
use crate::settings::SaveFormat;
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub fn now_stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn unique_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as u64;
    let mut prev = LAST.load(Ordering::Relaxed);
    loop {
        let next = stamp.max(prev + 1);
        match LAST.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(current) => prev = current,
        }
    }
}

pub fn unique_base(dir: &Path, prefix: &str) -> PathBuf {
    let safe: String = prefix
        .chars()
        .take(64)
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = if safe.trim().is_empty() {
        "Aufnahme"
    } else {
        safe.trim()
    };
    loop {
        let id = unique_id() % 1_000_000;
        let base = dir.join(format!("{}_{}_{id:06}", safe, now_stamp()));
        if !SaveFormat::all()
            .iter()
            .any(|f| base.with_extension(f.ext()).is_file())
        {
            return base;
        }
    }
}

/// Append the extension to the *complete* library stem, even for "name.v2".
pub fn library_path(base: &Path, ext: &str) -> PathBuf {
    let mut name = base.as_os_str().to_os_string();
    name.push(".");
    name.push(ext);
    name.into()
}

#[cfg(test)]
pub fn test_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("test-{name}-{}", unique_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Write next to the destination and only replace a previous file on success.
pub fn atomic_write(
    path: &Path,
    write: impl FnOnce(std::fs::File) -> Result<(), String>,
) -> Result<(), String> {
    let dir = path.parent().ok_or("Ungültiger Speicherort")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(".sc-{}-{}.tmp", std::process::id(), unique_id()));
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = write(file).and_then(|_| std::fs::rename(&tmp, path).map_err(|e| e.to_string()));
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

pub fn save_library_image(
    base: &Path,
    img: &RgbaImage,
    objects: &[Obj],
) -> Result<RgbaImage, String> {
    let flat = render::flatten(img, objects);
    save_project(&library_path(base, "scraft"), img, objects)?;
    save_image(&flat, &library_path(base, "png"), SaveFormat::Png, 90)?;
    Ok(flat)
}

pub fn save_image(img: &RgbaImage, path: &Path, fmt: SaveFormat, jpeg_q: u8) -> Result<(), String> {
    use std::io::Write;
    atomic_write(path, |file| {
        let mut writer = std::io::BufWriter::new(file);
        let encoded = match fmt {
            SaveFormat::Jpeg => image::codecs::jpeg::JpegEncoder::new_with_quality(
                &mut writer,
                jpeg_q.clamp(10, 100),
            )
            .encode_image(&flatten_alpha(img, [255, 255, 255])),
            SaveFormat::Bmp => {
                flatten_alpha(img, [255, 255, 255]).write_to(&mut writer, image::ImageFormat::Bmp)
            }
            SaveFormat::Ico => {
                let s = img.width().max(img.height()).min(256);
                image::imageops::resize(img, s, s, image::imageops::FilterType::Lanczos3)
                    .write_to(&mut writer, image::ImageFormat::Ico)
            }
            SaveFormat::Scraft => return Err("Bitte als Projekt speichern".into()),
            _ => img.write_to(
                &mut writer,
                image::ImageFormat::from_extension(fmt.ext()).ok_or("Unbekanntes Format")?,
            ),
        };
        encoded.map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())
    })
}

fn flatten_alpha(img: &RgbaImage, bg: [u8; 3]) -> image::RgbImage {
    let mut out = image::RgbImage::new(img.width(), img.height());
    for (o, p) in out.pixels_mut().zip(img.pixels()) {
        let a = p.0[3] as u32;
        for c in 0..3 {
            o.0[c] = ((p.0[c] as u32 * a + bg[c] as u32 * (255 - a)) / 255) as u8;
        }
    }
    out
}

pub fn save_project(path: &Path, base: &RgbaImage, objs: &[Obj]) -> Result<(), String> {
    let proj = Project {
        app: "ScreenCraft".into(),
        version: 1,
        width: base.width(),
        height: base.height(),
        base: SImg(std::sync::Arc::new(base.clone())),
        objs: objs.to_vec(),
    };
    let s = serde_json::to_string(&proj).map_err(|e| e.to_string())?;
    use std::io::Write;
    atomic_write(path, |mut file| {
        file.write_all(s.as_bytes()).map_err(|e| e.to_string())
    })
}

pub fn load_project(path: &Path) -> Result<(RgbaImage, Vec<Obj>), String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let p: Project =
        serde_json::from_str(&s).map_err(|e| format!("Keine gültige ScreenCraft-Datei: {}", e))?;
    Ok(((*p.base.0).clone(), p.objs))
}

pub fn load_gif_frames(path: &Path) -> Result<Vec<(RgbaImage, u16)>, String> {
    use image::AnimationDecoder;
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let dec = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(f))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    use image::ImageDecoder;
    let (w, h) = dec.dimensions();
    let budget = 512 * 1024 * 1024 / (u64::from(w) * u64::from(h) * 4).max(1);
    if budget == 0 {
        return Err("GIF-Bild zu groß".into());
    }
    for fr in dec.into_frames() {
        let fr = fr.map_err(|e| e.to_string())?;
        let (n, d) = fr.delay().numer_denom_ms();
        let ms = if d == 0 { 100 } else { n / d };
        out.push((fr.into_buffer(), (ms / 10).max(2) as u16));
        if out.len() > 3000 || out.len() as u64 > budget {
            return Err("GIF überschreitet 512 MiB oder 3.000 Einzelbilder".into());
        }
    }
    if out.is_empty() {
        return Err("Leere GIF-Datei".into());
    }
    Ok(out)
}

pub fn save_gif(frames: &[(std::sync::Arc<RgbaImage>, u16)], path: &Path) -> Result<(), String> {
    let first = &frames.first().ok_or("leer")?.0;
    use std::io::Write;
    if first.width() > 65535 || first.height() > 65535 {
        return Err("GIF-Bild zu groß".into());
    }
    atomic_write(path, |f| {
        let mut enc = gif::Encoder::new(
            std::io::BufWriter::new(f),
            first.width() as u16,
            first.height() as u16,
            &[],
        )
        .map_err(|e| e.to_string())?;
        enc.set_repeat(gif::Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        for (img, d) in frames {
            let mut buf = img.as_raw().clone();
            let mut fr =
                gif::Frame::from_rgba_speed(img.width() as u16, img.height() as u16, &mut buf, 10);
            fr.delay = *d;
            enc.write_frame(&fr).map_err(|e| e.to_string())?;
        }
        enc.into_inner()
            .map_err(|e| e.to_string())?
            .flush()
            .map_err(|e| e.to_string())
    })
}

#[derive(Clone)]
pub struct LibEntry {
    pub base: PathBuf,
    pub name: String,
    pub is_gif: bool,
    pub modified: SystemTime,
    pub size: u64,
}

pub fn library_files(path: &Path) -> Vec<PathBuf> {
    let mut files = vec![path.to_owned()];
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("scraft"))
    {
        let png = path.with_extension("png");
        if png.is_file() {
            files.push(png);
        }
    }
    files
}

/// Lists the captures in the library folder, newest first.
pub fn list_library(dir: &Path) -> Vec<LibEntry> {
    let mut out: Vec<LibEntry> = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !e.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !matches!(ext.as_str(), "png" | "scraft" | "gif") {
            continue;
        }
        if ext == "png" && p.with_extension("scraft").is_file() {
            continue;
        }
        let is_gif = ext == "gif";
        // Full path uniquely identifies this entry. A GIF and a PNG can share a stem.
        let base = p.clone();
        let meta = std::fs::metadata(&p).ok();
        out.push(LibEntry {
            name: base
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            base,
            is_gif,
            modified: meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH),
            size: meta.map(|m| m.len()).unwrap_or(0),
        });
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

pub fn thumb(img: &RgbaImage, max: u32) -> RgbaImage {
    let k = (max as f32 / img.width().max(img.height()) as f32).min(1.0);
    let (w, h) = (
        ((img.width() as f32 * k) as u32).max(1),
        ((img.height() as f32 * k) as u32).max(1),
    );
    image::imageops::thumbnail(img, w, h)
}

pub fn to_color_image(img: &RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    )
}

pub fn flatten_doc(d: &Doc) -> RgbaImage {
    render::flatten(&d.base, &d.objs)
}

pub fn age_label(t: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if secs < 60 {
        "gerade eben".into()
    } else if secs < 3600 {
        format!("vor {} Min.", secs / 60)
    } else if secs < 86400 {
        format!("vor {} Std.", secs / 3600)
    } else {
        format!("vor {} Tagen", secs / 86400)
    }
}

pub fn open_in_explorer(path: &Path) {
    let _ = std::process::Command::new("explorer")
        .arg("/select,")
        .arg(path)
        .spawn();
}
pub fn open_folder(path: &Path) {
    if std::fs::create_dir_all(path).is_ok() {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
}
