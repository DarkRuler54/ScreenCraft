//! Text recognition ("Text erfassen") with the OCR engine built into Windows.

use image::RgbaImage;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

pub fn recognize(img: &RgbaImage) -> Result<String, String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let max = OcrEngine::MaxImageDimension().unwrap_or(2600);
    let mut img = img.clone();
    // small text reads better a little larger
    if img.width() < 600 && img.height() < 600 {
        img = image::imageops::resize(
            &img,
            img.width() * 2,
            img.height() * 2,
            image::imageops::FilterType::CatmullRom,
        );
    }
    if img.width() > max || img.height() > max {
        let k = max as f32 / img.width().max(img.height()) as f32;
        img = image::imageops::resize(
            &img,
            ((img.width() as f32 * k) as u32).max(1),
            ((img.height() as f32 * k) as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
    }
    let mut bgra = img.as_raw().clone();
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        px[3] = 255;
    }
    // WinRT can return a null engine with a successful HRESULT when no OCR
    // language matches. Reporting that HRESULT would say “operation successful”.
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| {
        if e.code().is_ok() {
            "Keine passende OCR-Sprache verfügbar. Bitte die Windows-Sprachoptionen für die Texterkennung prüfen.".to_owned()
        } else {
            format!("Texterkennung nicht verfügbar: {}", e.message())
        }
    })?;
    let run = || -> windows::core::Result<String> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bgra)?;
        let buffer = writer.DetachBuffer()?;
        let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            img.width() as i32,
            img.height() as i32,
            BitmapAlphaMode::Premultiplied,
        )?;
        let result = engine.RecognizeAsync(&bmp)?.get()?;
        let mut out = String::new();
        for line in result.Lines()? {
            out.push_str(&line.Text()?.to_string());
            out.push('\n');
        }
        Ok(out)
    };
    run().map_err(|e| format!("Texterkennung nicht verfügbar: {}", e.message()))
}
