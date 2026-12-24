//! Pure-Rust local Image Tools (zero shell, zero network, permissive deps only).
//! Every tool writes a brand-new file beside the original via `reserve_output` and never overwrites.
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};

use crate::reserve_output;
use crate::util::Res;

fn save_with_suffix(input: &Path, suffix: &str, ext: &str, bytes: &[u8]) -> Res<PathBuf> {
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
    let out = reserve_output(input, stem, suffix, ext)?;
    std::fs::write(&out, bytes).map_err(|e| {
        let _ = std::fs::remove_file(&out);
        format!("Could not write output: {e}")
    })?;
    Ok(out)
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

fn encode_img(img: &DynamicImage, fmt: ImageFormat, quality: u8) -> Res<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    match fmt {
        ImageFormat::Jpeg => {
            let rgb = img.to_rgb8();
            let mut enc = JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100));
            enc.encode_image(&rgb).map_err(|e| format!("JPEG encode failed: {e}"))?;
        }
        ImageFormat::WebP => {
            DynamicImage::ImageRgba8(img.to_rgba8())
                .write_to(&mut buf, ImageFormat::WebP)
                .map_err(|e| format!("WebP encode failed: {e}"))?;
        }
        other => {
            img.write_to(&mut buf, other).map_err(|e| format!("Encode failed: {e}"))?;
        }
    }
    Ok(buf.into_inner())
}

// ---- 1. Crop ----------------------------------------------------------------------------------------------

pub fn crop_image(input: &Path, x: u32, y: u32, w: u32, h: u32) -> Res<PathBuf> {
    let img = image::open(input).map_err(|e| format!("Could not open image: {e}"))?;
    let (iw, ih) = img.dimensions();
    if x >= iw || y >= ih || w == 0 || h == 0 {
        return Err("Crop rectangle is outside image bounds".into());
    }
    let cw = w.min(iw - x);
    let ch = h.min(ih - y);
    let cropped = img.crop_imm(x, y, cw, ch);
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let (fmt, out_ext) = format_for_ext(ext);
    let bytes = encode_img(&cropped, fmt, 92)?;
    save_with_suffix(input, " Cropped", out_ext, &bytes)
}

// ---- 2. Add Background ------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct BgOptions {
    /// Start hex color `#RRGGBB`
    pub color_a: [u8; 3],
    /// End hex color `#RRGGBB` (same as `color_a` for solid background)
    pub color_b: [u8; 3],
    /// Optional custom background image path
    pub bg_image: Option<PathBuf>,
    pub padding: u32,
    pub radius: u32,
    pub shadow: u32,
    /// Optional aspect ratio string: "auto", "1:1", "16:9", "4:5"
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
    let fg = image::open(input).map_err(|e| format!("Could not open image: {e}"))?.to_rgba8();
    let (fw, fh) = fg.dimensions();
    let pad = opts.padding;
    let mut cw = fw.saturating_add(pad * 2).max(1);
    let mut ch = fh.saturating_add(pad * 2).max(1);

    let target_ratio = match opts.ratio.as_str() {
        "1:1" => Some(1.0f32),
        "16:9" => Some(16.0 / 9.0),
        "4:5" => Some(4.0 / 5.0),
        _ => None,
    };
    if let Some(tr) = target_ratio {
        let cur = cw as f32 / ch as f32;
        if cur < tr {
            cw = (ch as f32 * tr).round() as u32;
        } else if cur > tr {
            ch = (cw as f32 / tr).round() as u32;
        }
    }

    let mut canvas = if let Some(ref bgp) = opts.bg_image {
        let bg = image::open(bgp).map_err(|e| format!("Could not open background image: {e}"))?;
        bg.resize_to_fill(cw, ch, FilterType::Lanczos3).to_rgba8()
    } else {
        let mut img = RgbaImage::new(cw, ch);
        let denom = ((cw + ch).max(2) - 2) as f32;
        for (x, y, px) in img.enumerate_pixels_mut() {
            let t = (x + y) as f32 / denom;
            *px = Rgba([
                lerp(opts.color_a[0], opts.color_b[0], t),
                lerp(opts.color_a[1], opts.color_b[1], t),
                lerp(opts.color_a[2], opts.color_b[2], t),
                255,
            ]);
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
        let blurred = imageops::blur(&shadow_mask, blur_r);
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

    let bytes = encode_img(&DynamicImage::ImageRgba8(canvas), ImageFormat::Png, 100)?;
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

/// Compresses an image by quality or target byte budget. Never saves a file larger than the original.
pub fn compress_image(input: &Path, quality: u8, target_bytes: Option<u64>) -> Res<CompressResult> {
    let orig_bytes = std::fs::read(input).map_err(|e| format!("Could not read image: {e}"))?;
    let before = orig_bytes.len() as u64;
    let img = image::load_from_memory(&orig_bytes).map_err(|e| format!("Could not decode image: {e}"))?;
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("jpg").to_lowercase();
    let (fmt, out_ext) = match ext.as_str() {
        "png" => (ImageFormat::Png, "png"),
        "webp" => (ImageFormat::WebP, "webp"),
        _ => (ImageFormat::Jpeg, "jpg"),
    };

    let mut chosen: Option<Vec<u8>> = None;
    if let (Some(limit), ImageFormat::Jpeg) = (target_bytes, fmt) {
        let mut lo = 15u8;
        let mut hi = 95u8;
        while lo <= hi {
            let mid = (lo + hi) / 2;
            let cand = encode_img(&img, fmt, mid)?;
            if cand.len() as u64 <= limit {
                chosen = Some(cand);
                lo = mid.saturating_add(1);
                if mid == 95 {
                    break;
                }
            } else if mid == 15 {
                break;
            } else {
                hi = mid - 1;
            }
        }
        if chosen.is_none() {
            chosen = Some(encode_img(&img, fmt, 15)?);
        }
    } else {
        chosen = Some(encode_img(&img, fmt, quality)?);
    }

    let bytes = chosen.unwrap();
    let after = bytes.len() as u64;
    if after >= before {
        return Err(format!(
            "Already compact: compressed output ({after} bytes) would not be smaller than the original ({before} bytes). No file was saved."
        ));
    }
    let out = save_with_suffix(input, " Compressed", out_ext, &bytes)?;
    let saved_pct = ((before - after) as f32 / before.max(1) as f32) * 100.0;
    Ok(CompressResult {
        path: out.display().to_string(),
        before_bytes: before,
        after_bytes: after,
        saved_percent: (saved_pct * 10.0).round() / 10.0,
    })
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
    encode_img(&img, fmt, 92)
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
    let mut img = image::open(input).map_err(|e| format!("Could not open image: {e}"))?.to_rgba8();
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
                let block = 14u32;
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
                let blurred = imageops::blur(&sub, 12.0);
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
    let bytes = encode_img(&DynamicImage::ImageRgba8(img), fmt, 92)?;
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
    let mut img = image::open(input).map_err(|e| format!("Could not open image: {e}"))?;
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
    if let (Some(w), Some(h)) = (opts.resize_w, opts.resize_h) {
        if w > 0 && h > 0 {
            img = img.resize_exact(w, h, FilterType::Lanczos3);
        }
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
    let bytes = encode_img(&img, fmt, 92)?;
    save_with_suffix(input, " Edited", out_ext, &bytes)
}

// ---- 7. Annotate (saves canvas PNG output beside original) ------------------------------------------------

pub fn save_annotated(input: &Path, png_bytes: &[u8]) -> Res<PathBuf> {
    if !png_bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err("Annotated output must be valid PNG bytes".into());
    }
    save_with_suffix(input, " Annotated", "png", png_bytes)
}
