//! Image tools. Every tool saves a new file and leaves the original alone.
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};

use crate::{flatten, load_image, save_new};
use crate::util::Res;

fn save_with_suffix(input: &Path, suffix: &str, ext: &str, bytes: &[u8]) -> Res<PathBuf> {
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
    save_new(input, stem, suffix, ext, bytes)
}

fn format_for_ext(ext: &str) -> (ImageFormat, &'static str) {
    match ext.to_lowercase().as_str() {
        "jpg" | "jpeg" => (ImageFormat::Jpeg, "jpg"),
        "webp" => (ImageFormat::WebP, "webp"),
        "bmp" => (ImageFormat::Bmp, "bmp"),
        "tiff" | "tif" => (ImageFormat::Tiff, "tiff"),
        "gif" => (ImageFormat::Gif, "gif"),
        _ => (ImageFormat::Png, "png"),
    }
}

pub fn encode(img: &DynamicImage, fmt: ImageFormat, quality: u8) -> Res<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    match fmt {
        ImageFormat::Jpeg => {
            let rgb = flatten(img);
            let mut enc = JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100));
            enc.encode_image(&rgb).map_err(|e| format!("JPEG encode failed: {e}"))?;
        }
        ImageFormat::WebP => {
            DynamicImage::ImageRgba8(img.to_rgba8())
                .write_to(&mut buf, ImageFormat::WebP)
                .map_err(|e| format!("WebP encode failed: {e}"))?;
        }
        ImageFormat::Gif | ImageFormat::Ico => {
            DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut buf, fmt).map_err(|e| format!("Encode failed: {e}"))?;
        }
        ImageFormat::Bmp if img.color().has_alpha() => {
            DynamicImage::ImageRgb8(flatten(img)).write_to(&mut buf, fmt).map_err(|e| format!("Encode failed: {e}"))?;
        }
        other => {
            img.write_to(&mut buf, other).map_err(|e| format!("Encode failed: {e}"))?;
        }
    }
    Ok(buf.into_inner())
}

// ---- 1. Crop ----------------------------------------------------------------------------------------------

pub fn crop_image(input: &Path, x: u32, y: u32, w: u32, h: u32) -> Res<PathBuf> {
    let img = load_image(input)?;
    let (iw, ih) = img.dimensions();
    if x >= iw || y >= ih || w == 0 || h == 0 {
        return Err("Crop rectangle is outside image bounds".into());
    }
    let cw = w.min(iw - x);
    let ch = h.min(ih - y);
    let cropped = img.crop_imm(x, y, cw, ch);
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let (fmt, out_ext) = format_for_ext(ext);
    let bytes = encode(&cropped, fmt, 92)?;
    save_with_suffix(input, " Cropped", out_ext, &bytes)
}

// ---- 2. Add Background ------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct BgOptions {
    /// Colours of the corners: top left, top right, bottom left, bottom right
    pub colors: [[u8; 3]; 4],
    /// Optional custom background image path
    pub bg_image: Option<PathBuf>,
    pub padding: u32,
    pub radius: u32,
    pub shadow: u32,
    /// Optional aspect ratio string: "auto", or width and height such as "16:9"
    pub ratio: String,
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    ((a as f32) * (1.0 - t) + (b as f32) * t).round().clamp(0.0, 255.0) as u8
}

fn inside_rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    if r <= 0.0 {
        return true;
    }
    let r = r.min(w * 0.5).min(h * 0.5);
    let cx = if x < r {
        r
    } else if x > w - r {
        w - r
    } else {
        return true;
    };
    let cy = if y < r {
        r
    } else if y > h - r {
        h - r
    } else {
        return true;
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

pub fn add_bg_image(input: &Path, opts: &BgOptions) -> Res<PathBuf> {
    let fg = load_image(input)?.to_rgba8();
    let (fw, fh) = fg.dimensions();
    let pad = opts.padding;
    let mut cw = fw.saturating_add(pad * 2).max(1);
    let mut ch = fh.saturating_add(pad * 2).max(1);

    let target_ratio = opts.ratio.split_once(':').and_then(|(a, b)| Some(a.parse::<f32>().ok()? / b.parse::<f32>().ok()?)).filter(|r| (0.1..=10.0).contains(r));
    if let Some(tr) = target_ratio {
        let cur = cw as f32 / ch as f32;
        if cur < tr {
            cw = (ch as f32 * tr).round() as u32;
        } else if cur > tr {
            ch = (cw as f32 / tr).round() as u32;
        }
    }

    let mut canvas = if let Some(ref bgp) = opts.bg_image {
        let bg = load_image(bgp)?;
        bg.resize_to_fill(cw, ch, FilterType::Lanczos3).to_rgba8()
    } else {
        let mut img = RgbaImage::new(cw, ch);
        // Eased, so each corner keeps its own colour and the middle melts together.
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let [a, b, c, d] = opts.colors;
        for (x, y, px) in img.enumerate_pixels_mut() {
            let (u, v) = (ease(x as f32 / cw as f32), ease(y as f32 / ch as f32));
            let mix = |i: usize| lerp(lerp(a[i], b[i], u), lerp(c[i], d[i], u), v);
            *px = Rgba([mix(0), mix(1), mix(2), 255]);
        }
        img
    };

    let ox = (cw - fw) / 2;
    let oy = (ch - fh) / 2;
    let r = opts.radius as f32;

    // Soft drop shadow layer
    if opts.shadow > 0 {
        let blur_r = (opts.shadow / 2).clamp(1, 48) as f32;
        let offset_y = (opts.shadow / 3) as i32;
        let mut shadow_mask = RgbaImage::new(cw, ch);
        for y in 0..fh {
            for x in 0..fw {
                if inside_rounded_rect(x as f32, y as f32, fw as f32, fh as f32, r) {
                    let sx = ox as i32 + x as i32;
                    let sy = oy as i32 + y as i32 + offset_y;
                    if sx >= 0 && sy >= 0 && (sx as u32) < cw && (sy as u32) < ch {
                        shadow_mask.put_pixel(sx as u32, sy as u32, Rgba([0, 0, 0, 88]));
                    }
                }
            }
        }
        let blurred = imageops::fast_blur(&shadow_mask, blur_r);
        imageops::overlay(&mut canvas, &blurred, 0, 0);
    }

    // Rounded foreground composite
    let mut rounded_fg = fg.clone();
    if opts.radius > 0 {
        for (x, y, px) in rounded_fg.enumerate_pixels_mut() {
            if !inside_rounded_rect(x as f32, y as f32, fw as f32, fh as f32, r) {
                px[3] = 0;
            }
        }
    }
    imageops::overlay(&mut canvas, &rounded_fg, ox as i64, oy as i64);

    let bytes = encode(&DynamicImage::ImageRgba8(canvas), ImageFormat::Png, 100)?;
    save_with_suffix(input, " With Background", "png", &bytes)
}

// ---- 3. Compress ------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct CompressResult {
    pub path: String,
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub saved_percent: f32,
}

/// Makes a picture smaller, by quality or to fit `target_bytes`. Never saves a bigger file.
/// Formats without a quality setting become JPG, unless the picture has transparent parts.
pub fn compress_image(input: &Path, quality: u8, target_bytes: Option<u64>) -> Res<CompressResult> {
    let before = std::fs::metadata(input).map_err(|e| format!("Could not read image: {e}"))?.len();
    let mut img = load_image(input)?;
    let clear = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] < 255);
    let (fmt, ext) = if clear { (ImageFormat::Png, "png") } else { (ImageFormat::Jpeg, "jpg") };
    let limit = target_bytes.unwrap_or(before.saturating_sub(1));
    if target_bytes.is_some_and(|t| t >= before) {
        return Err("The picture is already smaller than that".into());
    }
    let bytes = loop {
        let mut q = if target_bytes.is_some() { 92 } else { quality.clamp(20, 95) };
        let mut b = encode(&img, fmt, q)?;
        while b.len() as u64 > limit && fmt == ImageFormat::Jpeg && q > 40 {
            q = q.saturating_sub(if target_bytes.is_some() { 7 } else { 12 }).max(40);
            b = encode(&img, fmt, q)?;
        }
        if b.len() as u64 <= limit {
            break b;
        }
        if target_bytes.is_none() {
            return Err("This picture is already as small as it gets".into());
        }
        // Quality alone isn't enough: make the picture itself a bit smaller.
        let (w, h) = (img.width() * 4 / 5, img.height() * 4 / 5);
        if w.min(h) < 32 {
            return Err("That size is too small for this picture".into());
        }
        img = img.resize(w, h, FilterType::Lanczos3);
    };
    let after = bytes.len() as u64;
    let out = save_with_suffix(input, " Compressed", ext, &bytes)?;
    Ok(CompressResult { path: out.display().to_string(), before_bytes: before, after_bytes: after, saved_percent: (1000.0 * (before - after) as f32 / before as f32).round() / 10.0 })
}

// ---- 4. Metadata (pure-Rust marker/chunk reader & stripper) -----------------------------------------------

#[derive(Clone, Debug)]
pub struct MetaEntry {
    pub key: String,
    pub value: String,
}

pub fn read_metadata(input: &Path) -> Res<Vec<MetaEntry>> {
    let bytes = std::fs::read(input).map_err(|e| format!("Could not read file: {e}"))?;
    let mut out = Vec::new();
    if let Ok(img) = image::load_from_memory(&bytes) {
        let (w, h) = img.dimensions();
        out.push(MetaEntry { key: "Dimensions".into(), value: format!("{w} × {h} px") });
    }
    out.push(MetaEntry { key: "File size".into(), value: format!("{} bytes", bytes.len()) });

    // PNG chunks
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        let mut i = 8;
        while i + 8 <= bytes.len() {
            let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
            let ctype = std::str::from_utf8(&bytes[i + 4..i + 8]).unwrap_or("");
            let data_start = i + 8;
            let data_end = data_start.saturating_add(len);
            if data_end + 4 > bytes.len() {
                break;
            }
            if matches!(ctype, "tEXt" | "iTXt" | "zTXt" | "eXIf" | "pHYs") {
                let preview = if ctype == "tEXt" {
                    let s = String::from_utf8_lossy(&bytes[data_start..data_end]).replace('\0', ": ");
                    s.chars().take(120).collect()
                } else {
                    format!("{len} bytes")
                };
                out.push(MetaEntry { key: format!("PNG:{ctype}"), value: preview });
            }
            i = data_end + 4;
        }
    }

    // JPEG APP/COM segments (EXIF / XMP / IPTC / GPS / comments)
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 4 <= bytes.len() && bytes[i] == 0xFF {
            let marker = bytes[i + 1];
            if marker == 0xDA || marker == 0xD9 {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if seg_len < 2 || i + 2 + seg_len > bytes.len() {
                break;
            }
            let payload = &bytes[i + 4..i + 2 + seg_len];
            let label = match marker {
                0xE1 => {
                    if payload.starts_with(b"Exif\0\0") {
                        Some("JPEG:EXIF (may include camera & GPS)")
                    } else if payload.starts_with(b"http://ns.adobe.com/xap") {
                        Some("JPEG:XMP")
                    } else {
                        Some("JPEG:APP1")
                    }
                }
                0xE2 => Some("JPEG:ICC/APP2"),
                0xED => Some("JPEG:IPTC (Photoshop)"),
                0xFE => Some("JPEG:Comment"),
                0xE3..=0xEF => Some("JPEG:APPn"),
                _ => None,
            };
            if let Some(lbl) = label {
                let val = if marker == 0xFE {
                    String::from_utf8_lossy(payload).chars().take(120).collect()
                } else {
                    format!("{} bytes", payload.len())
                };
                out.push(MetaEntry { key: lbl.into(), value: val });
            }
            i += 2 + seg_len;
        }
    }
    Ok(out)
}

/// Strips metadata segments from PNG/JPEG (or re-encodes cleanly through DynamicImage for other formats).
pub fn strip_metadata_bytes(bytes: &[u8], ext: &str, keys: Option<&[String]>) -> Res<Vec<u8>> {
    let strip_all = keys.map(|k| k.is_empty()).unwrap_or(true);
    let should_strip = |tag: &str| strip_all || keys.map(|ks| ks.iter().any(|k| k == tag)).unwrap_or(false);

    // JPEG fast lossless strip
    if bytes.starts_with(&[0xFF, 0xD8]) && (ext == "jpg" || ext == "jpeg") {
        let mut out = Vec::with_capacity(bytes.len());
        out.extend_from_slice(&[0xFF, 0xD8]);
        let mut i = 2;
        while i + 4 <= bytes.len() && bytes[i] == 0xFF {
            let marker = bytes[i + 1];
            if marker == 0xDA || marker == 0xD9 {
                out.extend_from_slice(&bytes[i..]);
                return Ok(out);
            }
            let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if seg_len < 2 || i + 2 + seg_len > bytes.len() {
                out.extend_from_slice(&bytes[i..]);
                return Ok(out);
            }
            let payload = &bytes[i + 4..i + 2 + seg_len];
            let tag = match marker {
                0xE1 if payload.starts_with(b"Exif\0\0") => Some("JPEG:EXIF (may include camera & GPS)"),
                0xE1 if payload.starts_with(b"http://ns.adobe.com/xap") => Some("JPEG:XMP"),
                0xE1 => Some("JPEG:APP1"),
                0xE2 => Some("JPEG:ICC/APP2"),
                0xED => Some("JPEG:IPTC (Photoshop)"),
                0xFE => Some("JPEG:Comment"),
                0xE3..=0xEF => Some("JPEG:APPn"),
                _ => None,
            };
            if let Some(t) = tag {
                if should_strip(t) {
                    i += 2 + seg_len;
                    continue;
                }
            }
            out.extend_from_slice(&bytes[i..i + 2 + seg_len]);
            i += 2 + seg_len;
        }
        out.extend_from_slice(&bytes[i..]);
        return Ok(out);
    }

    // PNG chunk strip
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        let mut out = Vec::with_capacity(bytes.len());
        out.extend_from_slice(&bytes[..8]);
        let mut i = 8;
        while i + 8 <= bytes.len() {
            let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
            let ctype = std::str::from_utf8(&bytes[i + 4..i + 8]).unwrap_or("");
            let end = i + 8 + len + 4;
            if end > bytes.len() {
                break;
            }
            let is_meta = matches!(ctype, "tEXt" | "iTXt" | "zTXt" | "eXIf" | "tIME");
            let key = format!("PNG:{ctype}");
            if !(is_meta && should_strip(&key)) {
                out.extend_from_slice(&bytes[i..end]);
            }
            i = end;
        }
        return Ok(out);
    }

    // Fallback: decode & re-encode clean pixels (drops all embedded metadata/thumbnails)
    let img = image::load_from_memory(bytes).map_err(|e| format!("Could not decode image: {e}"))?;
    let (fmt, _) = format_for_ext(ext);
    encode(&img, fmt, 92)
}

pub fn strip_metadata(input: &Path, keys: Option<Vec<String>>) -> Res<PathBuf> {
    let bytes = std::fs::read(input).map_err(|e| format!("Could not read file: {e}"))?;
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase();
    let clean = strip_metadata_bytes(&bytes, &ext, keys.as_deref())?;
    let (_, out_ext) = format_for_ext(&ext);
    save_with_suffix(input, " Clean", out_ext, &clean)
}

// ---- 5. Redact (permanently destroys pixels + strips all metadata & thumbnails) --------------------------

#[derive(Clone, Debug)]
pub struct RedactRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// "solid", "pixelate", or "blur"
    pub mode: String,
}

pub fn redact_image(input: &Path, rects: &[RedactRect]) -> Res<PathBuf> {
    if rects.is_empty() {
        return Err("No redaction regions provided".into());
    }
    let mut img = load_image(input)?.to_rgba8();
    let (iw, ih) = img.dimensions();

    for r in rects {
        let x0 = r.x.min(iw);
        let y0 = r.y.min(ih);
        let x1 = r.x.saturating_add(r.w).min(iw);
        let y1 = r.y.saturating_add(r.h).min(ih);
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let rw = x1 - x0;
        let rh = y1 - y0;
        match r.mode.as_str() {
            "pixelate" => {
                let block = (rw.min(rh) / 4).clamp(16, 96);
                let mut by = y0;
                while by < y1 {
                    let bh = block.min(y1 - by);
                    let mut bx = x0;
                    while bx < x1 {
                        let bw = block.min(x1 - bx);
                        let (mut sr, mut sg, mut sb, mut sa, mut cnt) = (0u64, 0u64, 0u64, 0u64, 0u64);
                        for yy in by..by + bh {
                            for xx in bx..bx + bw {
                                let p = img.get_pixel(xx, yy);
                                sr += p[0] as u64;
                                sg += p[1] as u64;
                                sb += p[2] as u64;
                                sa += p[3] as u64;
                                cnt += 1;
                            }
                        }
                        let avg = Rgba([(sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8, (sa / cnt) as u8]);
                        for yy in by..by + bh {
                            for xx in bx..bx + bw {
                                img.put_pixel(xx, yy, avg);
                            }
                        }
                        bx += block;
                    }
                    by += block;
                }
            }
            "blur" => {
                let sub = imageops::crop_imm(&img, x0, y0, rw, rh).to_image();
                let blurred = imageops::fast_blur(&sub, (rw.min(rh) as f32 / 4.0).max(16.0));
                imageops::replace(&mut img, &blurred, x0 as i64, y0 as i64);
            }
            _ => {
                // "solid" (recommended for sensitive text): permanently overwrite with opaque black.
                let solid = Rgba([0, 0, 0, 255]);
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        img.put_pixel(xx, yy, solid);
                    }
                }
            }
        }
    }

    // Re-encoding fresh pixels guarantees embedded EXIF thumbnails and metadata are completely wiped.
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let (fmt, out_ext) = format_for_ext(ext);
    let bytes = encode(&DynamicImage::ImageRgba8(img), fmt, 92)?;
    save_with_suffix(input, " Redacted", out_ext, &bytes)
}

// ---- 6. Edit (rotate, flip, resize, brightness, contrast, saturation) -------------------------------------

#[derive(Clone, Debug)]
pub struct EditOptions {
    pub rotate_deg: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub resize_w: Option<u32>,
    pub resize_h: Option<u32>,
    /// -100..=100
    pub brightness: i32,
    /// -100..=100
    pub contrast: f32,
    /// -100..=100 (0 = unchanged)
    pub saturation: f32,
}

pub fn edit_image(input: &Path, opts: &EditOptions) -> Res<PathBuf> {
    let mut img = load_image(input)?;
    match opts.rotate_deg.rem_euclid(360) {
        90 => img = img.rotate90(),
        180 => img = img.rotate180(),
        270 => img = img.rotate270(),
        _ => {}
    }
    if opts.flip_h {
        img = img.fliph();
    }
    if opts.flip_v {
        img = img.flipv();
    }
    // With only one side given, the other follows in proportion.
    let (w0, h0) = (img.width() as f64, img.height() as f64);
    let size = match (opts.resize_w.filter(|v| *v > 0), opts.resize_h.filter(|v| *v > 0)) {
        (Some(w), Some(h)) => Some((w, h)),
        (Some(w), None) => Some((w, (h0 * w as f64 / w0).round().max(1.0) as u32)),
        (None, Some(h)) => Some(((w0 * h as f64 / h0).round().max(1.0) as u32, h)),
        _ => None,
    };
    if let Some((w, h)) = size {
        if w as u64 * h as u64 > 150_000_000 {
            return Err("That size is too large".into());
        }
        img = img.resize_exact(w, h, FilterType::Lanczos3);
    }
    if opts.brightness != 0 {
        img = img.brighten(opts.brightness.clamp(-100, 100));
    }
    if opts.contrast.abs() > 0.01 {
        img = img.adjust_contrast(opts.contrast.clamp(-100.0, 100.0));
    }
    if opts.saturation.abs() > 0.01 {
        let factor = (1.0 + opts.saturation / 100.0).clamp(0.0, 3.0);
        let mut rgba = img.to_rgba8();
        for p in rgba.pixels_mut() {
            let l = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
            p[0] = (l + (p[0] as f32 - l) * factor).round().clamp(0.0, 255.0) as u8;
            p[1] = (l + (p[1] as f32 - l) * factor).round().clamp(0.0, 255.0) as u8;
            p[2] = (l + (p[2] as f32 - l) * factor).round().clamp(0.0, 255.0) as u8;
        }
        img = DynamicImage::ImageRgba8(rgba);
    }

    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let (fmt, out_ext) = format_for_ext(ext);
    let bytes = encode(&img, fmt, 92)?;
    save_with_suffix(input, " Edited", out_ext, &bytes)
}

// ---- 7. Annotate (saves canvas PNG output beside original) ------------------------------------------------

pub fn save_annotated(input: &Path, png_bytes: &[u8]) -> Res<PathBuf> {
    if !png_bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err("Annotated output must be valid PNG bytes".into());
    }
    save_with_suffix(input, " Annotated", "png", png_bytes)
}

// ---- 8. Remove a plain background -------------------------------------------------------------------------

/// Clears the background by spreading in from the edges over similar colours.
/// Works for plain or softly shaded backgrounds, not for busy scenes.
pub fn remove_background(input: &Path, tolerance: u8) -> Res<PathBuf> {
    let mut img = load_image(input)?.to_rgba8();
    let (w, h) = img.dimensions();
    let (wu, hu) = (w as usize, h as usize);
    let tol = tolerance.clamp(2, 120) as i32;
    let src: Vec<[i32; 3]> = img.pixels().map(|p| [p[0] as i32, p[1] as i32, p[2] as i32]).collect();
    let dist = |a: [i32; 3], b: [i32; 3]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs());
    // The usual border colour, so a subject touching the edge isn't eaten.
    let border: Vec<usize> = (0..wu).flat_map(|x| [x, (hu - 1) * wu + x]).chain((0..hu).flat_map(|y| [y * wu, y * wu + wu - 1])).collect();
    let mid = |c: usize| {
        let mut v: Vec<i32> = border.iter().map(|&i| src[i][c]).collect();
        v.sort_unstable();
        v[v.len() / 2]
    };
    let base = [mid(0), mid(1), mid(2)];
    let mut gone = vec![false; wu * hu];
    let mut stack: Vec<usize> = Vec::new();
    for &i in &border {
        if !gone[i] && dist(src[i], base) <= tol * 2 {
            gone[i] = true;
            stack.push(i);
        }
    }
    let mut cleared = stack.len();
    while let Some(i) = stack.pop() {
        let (x, y) = (i % wu, i / wu);
        for j in [(x > 0).then(|| i - 1), (x + 1 < wu).then(|| i + 1), (y > 0).then(|| i - wu), (y + 1 < hu).then(|| i + wu)].into_iter().flatten() {
            // Close to its neighbour (shading) and not far from the border colour.
            if !gone[j] && dist(src[j], src[i]) <= tol / 2 + 1 && dist(src[j], base) <= tol * 2 {
                gone[j] = true;
                cleared += 1;
                stack.push(j);
            }
        }
    }
    if cleared < wu * hu / 100 || cleared > wu * hu * 99 / 100 {
        return Err("No plain background found. Try a different strength.".into());
    }
    // Soften the outline by how many neighbours were cleared.
    for y in 0..hu {
        for x in 0..wu {
            let i = y * wu + x;
            let px = img.get_pixel_mut(x as u32, y as u32);
            if gone[i] {
                px[3] = 0;
                continue;
            }
            let mut n = 0;
            for yy in y.saturating_sub(1)..=(y + 1).min(hu - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(wu - 1) {
                    n += gone[yy * wu + xx] as u32;
                }
            }
            px[3] = (px[3] as u32 * (9 - n.min(6)) / 9) as u8;
        }
    }
    save_with_suffix(input, " No background", "png", &encode(&img.into(), ImageFormat::Png, 100)?)
}

// ---- 9. Collage -------------------------------------------------------------------------------------------

/// Arranges pictures in even rows on a coloured sheet.
pub fn collage(inputs: &[PathBuf], columns: u32, gap: u32, color: [u8; 3]) -> Res<PathBuf> {
    if !(2..=30).contains(&inputs.len()) {
        return Err("Pick between 2 and 30 pictures".into());
    }
    let n = inputs.len() as u32;
    let cols = if columns == 0 { (n as f64).sqrt().ceil() as u32 } else { columns.min(n) };
    let rows = n.div_ceil(cols);
    let cell = (3600 / cols).min(1200);
    let gap = gap.min(200);
    let (w, h) = (cols * cell + (cols + 1) * gap, rows * cell + (rows + 1) * gap);
    let mut sheet = RgbaImage::from_pixel(w, h, Rgba([color[0], color[1], color[2], 255]));
    for (i, p) in inputs.iter().enumerate() {
        let (r, c) = (i as u32 / cols, i as u32 % cols);
        // A last row that isn't full stretches to the edge.
        let in_row = if r + 1 == rows { n - r * cols } else { cols };
        let cw = (w - gap * (in_row + 1)) / in_row;
        let tile = load_image(p)?.resize_to_fill(cw, cell, FilterType::Triangle).to_rgba8();
        imageops::overlay(&mut sheet, &tile, (gap + c * (cw + gap)) as i64, (gap + r * (cell + gap)) as i64);
    }
    save_new(&inputs[0], "Collage", "", "jpg", &encode(&sheet.into(), ImageFormat::Jpeg, 92)?)
}

// ---- 10. QR codes and text --------------------------------------------------------------------------------

/// Text of every QR code in the picture.
pub fn read_qr(input: &Path) -> Res<Vec<String>> {
    let img = load_image(input)?;
    let mut found = Vec::new();
    // Big photos are easier to read when shrunk, tiny codes at full size.
    for side in [1200u32, 2400, 700] {
        let g = if img.width().max(img.height()) > side { img.resize(side, side, FilterType::Triangle) } else { img.clone() }.to_luma8();
        let mut p = rqrr::PreparedImage::prepare_from_greyscale(g.width() as usize, g.height() as usize, |x, y| g.get_pixel(x as u32, y as u32)[0]);
        for grid in p.detect_grids() {
            if let Ok((_, t)) = grid.decode() {
                if !found.contains(&t) {
                    found.push(t);
                }
            }
        }
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Err("No QR code found in this picture".into())
}

/// Text recognised in the picture, line by line.
pub fn read_text(input: &Path) -> Res<String> {
    let t: Vec<String> = crate::oscodec::ocr(&load_image(input)?)?.into_iter().map(|l| l.into_iter().map(|w| w.text).collect::<Vec<_>>().join(" ")).collect();
    if t.is_empty() { Err("No text found in this picture".into()) } else { Ok(t.join("\n")) }
}
