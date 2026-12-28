//! PDF pages as pictures: previews, true redaction, reading text.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use image::{Rgba, RgbaImage};

use crate::util::{read_bytes, Res};
use crate::{imgtools, save_new};

fn open(input: &Path) -> Res<Pdf> {
    Pdf::new(Arc::new(read_bytes(input)?)).map_err(|_| "Could not open this PDF. It may be damaged or have a password.".to_string())
}

fn render(pdf: &Pdf, page: usize, scale: f32) -> Res<RgbaImage> {
    if page >= pdf.pages().len() {
        return Err("That page doesn't exist".into());
    }
    let pm = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hayro::render_pdf(pdf, scale, InterpreterSettings::default(), Some(page..=page))))
        .ok()
        .flatten()
        .and_then(|v| v.into_iter().next())
        .ok_or_else(|| format!("Page {} could not be drawn", page + 1))?;
    let png = pm.into_png().map_err(|e| e.to_string())?;
    image::load_from_memory(&png).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

pub fn page_count(input: &Path) -> Res<usize> {
    Ok(open(input)?.pages().len())
}

/// Renders one page (scale 1.0 = 72 dpi). Only that page is drawn.
pub fn render_page(input: &Path, page: usize, scale: f32) -> Res<RgbaImage> {
    render(&open(input)?, page, scale)
}

/// One page as JPEG bytes, at most `width` pixels wide.
pub fn page_jpeg(input: &Path, page: usize, width: u32) -> Res<Vec<u8>> {
    let pdf = open(input)?;
    let w = pdf.pages().get(page).ok_or("That page doesn't exist")?.render_dimensions().0;
    let img = render(&pdf, page, (width as f32 / w.max(1.0)).clamp(0.05, 4.0))?;
    imgtools::encode(&img.into(), image::ImageFormat::Jpeg, 85)
}

/// All selectable text in the PDF.
pub fn text(input: &Path) -> Res<String> {
    let bytes = read_bytes(input)?;
    let t = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&bytes))
        .map_err(|_| "This PDF could not be read".to_string())?
        .map_err(|e| format!("Could not read the text: {e}"))?;
    if t.trim().is_empty() { Err("No text to copy. If this is a scan, use \"Make searchable\" first.".into()) } else { Ok(t.trim().to_string()) }
}

/// A black box, as fractions of the page from the top left.
pub struct Box01 {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Redaction that can't be undone: every page is redrawn as a picture, so nothing stays under the boxes.
pub fn redact(input: &Path, boxes: &[Box01], tick: impl Fn(f32)) -> Res<PathBuf> {
    if boxes.is_empty() {
        return Err("Draw a box over what you want to hide".into());
    }
    let pdf = open(input)?;
    let n = pdf.pages().len();
    let mut pages = Vec::with_capacity(n);
    const SCALE: f32 = 2.5;
    for i in 0..n {
        let mut img = render(&pdf, i, SCALE)?;
        let (w, h) = (img.width() as f32, img.height() as f32);
        for b in boxes.iter().filter(|b| b.page == i) {
            let (x0, y0) = ((b.x * w).floor().max(0.0) as u32, (b.y * h).floor().max(0.0) as u32);
            let (x1, y1) = ((((b.x + b.w) * w).ceil() as u32).min(img.width()), (((b.y + b.h) * h).ceil() as u32).min(img.height()));
            for y in y0..y1 {
                for x in x0..x1 {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                }
            }
        }
        let jpg = imgtools::encode(&img.into(), image::ImageFormat::Jpeg, 88)?;
        pages.push((jpg, w / SCALE, h / SCALE));
        tick((i + 1) as f32 / n as f32);
    }
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    save_new(input, stem, " Redacted", "pdf", &images_to_pdf(&pages)?)
}

/// One JPEG per page: (bytes, width in points, height in points).
pub fn images_to_pdf(pages: &[(Vec<u8>, f32, f32)]) -> Res<Vec<u8>> {
    use lopdf::{dictionary, Document, Object, Stream};
    let mut d = Document::with_version("1.5");
    let root = d.new_object_id();
    let mut kids: Vec<Object> = Vec::new();
    for (jpg, w, h) in pages {
        let img = image::ImageReader::with_format(std::io::Cursor::new(jpg), image::ImageFormat::Jpeg);
        let (iw, ih) = img.into_dimensions().map_err(|e| e.to_string())?;
        let im = d.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => iw as i64, "Height" => ih as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" }, jpg.clone()));
        let c = d.add_object(Stream::new(dictionary! {}, format!("{w} 0 0 {h} 0 0 cm /I Do").into_bytes()));
        let p = d.add_object(dictionary! { "Type" => "Page", "Parent" => root, "MediaBox" => vec![0.into(), 0.into(), Object::Real(*w as f64), Object::Real(*h as f64)], "Resources" => dictionary! { "XObject" => dictionary! { "I" => im } }, "Contents" => c });
        kids.push(p.into());
    }
    d.objects.insert(root, dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids }.into());
    let cat = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    d.trailer.set("Root", cat);
    let mut out = Vec::new();
    d.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Several pictures in one PDF, one per page.
pub fn pictures_to_pdf(inputs: &[PathBuf]) -> Res<PathBuf> {
    let first = inputs.first().ok_or("Pick at least one picture")?;
    let mut pages = Vec::new();
    for p in inputs {
        let img = crate::load_image(p)?;
        let (w, h) = (img.width() as f32, img.height() as f32);
        let k = 842.0 / w.max(h); // long side = A4 height
        pages.push((imgtools::encode(&img, image::ImageFormat::Jpeg, 92)?, w * k, h * k));
    }
    let stem = first.file_stem().and_then(|s| s.to_str()).unwrap_or("Pictures");
    save_new(first, stem, "", "pdf", &images_to_pdf(&pages)?)
}
