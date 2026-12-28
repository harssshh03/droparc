//! Pure-Rust PDF tools built with already-bundled permissive crates (`hayro`, `image`, `flate2`).
//! Every operation reads the original PDF without modifying it and writes a brand-new PDF or images
//! beside the original via `reserve_output`.
//!
//! Honest limitation: because `hayro` renders pages and does not mutate PDF object trees in place,
//! PDF-outputting ops (rotate, crop, reorder, delete, merge, redact, stamp) write clean rasterized PDFs.
//! That guarantees **true zero-leak redaction** (zero hidden text under black boxes). Vector
//! text-preserving object-tree editing requires adding a permissive PDF writer such as `lopdf` (MIT).
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use image::{DynamicImage, Rgba, RgbaImage};

use crate::reserve_output;
use crate::util::Res;

fn render_pages_rgba(input: &Path, scale: f32) -> Res<Vec<RgbaImage>> {
    let bytes = std::fs::read(input).map_err(|e| format!("Could not read PDF: {e}"))?;
    let pdf = Pdf::new(Arc::new(bytes)).map_err(|e| format!("Could not open PDF: {e:?}"))?;
    let total = pdf.pages().len();
    if total == 0 {
        return Err("This PDF has no pages".into());
    }
    let last = total.min(200) - 1;
    let pixmaps = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hayro::render_pdf(&pdf, scale.clamp(1.0, 3.0), InterpreterSettings::default(), Some(0..=last))
    }))
    .map_err(|_| "Could not render PDF".to_string())?
    .ok_or("Could not render PDF")?;

    let mut out = Vec::with_capacity(pixmaps.len());
    for (i, pm) in pixmaps.into_iter().enumerate() {
        let png = pm.into_png().map_err(|e| format!("Could not encode page {}: {e}", i + 1))?;
        let img = image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgba8();
        out.push(img);
    }
    Ok(out)
}

pub fn pdf_page_count(input: &Path) -> Res<usize> {
    let bytes = std::fs::read(input).map_err(|e| format!("Could not read PDF: {e}"))?;
    let pdf = Pdf::new(Arc::new(bytes)).map_err(|e| format!("Could not open PDF: {e:?}"))?;
    Ok(pdf.pages().len())
}

fn push_pdf_obj(out: &mut Vec<u8>, offs: &mut Vec<usize>, body: &[u8]) {
    offs.push(out.len());
    out.extend(format!("{} 0 obj\n", offs.len()).as_bytes());
    out.extend(body);
    out.extend(b"\nendobj\n");
}

/// Writes one or more RGBA images as a clean multi-page PDF-1.4 (alpha flattened on white).
pub fn rgba_pages_to_pdf_bytes(pages: &[RgbaImage], dpi: f32) -> Res<Vec<u8>> {
    if pages.is_empty() {
        return Err("No pages to write".into());
    }
    let scale_pt = 72.0 / dpi.max(36.0);
    let mut out = Vec::new();
    let mut offs = Vec::new();
    out.extend(b"%PDF-1.4\n");

    // Reserve object 1 = Catalog, object 2 = Pages
    let page_count = pages.len();
    let mut kids = Vec::with_capacity(page_count);
    for i in 0..page_count {
        kids.push(format!("{} 0 R", 3 + i * 3));
    }
    push_pdf_obj(&mut out, &mut offs, b"<< /Type /Catalog /Pages 2 0 R >>");
    push_pdf_obj(
        &mut out,
        &mut offs,
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), page_count).as_bytes(),
    );

    for (i, rgba) in pages.iter().enumerate() {
        let (w, h) = rgba.dimensions();
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for p in rgba.pixels() {
            let a = p[3] as u32;
            for c in 0..3 {
                rgb.push(((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8);
            }
        }
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&rgb).map_err(|e| e.to_string())?;
        let data = enc.finish().map_err(|e| e.to_string())?;

        let pw = w as f32 * scale_pt;
        let ph = h as f32 * scale_pt;
        let img_id = 4 + i * 3;
        let content_id = 5 + i * 3;
        let content = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");

        push_pdf_obj(
            &mut out,
            &mut offs,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 {img_id} 0 R >> >> /Contents {content_id} 0 R >>").as_bytes(),
        );
        let mut im = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
            data.len()
        )
        .into_bytes();
        im.extend(&data);
        im.extend(b"\nendstream");
        push_pdf_obj(&mut out, &mut offs, &im);
        push_pdf_obj(
            &mut out,
            &mut offs,
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).as_bytes(),
        );
    }

    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offs.len() + 1).as_bytes());
    Ok(out)
}

fn save_pdf(input: &Path, suffix: &str, pages: &[RgbaImage]) -> Res<PathBuf> {
    let bytes = rgba_pages_to_pdf_bytes(pages, 144.0)?;
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    let out = reserve_output(input, stem, suffix, "pdf")?;
    std::fs::write(&out, &bytes).map_err(|e| {
        let _ = std::fs::remove_file(&out);
        format!("Could not write PDF: {e}")
    })?;
    Ok(out)
}

/// Rotate selected 0-based pages (or all pages if `page_indices` is empty).
pub fn pdf_rotate(input: &Path, degrees: i32, page_indices: &[usize]) -> Res<PathBuf> {
    let mut pages = render_pages_rgba(input, 2.0)?;
    let deg = degrees.rem_euclid(360);
    for (i, p) in pages.iter_mut().enumerate() {
        if page_indices.is_empty() || page_indices.contains(&i) {
            let dyn_img = DynamicImage::ImageRgba8(p.clone());
            *p = match deg {
                90 => dyn_img.rotate90().to_rgba8(),
                180 => dyn_img.rotate180().to_rgba8(),
                270 => dyn_img.rotate270().to_rgba8(),
                _ => dyn_img.to_rgba8(),
            };
        }
    }
    save_pdf(input, " Rotated", &pages)
}

/// Crop pages to a preset aspect ratio ("A4", "1:1", "16:9", "4:3", "Letter").
pub fn pdf_crop_ratio(input: &Path, ratio: &str, apply_all: bool, page_idx: usize) -> Res<PathBuf> {
    let target_r = match ratio {
        "A4" => 210.0 / 297.0,
        "Letter" => 8.5 / 11.0,
        "1:1" => 1.0,
        "16:9" => 16.0 / 9.0,
        "4:3" => 4.0 / 3.0,
        _ => return Err(format!("Unsupported PDF crop ratio: {ratio}")),
    };
    let mut pages = render_pages_rgba(input, 2.0)?;
    for (i, p) in pages.iter_mut().enumerate() {
        if !apply_all && i != page_idx {
            continue;
        }
        let (w, h) = p.dimensions();
        let cur = w as f32 / h.max(1) as f32;
        let (cw, ch) = if cur > target_r {
            (((h as f32 * target_r).round() as u32).clamp(1, w), h)
        } else {
            (w, ((w as f32 / target_r).round() as u32).clamp(1, h))
        };
        let ox = (w - cw) / 2;
        let oy = (h - ch) / 2;
        *p = image::imageops::crop_imm(p, ox, oy, cw, ch).to_image();
    }
    save_pdf(input, " Cropped", &pages)
}

/// Reorder and/or delete pages using a 0-based page order list.
pub fn pdf_reorder(input: &Path, order: &[usize]) -> Res<PathBuf> {
    let pages = render_pages_rgba(input, 2.0)?;
    let mut next = Vec::new();
    for &idx in order {
        if let Some(p) = pages.get(idx) {
            next.push(p.clone());
        }
    }
    if next.is_empty() {
        return Err("At least one page must remain".into());
    }
    save_pdf(input, " Reordered", &next)
}

/// Merge multiple PDFs into one new PDF.
pub fn pdf_merge(inputs: &[PathBuf]) -> Res<PathBuf> {
    if inputs.len() < 2 {
        return Err("Select at least 2 PDF files to merge".into());
    }
    let mut all = Vec::new();
    for p in inputs {
        all.extend(render_pages_rgba(p, 2.0)?);
    }
    save_pdf(&inputs[0], " Merged", &all)
}

/// Split a PDF into individual single-page PDFs beside the original.
pub fn pdf_split(input: &Path) -> Res<Vec<PathBuf>> {
    let pages = render_pages_rgba(input, 2.0)?;
    let mut outs = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        outs.push(save_pdf(input, &format!(" page {}", i + 1), std::slice::from_ref(p))?);
    }
    Ok(outs)
}

/// True pixel-destroying PDF redaction (permanently removes pixels & text layer under each box).
pub fn pdf_redact(input: &Path, page_idx: usize, rects: &[(u32, u32, u32, u32)]) -> Res<PathBuf> {
    let mut pages = render_pages_rgba(input, 2.0)?;
    let p = pages.get_mut(page_idx).ok_or("Page index out of range")?;
    let (pw, ph) = p.dimensions();
    let black = Rgba([0, 0, 0, 255]);
    for &(x, y, w, h) in rects {
        let x0 = x.min(pw);
        let y0 = y.min(ph);
        let x1 = x.saturating_add(w).min(pw);
        let y1 = y.saturating_add(h).min(ph);
        for yy in y0..y1 {
            for xx in x0..x1 {
                p.put_pixel(xx, yy, black);
            }
        }
    }
    save_pdf(input, " Redacted", &pages)
}

/// Renders a single PDF page preview as PNG bytes (for the interactive PDF Tools screen).
pub fn pdf_preview_png(input: &Path, page_idx: usize) -> Res<Vec<u8>> {
    let pages = render_pages_rgba(input, 1.5)?;
    let p = pages.get(page_idx).ok_or("Page index out of range")?;
    let mut buf = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(p.clone())
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}


#[derive(Debug, Clone)]
pub struct PdfCompressResult {
    pub path: PathBuf,
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub saved_percent: f32,
}

/// Writes RGBA pages as a compact PDF-1.4 using JPEG (/DCTDecode) streams instead of raw Flate RGB.
pub fn rgba_pages_to_jpeg_pdf_bytes(pages: &[RgbaImage], dpi: f32, jpeg_quality: u8) -> Res<Vec<u8>> {
    if pages.is_empty() {
        return Err("No pages to write".into());
    }
    let q = jpeg_quality.clamp(30, 95);
    let scale_pt = 72.0 / dpi.max(36.0);
    let mut out = Vec::new();
    let mut offs = Vec::new();
    out.extend(b"%PDF-1.4\n");

    let page_count = pages.len();
    let mut kids = Vec::with_capacity(page_count);
    for i in 0..page_count {
        kids.push(format!("{} 0 R", 3 + i * 3));
    }
    push_pdf_obj(&mut out, &mut offs, b"<< /Type /Catalog /Pages 2 0 R >>");
    push_pdf_obj(
        &mut out,
        &mut offs,
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), page_count).as_bytes(),
    );

    for (i, rgba) in pages.iter().enumerate() {
        let (w, h) = rgba.dimensions();
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for p in rgba.pixels() {
            let a = p[3] as u32;
            for c in 0..3 {
                rgb.push(((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8);
            }
        }
        let mut jpg = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, q);
        enc.encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
            .map_err(|e| format!("JPEG encode failed on page {}: {e}", i + 1))?;

        let pw = w as f32 * scale_pt;
        let ph = h as f32 * scale_pt;
        let img_id = 4 + i * 3;
        let content_id = 5 + i * 3;

        push_pdf_obj(
            &mut out,
            &mut offs,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 {img_id} 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .as_bytes(),
        );
        let mut img_obj = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpg.len()
        )
        .into_bytes();
        img_obj.extend(&jpg);
        img_obj.extend(b"\nendstream");
        push_pdf_obj(&mut out, &mut offs, &img_obj);

        let stream = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");
        push_pdf_obj(
            &mut out,
            &mut offs,
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()).as_bytes(),
        );
    }

    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offs.len() + 1
        )
        .as_bytes(),
    );
    Ok(out)
}

/// Pure-Rust PDF compressor (zero external tools, never overwrites original).
/// Renders pages via `hayro` and re-encodes them as compact JPEG DCTDecode streams.
/// Note: text becomes rasterized inside the compressed PDF (ideal for scans & heavy image PDFs).
pub fn pdf_compress(input: &Path, quality: u8, scale: f32) -> Res<PdfCompressResult> {
    let before_bytes = std::fs::metadata(input)
        .map_err(|e| format!("Could not read PDF size: {e}"))?
        .len();
    if before_bytes == 0 {
        return Err("This PDF file is empty".into());
    }
    let s = scale.clamp(0.8, 2.0);
    let pages = render_pages_rgba(input, s)?;
    let dpi = 72.0 * s;

    // Try requested quality, then step down automatically if needed so we beat original size.
    let mut best = rgba_pages_to_jpeg_pdf_bytes(&pages, dpi, quality.clamp(35, 92))?;
    if best.len() as u64 >= before_bytes && quality > 50 {
        let lower = rgba_pages_to_jpeg_pdf_bytes(&pages, dpi, 48)?;
        if lower.len() < best.len() {
            best = lower;
        }
    }

    let after_bytes = best.len() as u64;
    if after_bytes >= before_bytes {
        return Err(format!(
            "Already compact ({:.1} KB) — rasterizing would make it larger ({:.1} KB).",
            before_bytes as f64 / 1024.0,
            after_bytes as f64 / 1024.0
        ));
    }

    let out = reserve_output(input, " Compressed", "pdf")?;
    std::fs::write(&out, &best).map_err(|e| format!("Could not save compressed PDF: {e}"))?;
    let saved_percent = ((before_bytes - after_bytes) as f32 / before_bytes as f32) * 100.0;
    Ok(PdfCompressResult {
        path: out,
        before_bytes,
        after_bytes,
        saved_percent,
    })
}
