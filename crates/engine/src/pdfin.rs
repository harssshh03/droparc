//! PDF input: selectable text (TXT / MD / DOCX / EPUB) and page images (PNG / JPG), all in-process.
use std::path::Path;
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;

use crate::doc::{Block, Doc, Run};
use crate::util::{read_bytes, Res};
use crate::Out;

/// Safety limit so a 2000-page PDF can't fill the disk with images.
const MAX_IMAGE_PAGES: usize = 200;

pub fn convert(input: &Path, t: &str, title: &str) -> Res<Vec<Out>> {
    let bytes = read_bytes(input)?;
    match t {
        "png" | "jpg" => pages_to_images_at_scale(bytes, t, crate::prefs().pdf_dpi as f32 / 72.0),
        "pptx" => {
            let mut pages = Vec::new();
            for p in pages_to_images_at_scale(bytes, "jpg", 2.0)? {
                let (w, h) = image::load_from_memory(&p.bytes).map(|i| (i.width() as f32 / 2.0, i.height() as f32 / 2.0)).map_err(|e| e.to_string())?;
                pages.push((p.bytes, w, h));
            }
            Ok(Out::one(crate::pptx::from_images(&pages)?))
        }
        _ => {
            let doc = match text_doc(&bytes, title) {
                Ok(d) => d,
                // Scanned / image-only PDF (e.g. a photo saved as PDF): there is no text to extract, but DOCX and
                // EPUB can still carry the pages as pictures, so the conversion works instead of failing.
                Err(e) if e == NO_TEXT && matches!(t, "docx" | "epub") => scan_doc(bytes, title)?,
                Err(e) => return Err(e),
            };
            Ok(Out::one(crate::write_doc(&doc, t, title)?))
        }
    }
}

const NO_TEXT: &str = "This PDF is a scan (pictures of pages), so there is no text to extract. Pick DOCX or EPUB to keep the pages as images, or PNG/JPG.";

/// A document made only of the rendered page images, for PDFs without selectable text.
fn scan_doc(bytes: Vec<u8>, title: &str) -> Res<Doc> {
    let pages = pages_to_images_at_scale(bytes, "png", 2.0)?;
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    for (i, p) in pages.into_iter().enumerate() {
        if i > 0 {
            doc.blocks.push(Block::PageBreak);
        }
        doc.blocks.push(Block::Image(p.bytes));
    }
    Ok(doc)
}

fn text_doc(bytes: &[u8], title: &str) -> Res<Doc> {
    let pages = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes))
        .map_err(|_| "This PDF could not be read".to_string())?
        .map_err(|e| format!("Could not read PDF text: {e}"))?;
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    for (i, page) in pages.iter().enumerate() {
        if i > 0 && !doc.blocks.is_empty() {
            doc.blocks.push(Block::PageBreak);
        }
        for para in split_paragraphs(page) {
            doc.blocks.push(Block::Para(vec![Run::plain(para)]));
        }
    }
    if doc.is_empty() {
        return Err(NO_TEXT.into());
    }
    Ok(doc)
}

/// Joins wrapped lines into paragraphs; blank lines separate paragraphs.
fn split_paragraphs(page: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for line in page.replace("\r\n", "\n").lines() {
        let l = line.trim();
        if l.is_empty() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if cur.is_empty() {
            cur.push_str(l);
        } else if cur.ends_with('-') && l.chars().next().is_some_and(|c| c.is_lowercase()) {
            cur.pop(); // re-join hyphenated line breaks
            cur.push_str(l);
        } else {
            cur.push(' ');
            cur.push_str(l);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(crate) fn pages_to_images_at_scale(bytes: Vec<u8>, t: &str, scale: f32) -> Res<Vec<Out>> {
    let pdf = Pdf::new(Arc::new(bytes)).map_err(|e| format!("Could not open PDF: {e:?}"))?;
    let total = pdf.pages().len();
    if total == 0 {
        return Err("This PDF has no pages".into());
    }
    let last = total.min(MAX_IMAGE_PAGES) - 1;
    let pixmaps = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hayro::render_pdf(&pdf, scale.clamp(1.0, 4.2), InterpreterSettings::default(), Some(0..=last))))
        .map_err(|_| "This PDF could not be rendered".to_string())?
        .ok_or("This PDF could not be rendered")?;
    let many = pixmaps.len() > 1;
    let mut outs = Vec::new();
    for (i, pm) in pixmaps.into_iter().enumerate() {
        let png = pm.into_png().map_err(|e| format!("Could not encode page {}: {e}", i + 1))?;
        let bytes = if t == "png" {
            png
        } else {
            let img = image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgba8();
            // flatten transparency onto white, JPEG has no alpha
            let mut rgb = image::RgbImage::new(img.width(), img.height());
            for (x, y, p) in img.enumerate_pixels() {
                let a = p[3] as u32;
                let c = |v: u8| ((v as u32 * a + 255 * (255 - a)) / 255) as u8;
                rgb.put_pixel(x, y, image::Rgb([c(p[0]), c(p[1]), c(p[2])]));
            }
            let mut buf = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgb8(rgb).write_to(&mut buf, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
            buf.into_inner()
        };
        outs.push(Out { suffix: if many { format!(" page {}", i + 1) } else { String::new() }, bytes });
    }
    Ok(outs)
}
