//! Windows built-in codecs: HEIC / AVIF decoding and text recognition (OCR), in-process and offline.
use std::path::Path;

use image::DynamicImage;

use crate::util::Res;

/// A recognised word and its box in image pixels.
pub struct Word {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use image::RgbaImage;
    use windows::core::Result as WinResult;
    use windows::Graphics::Imaging::*;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

    fn decoder(bytes: &[u8]) -> WinResult<BitmapDecoder> {
        let stream = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
        w.WriteBytes(bytes)?;
        w.StoreAsync()?.join()?;
        w.DetachStream()?;
        BitmapDecoder::CreateAsync(&stream)?.join()
    }

    pub fn decode(path: &Path) -> Res<DynamicImage> {
        let bytes = std::fs::read(path).map_err(|e| format!("Could not read the image: {e}"))?;
        let run = || -> WinResult<(u32, u32, Vec<u8>)> {
            let d = decoder(&bytes)?;
            let (w, h) = (d.OrientedPixelWidth()?, d.OrientedPixelHeight()?);
            let px = d
                .GetPixelDataTransformedAsync(
                    BitmapPixelFormat::Rgba8,
                    BitmapAlphaMode::Straight,
                    &BitmapTransform::new()?,
                    ExifOrientationMode::RespectExifOrientation,
                    ColorManagementMode::ColorManageToSRgb,
                )?
                .join()?;
            Ok((w, h, px.DetachPixelData()?.to_vec()))
        };
        let (w, h, px) = run().map_err(|_| {
            "Windows can't open this picture yet. Install the free \"HEIF Image Extensions\" (HEIC) or \"AV1 Video Extension\" (AVIF) from the Microsoft Store, then try again.".to_string()
        })?;
        RgbaImage::from_raw(w, h, px).map(DynamicImage::ImageRgba8).ok_or_else(|| "The picture is damaged".into())
    }

    pub fn ocr(img: &DynamicImage) -> Res<Vec<Vec<Word>>> {
        let max = OcrEngine::MaxImageDimension().unwrap_or(2600).min(4000);
        let (w0, h0) = (img.width(), img.height());
        let small = if w0.max(h0) > max { img.resize(max, max, image::imageops::FilterType::Triangle) } else { img.clone() };
        let back = w0 as f32 / small.width().max(1) as f32;
        let png = crate::imgtools::encode(&small, image::ImageFormat::Bmp, 100)?;
        let run = || -> WinResult<Vec<Vec<Word>>> {
            let bmp = decoder(&png)?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.join()?;
            let eng = OcrEngine::TryCreateFromUserProfileLanguages()?;
            let res = eng.RecognizeAsync(&bmp)?.join()?;
            let mut lines = Vec::new();
            for l in res.Lines()? {
                let mut words = Vec::new();
                for wd in l.Words()? {
                    let r = wd.BoundingRect()?;
                    words.push(Word { text: wd.Text()?.to_string_lossy(), x: r.X * back, y: r.Y * back, w: r.Width * back, h: r.Height * back });
                }
                lines.push(words);
            }
            Ok(lines)
        };
        run().map_err(|e| format!("Text recognition isn't available. Add your language under Windows Settings > Time & language. ({})", e.message()))
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn decode(_: &Path) -> Res<DynamicImage> {
        Err("HEIC and AVIF need Windows".into())
    }
    pub fn ocr(_: &DynamicImage) -> Res<Vec<Vec<Word>>> {
        Err("Text recognition needs Windows".into())
    }
}

pub use imp::{decode, ocr};
