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
    let project = library_path(base, "scraft");
    let png = library_path(base, "png");
    // Keep the old project until its companion PNG has also been committed.
    // A hard link costs no extra image storage. Fall back to copying on FAT.
    let previous = if project.try_exists().map_err(|e| e.to_string())? {
        let backup =
            project.with_file_name(format!(".sc-{}-{}.bak", std::process::id(), unique_id()));
        if std::fs::hard_link(&project, &backup).is_err() {
            let mut input = std::fs::File::open(&project).map_err(|e| e.to_string())?;
            let mut output = std::fs::File::create_new(&backup).map_err(|e| e.to_string())?;
            if let Err(e) = std::io::copy(&mut input, &mut output) {
                drop(output);
                let _ = std::fs::remove_file(&backup);
                return Err(e.to_string());
            }
        }
        Some(backup)
    } else {
        None
    };
    let saved = save_project(&project, img, objects);
    if saved.is_ok() {
        if let Err(e) = save_image(&flat, &png, SaveFormat::Png, 90) {
            let restored = match &previous {
                Some(backup) => std::fs::rename(backup, &project),
                None => std::fs::remove_file(&project),
            };
            if let Err(restore_error) = restored {
                return Err(format!("{e} Wiederherstellung fehlgeschlagen ({restore_error}). Bitte den Bibliotheksordner prüfen."));
            }
            return Err(e);
        }
    }
    if let Some(backup) = previous {
        std::fs::remove_file(&backup).map_err(|e| {
            format!(
                "Sicherung {} konnte nicht entfernt werden: {e}",
                backup.display()
            )
        })?;
    }
    saved?;
    Ok(flat)
}

pub fn save_image(img: &RgbaImage, path: &Path, fmt: SaveFormat, jpeg_q: u8) -> Result<(), String> {
    use std::io::Write;
    if img.width() == 0 || img.height() == 0 {
        return Err("Leeres Bild".into());
    }
    if fmt == SaveFormat::Gif {
        return write_gif(std::iter::once((img, 0)), path);
    }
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
                // Fit the picture inside a square, with transparent margins.
                let longest = img.width().max(img.height());
                let side = longest.min(256);
                let scaled = |v| {
                    ((u64::from(v) * u64::from(side) + u64::from(longest) / 2) / u64::from(longest))
                        .max(1) as u32
                };
                let (w, h) = (scaled(img.width()), scaled(img.height()));
                let fitted =
                    image::imageops::resize(img, w, h, image::imageops::FilterType::Lanczos3);
                let mut icon = RgbaImage::new(side, side);
                image::imageops::replace(
                    &mut icon,
                    &fitted,
                    ((side - w) / 2).into(),
                    ((side - h) / 2).into(),
                );
                icon.write_to(&mut writer, image::ImageFormat::Ico)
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

const PROJECT_APP: &str = "ScreenCraft";
const PROJECT_VERSION: u32 = 1;

pub fn save_project(path: &Path, base: &RgbaImage, objs: &[Obj]) -> Result<(), String> {
    let proj = Project {
        app: PROJECT_APP.into(),
        version: PROJECT_VERSION,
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
    let p: Project = serde_json::from_str(s.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Keine gültige ScreenCraft-Datei: {}", e))?;
    if p.app != PROJECT_APP {
        return Err("Diese Datei ist kein ScreenCraft-Projekt.".into());
    }
    if p.version != PROJECT_VERSION {
        return Err(format!(
            "Projektversion {} wird nicht unterstützt.",
            p.version
        ));
    }
    if p.width == 0 || p.height == 0 || p.base.0.dimensions() != (p.width, p.height) {
        return Err("Die Projektgröße stimmt nicht mit dem eingebetteten Bild überein.".into());
    }
    Ok((std::sync::Arc::unwrap_or_clone(p.base.0), p.objs))
}

const GIF_LIMIT_ERROR: &str = "GIF überschreitet 512 MiB oder 3.000 Einzelbilder";

/// Bound the decoded RGBA data consistently during recording, import and export.
pub(crate) fn gif_frame_limit((width, height): (u32, u32)) -> usize {
    if !(1..=65535).contains(&width) || !(1..=65535).contains(&height) {
        return 0;
    }
    let bytes = u64::from(width) * u64::from(height) * 4;
    (512 * 1024 * 1024 / bytes).min(3000) as usize
}

pub fn load_gif_frames(path: &Path) -> Result<Vec<(RgbaImage, u16)>, String> {
    use image::AnimationDecoder;
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut dec = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(f))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    use image::ImageDecoder;
    let (w, h) = dec.dimensions();
    let budget = gif_frame_limit((w, h));
    if budget == 0 {
        return Err("Das GIF hat keine gültige Bildgröße oder ist zu groß.".into());
    }
    // A subframe may have its own dimensions. Constrain these as well as the
    // logical canvas before the decoder allocates its compositing buffers.
    let mut limits = image::Limits::no_limits();
    limits.max_image_width = Some(w);
    limits.max_image_height = Some(h);
    dec.set_limits(limits).map_err(|e| e.to_string())?;
    for fr in dec.into_frames() {
        if out.len() == budget {
            return Err(GIF_LIMIT_ERROR.into());
        }
        let fr = fr.map_err(|e| e.to_string())?;
        let (n, d) = fr.delay().numer_denom_ms();
        let ms = n.checked_div(d).unwrap_or(100);
        // The player handles its own minimum delay. Preserve the file timing on export.
        out.push((fr.into_buffer(), (ms / 10) as u16));
    }
    if out.is_empty() {
        return Err("Leere GIF-Datei".into());
    }
    Ok(out)
}

pub fn save_gif(frames: &[(std::sync::Arc<RgbaImage>, u16)], path: &Path) -> Result<(), String> {
    write_gif(frames.iter().map(|(img, d)| (img.as_ref(), *d)), path)
}

fn write_gif<'a>(
    frames: impl ExactSizeIterator<Item = (&'a RgbaImage, u16)> + Clone,
    path: &Path,
) -> Result<(), String> {
    use std::io::Write;
    let (first, _) = frames.clone().next().ok_or("Leere GIF-Datei")?;
    let dims = first.dimensions();
    let budget = gif_frame_limit(dims);
    if budget == 0 {
        return Err("Das GIF hat keine gültige Bildgröße oder ist zu groß.".into());
    }
    if frames.len() > budget {
        return Err(GIF_LIMIT_ERROR.into());
    }
    if frames.clone().any(|(img, _)| img.dimensions() != dims) {
        return Err("Alle GIF-Einzelbilder müssen dieselbe Größe haben.".into());
    }
    atomic_write(path, |f| {
        let mut enc = gif::Encoder::new(
            std::io::BufWriter::new(f),
            first.width() as u16,
            first.height() as u16,
            &[],
        )
        .map_err(|e| e.to_string())?;
        if frames.len() > 1 {
            enc.set_repeat(gif::Repeat::Infinite)
                .map_err(|e| e.to_string())?;
        }
        for (img, d) in frames {
            let mut buf = img.as_raw()[..(dims.0 as usize * dims.1 as usize * 4)].to_vec();
            // GIF has only one transparent palette index, regardless of RGB.
            for rgba in buf.as_chunks_mut::<4>().0 {
                if rgba[3] == 0 {
                    rgba[..3].fill(0);
                }
            }
            let mut fr =
                gif::Frame::from_rgba_speed(img.width() as u16, img.height() as u16, &mut buf, 10);
            // These are full composited frames. Clear the previous frame so
            // transparent pixels cannot reveal old content in the next frame.
            fr.dispose = gif::DisposalMethod::Background;
            fr.delay = d;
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
    out.sort_by_key(|e| std::cmp::Reverse(e.modified));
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use std::sync::Arc;

    #[test]
    fn project_rejects_wrong_application_version_or_embedded_size() {
        let dir = test_dir("project");
        let file = dir.join("Änderung.scraft");
        let base = RgbaImage::from_pixel(7, 9, Rgba([50, 80, 90, 160]));
        save_project(&file, &base, &[]).unwrap();
        assert_eq!(load_project(&file).unwrap().0, base);
        let valid: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        for (field, invalid) in [
            ("app", "Other".into()),
            ("version", 2.into()),
            ("version", 0.into()),
            ("width", 8.into()),
            ("height", 0.into()),
        ] {
            let mut project = valid.clone();
            project[field] = invalid;
            std::fs::write(&file, project.to_string()).unwrap();
            assert!(load_project(&file).is_err(), "{field}");
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn icon_centers_landscape_and_portrait_without_stretching() {
        let dir = test_dir("ico");
        let file = dir.join("icon.ico");
        for (w, h, size, pad_x, pad_y) in [(640, 320, 256, 0, 64), (12, 24, 24, 6, 0)] {
            let color = Rgba([50, 80, 90, 255]);
            let base = RgbaImage::from_pixel(w, h, color);
            save_image(&base, &file, SaveFormat::Ico, 90).unwrap();
            let icon = image::open(&file).unwrap().into_rgba8();
            assert_eq!(icon.dimensions(), (size, size));
            for (x, y, p) in icon.enumerate_pixels() {
                let inside =
                    (pad_x..size - pad_x).contains(&x) && (pad_y..size - pad_y).contains(&y);
                assert_eq!(p[3], if inside { 255 } else { 0 });
            }
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn gif_does_not_leave_trails_or_reveal_transparent_rgb() {
        let dir = test_dir("transparency");
        let file = dir.join("farbig.gif");
        let first = Arc::new(RgbaImage::from_pixel(3, 1, Rgba([180, 90, 90, 255])));
        let second = Arc::new(RgbaImage::from_fn(3, 1, |x, _| match x {
            0 => Rgba([50, 180, 80, 255]),
            1 => Rgba([210, 220, 230, 0]),
            _ => Rgba([5, 6, 7, 0]),
        }));
        save_gif(&[(first.clone(), 7), (second.clone(), 12)], &file).unwrap();
        let frames = load_gif_frames(&file).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(&frames[0].0, &*first);
        assert_eq!((frames[0].1, frames[1].1), (7, 12));
        assert_eq!(frames[1].0.get_pixel(0, 0), second.get_pixel(0, 0));
        for x in 1..3 {
            assert_eq!(frames[1].0.get_pixel(x, 0)[3], 0);
        }
        save_image(&second, &file, SaveFormat::Gif, 90).unwrap();
        let still = load_gif_frames(&file).unwrap().remove(0).0;
        assert_eq!(still, frames[1].0);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn gif_reads_exact_frame_limit_and_preserves_short_delays() {
        let dir = test_dir("gif-read");
        let file = dir.join("kurz.gif");
        let frame = Arc::new(RgbaImage::new(1, 1));
        let mut frames = vec![(frame, 1); 3000];
        frames[0].1 = 0;
        frames[2].1 = u16::MAX;
        save_gif(&frames, &file).unwrap();
        let decoded = load_gif_frames(&file).unwrap();
        assert_eq!(decoded.len(), 3000);
        assert_eq!((decoded[0].1, decoded[1].1, decoded[2].1), (0, 1, u16::MAX));

        // Build an external file above the frame limit with tiny shared test data.
        let mut enc = gif::Encoder::new(Vec::new(), 1, 1, &[0, 0, 0, 255, 255, 255]).unwrap();
        let fr = gif::Frame::from_indexed_pixels(1, 1, vec![0], None);
        for _ in 0..3001 {
            enc.write_frame(&fr).unwrap();
        }
        std::fs::write(&file, enc.into_inner().unwrap()).unwrap();
        assert_eq!(load_gif_frames(&file).unwrap_err(), GIF_LIMIT_ERROR);

        let mut bytes = gif::Encoder::new(Vec::new(), 2, 2, &[0, 0, 0, 255, 255, 255]).unwrap();
        bytes
            .write_frame(&gif::Frame::from_indexed_pixels(2, 2, vec![0; 4], None))
            .unwrap();
        let mut gif = bytes.into_inner().unwrap();
        for dims in [[1, 0, 1, 0], [255, 255, 255, 255]] {
            gif[6..10].copy_from_slice(&dims);
            std::fs::write(&file, &gif).unwrap();
            assert!(load_gif_frames(&file).is_err());
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn gif_palette_does_not_make_opaque_pixels_transparent() {
        let dir = test_dir("gif-palette");
        let file = dir.join("farben.gif");
        let mut img = RgbaImage::from_fn(128, 128, |x, y| {
            Rgba([x as u8, y as u8, (x ^ y) as u8, 255])
        });
        img.put_pixel(127, 127, Rgba([0, 0, 0, 0]));
        save_image(&img, &file, SaveFormat::Gif, 90).unwrap();
        let decoded = load_gif_frames(&file).unwrap().remove(0).0;
        for (src, dst) in img.pixels().zip(decoded.pixels()) {
            assert_eq!(src[3], dst[3]);
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn gif_rejects_inconsistent_or_excessive_frames_before_replacing_a_file() {
        let dir = test_dir("gif-limit");
        let file = dir.join("vorhanden.gif");
        std::fs::write(&file, b"existing").unwrap();
        let frame = (Arc::new(RgbaImage::new(1, 1)), 4);
        let large = (Arc::new(RgbaImage::new(1024, 1024)), 4);
        assert_eq!(gif_frame_limit((1, 1)), 3000);
        assert_eq!(gif_frame_limit((1024, 1024)), 128);
        assert_eq!(gif_frame_limit((65535, 65535)), 0);
        for frames in [
            vec![],
            vec![frame.clone(), (Arc::new(RgbaImage::new(2, 1)), 3)],
            vec![(Arc::new(RgbaImage::new(0, 1)), 3)],
            vec![(Arc::new(RgbaImage::new(65536, 1)), 3)],
            vec![frame; 3001],
            vec![large; 129],
        ] {
            assert!(save_gif(&frames, &file).is_err());
            assert_eq!(std::fs::read(&file).unwrap(), b"existing");
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
