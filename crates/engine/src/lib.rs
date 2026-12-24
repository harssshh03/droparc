//! Fluxo conversion engine. Every conversion is local and in-process: no shell,
//! no external processes, never overwrites an existing file.
use std::fs::{self, OpenOptions};
use std::io::{Cursor, ErrorKind};
use std::path::{Path, PathBuf};

use image::{imageops::FilterType, DynamicImage, ImageFormat};

mod archive;
mod doc;
pub mod engines;
mod fonts;
pub mod imgtools;
pub mod pdftools;
pub mod svg;
pub mod pdfvector;
pub mod oscodec;
mod pdfin;
mod pdfout;
mod read;
mod sheet;
mod util;

/// One output file produced by a conversion. `suffix` is added to the file name when a
/// conversion yields several files (one per PDF page, one per worksheet, ...).
pub(crate) struct Out {
    pub suffix: String,
    pub bytes: Vec<u8>,
}

impl Out {
    pub(crate) fn one(bytes: Vec<u8>) -> Vec<Out> {
        vec![Out { suffix: String::new(), bytes }]
    }
}

#[derive(Clone, Debug)]
pub struct RegistryEntry {
    pub id: &'static str,
    pub label: &'static str,
    pub inputs: &'static [&'static str],
    pub outputs: &'static [&'static str],
    pub engine: &'static str,
    pub lossy: bool,
    pub note: &'static str,
    pub requires_external: Option<&'static str>,
}

/// Single source of truth: wheel slices, Settings, docs, and web registry all read this list.
const REGISTRY: &[RegistryEntry] = &[
    RegistryEntry {
        id: "image",
        label: "Images",
        inputs: &["png", "jpg", "webp", "bmp", "tiff", "gif", "ico"],
        outputs: &["PNG", "JPG", "WEBP", "BMP", "TIFF", "GIF", "ICO", "PDF", "DOCX"],
        engine: "image",
        lossy: true,
        note: "JPG/GIF/ICO can be lossy; transparency flattens onto white for JPG/PDF. HEIC/AVIF/SVG require OS codecs or future permissive decoder.",
        requires_external: None,
    },
    RegistryEntry {
        id: "pdf",
        label: "PDF",
        inputs: &["pdf"],
        outputs: &["TXT", "MD", "DOCX", "EPUB", "PNG", "JPG"],
        engine: "pdf",
        lossy: true,
        note: "Text extraction drops complex page layout; scanned PDFs embed rendered page images for DOCX/EPUB. Renders at 144 DPI by default (configurable up to 300 DPI).",
        requires_external: None,
    },
    RegistryEntry {
        id: "doc",
        label: "Documents",
        inputs: &["docx", "rtf", "md", "txt", "html", "epub"],
        outputs: &["PDF", "DOCX", "TXT", "MD", "HTML", "EPUB", "PNG", "JPG"],
        engine: "doc",
        lossy: true,
        note: "Round-trips use a clean shared document model and may simplify advanced styling. PAGES/RTFD require external engine support.",
        requires_external: None,
    },
    RegistryEntry {
        id: "sheet",
        label: "Spreadsheets",
        inputs: &["xlsx", "xlsm", "xls", "ods", "csv", "tsv"],
        outputs: &["PDF", "XLSX", "ODS", "CSV", "TSV"],
        engine: "sheet",
        lossy: false,
        note: "XLS is input-only. CSV/TSV export produces one file per worksheet.",
        requires_external: None,
    },
    RegistryEntry {
        id: "subtitle_srt",
        label: "Subtitles (SRT)",
        inputs: &["srt"],
        outputs: &["VTT", "TXT"],
        engine: "subtitle",
        lossy: false,
        note: "TXT export drops timestamps.",
        requires_external: None,
    },
    RegistryEntry {
        id: "subtitle_vtt",
        label: "Subtitles (VTT)",
        inputs: &["vtt"],
        outputs: &["SRT", "TXT"],
        engine: "subtitle",
        lossy: false,
        note: "TXT export drops timestamps.",
        requires_external: None,
    },
    RegistryEntry {
        id: "image_oscodec",
        label: "Images (HEIC / AVIF)",
        inputs: &["heic", "avif"],
        outputs: &["PNG", "JPG", "WEBP", "PDF", "DOCX"],
        engine: "oscodec",
        lossy: true,
        note: "Uses macOS ImageIO/sips or Windows WIC (install Microsoft HEIF / AV1 extensions if missing).",
        requires_external: Some("os-codec"),
    },
    RegistryEntry {
        id: "image_svg",
        label: "Vector (SVG)",
        inputs: &["svg"],
        outputs: &["PNG", "JPG", "WEBP", "PDF"],
        engine: "svg",
        lossy: false,
        note: "Requires building with optional permissive feature `svg-resvg` (resvg, MPL-2.0).",
        requires_external: Some("feature:svg-resvg"),
    },
    RegistryEntry {
        id: "slides_office",
        label: "Slides (PPT / PPTX)",
        inputs: &["ppt", "pptx"],
        outputs: &["PDF", "PNG", "JPG"],
        engine: "libreoffice",
        lossy: false,
        note: "Uses user-installed LibreOffice (MPL-2.0, never bundled). Hidden automatically when LibreOffice is absent.",
        requires_external: Some("libreoffice"),
    },
    RegistryEntry {
        id: "doc_apple",
        label: "Apple / Rich Docs (PAGES / RTFD)",
        inputs: &["pages", "rtfd"],
        outputs: &["PDF", "DOCX", "PNG", "JPG"],
        engine: "libreoffice",
        lossy: true,
        note: "Uses user-installed LibreOffice (MPL-2.0, never bundled). Hidden automatically when LibreOffice is absent.",
        requires_external: Some("libreoffice"),
    },
    RegistryEntry {
        id: "archive",
        label: "Archives",
        inputs: &["zip", "tar", "gz"],
        outputs: &["ZIP", "TAR", "GZ"],
        engine: "archive",
        lossy: false,
        note: "Blocks path traversal (absolute paths, drive letters, ..) and caps uncompressed size at 1 GiB.",
        requires_external: None,
    },
];

pub fn registry_info() -> &'static [RegistryEntry] {
    REGISTRY
}

fn canon(ext: &str) -> String {
    match ext.to_lowercase().as_str() {
        "jpeg" => "jpg".into(),
        "tif" => "tiff".into(),
        "markdown" | "mdown" | "mkd" => "md".into(),
        "htm" | "xhtml" => "html".into(),
        "text" => "txt".into(),
        "tgz" => "gz".into(),
        other => other.into(),
    }
}

fn ext_of(p: &Path) -> String {
    canon(p.extension().and_then(|e| e.to_str()).unwrap_or(""))
}

fn entry_for(ext: &str) -> Option<&'static RegistryEntry> {
    REGISTRY.iter().find(|e| e.inputs.contains(&ext))
}

/// Output formats available for this file (empty when unsupported).
pub fn targets(path: &Path) -> Vec<String> {
    let ext = ext_of(path);
    let Some(e) = entry_for(&ext) else { return Vec::new() };
    match e.requires_external {
        Some("os-codec") => {
            if (ext == "heic" && !oscodec::heic_available()) || (ext == "avif" && !oscodec::avif_available()) {
                return Vec::new();
            }
        }
        Some("feature:svg-resvg") => {
            if !svg::available() {
                return Vec::new();
            }
        }
        Some("libreoffice") => {
            if !engines::detect_engines().iter().any(|x| x.id == "libreoffice" && x.installed) {
                return Vec::new();
            }
        }
        _ => {}
    }
    e.outputs.iter().filter(|o| o.to_lowercase() != ext).map(|o| o.to_string()).collect()
}

/// Shared target intersection for multi-file / mixed selections.
/// Never returns a format that would fail on any selected file.
pub fn shared_targets(paths: &[PathBuf]) -> Vec<String> {
    let mut iter = paths.iter();
    let Some(first) = iter.next() else { return Vec::new() };
    let mut common = targets(first);
    for p in iter {
        let t = targets(p);
        common.retain(|x| t.iter().any(|y| y == x));
        if common.is_empty() {
            break;
        }
    }
    common
}

/// True when the extension is a supported raster image (unlocks the Image Tools wheel).
pub fn is_image_path(path: &Path) -> bool {
    matches!(ext_of(path).as_str(), "png" | "jpg" | "webp" | "bmp" | "tiff" | "gif" | "ico")
}

/// True when a conversion target is known to be lossy (surfaces an honest badge in the UI).
pub fn is_lossy_conversion(input: &Path, target: &str) -> bool {
    let t = target.to_lowercase();
    let ext = ext_of(input);
    matches!(t.as_str(), "jpg" | "gif" | "ico")
        || (matches!(ext.as_str(), "docx" | "rtf" | "html" | "epub") && matches!(t.as_str(), "txt" | "md"))
        || (ext == "pdf" && matches!(t.as_str(), "txt" | "md" | "docx" | "epub"))
        || (matches!(ext.as_str(), "srt" | "vtt") && t == "txt")
}

/// Convert `input` to `target` next to the original. Returns the (first) new path.
/// Convert `input` to `target` next to the original. Returns the (first) new path.
pub fn convert(input: &Path, target: &str) -> Result<PathBuf, String> {
    convert_all(input, target).map(|v| v[0].clone())
}

/// Convert `input` to `target` beside the original and return **all** created output paths (for Undo).
pub fn convert_all(input: &Path, target: &str) -> Result<Vec<PathBuf>, String> {
    if !input.is_file() {
        return Err(format!("Not a file: {}", input.display()));
    }
    let ext = ext_of(input);
    let t = target.to_lowercase();
    if !targets(input).iter().any(|x| x.to_lowercase() == t) {
        return Err(format!("Converting .{ext} to {target} isn't supported yet"));
    }
    let engine = entry_for(&ext).map(|e| e.engine).unwrap_or("");
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
    let title = stem.to_string();
    // Do all the work first so a failure never leaves an empty file behind.
    let outs: Vec<Out> = match engine {
        "image" => Out::one(convert_image(input, &t, &title)?),
        "subtitle" => Out::one(convert_subtitle(input, &ext, &t)?.into_bytes()),
        "doc" => {
            let d = read_doc(input, &ext, &title)?;
            if t == "png" || t == "jpg" {
                let pdf = pdfout::doc_to_pdf(&d, &pdfout::Opts { landscape: false, title: title.clone() })?;
                pdfin::pages_to_images_at_scale(pdf, &t, 2.0)?
            } else {
                Out::one(write_doc(&d, &t, &title)?)
            }
        }
        "pdf" => pdfin::convert(input, &t, &title)?,
        "sheet" => {
            if (ext == "csv" && t == "tsv") || (ext == "tsv" && t == "csv") {
                Out::one(convert_table(input, &ext)?)
            } else {
                sheet_convert(input, &ext, &t, &title)?
            }
        }
        "oscodec" => {
            let png_bytes = oscodec::convert_via_os(input, "png")?;
            let img = image::load_from_memory(&png_bytes).map_err(|e| format!("Decoded image invalid: {e}"))?;
            match t.as_str() {
                "png" => Out::one(png_bytes),
                "pdf" => Out::one(image_to_pdf(&img)?),
                "docx" => Out::one(image_to_docx(&img, &title)?),
                "jpg" => {
                    let mut buf = Cursor::new(Vec::new());
                    DynamicImage::ImageRgb8(img.to_rgb8()).write_to(&mut buf, ImageFormat::Jpeg).map_err(|e| e.to_string())?;
                    Out::one(buf.into_inner())
                }
                "webp" => {
                    let mut buf = Cursor::new(Vec::new());
                    DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut buf, ImageFormat::WebP).map_err(|e| e.to_string())?;
                    Out::one(buf.into_inner())
                }
                _ => return Err(format!("Unsupported target {t} for .{ext}")),
            }
        }
        "svg" => {
            let png_bytes = svg::svg_to_png(input, 2.0)?;
            let img = image::load_from_memory(&png_bytes).map_err(|e| e.to_string())?;
            match t.as_str() {
                "png" => Out::one(png_bytes),
                "pdf" => Out::one(image_to_pdf(&img)?),
                "jpg" => {
                    let mut buf = Cursor::new(Vec::new());
                    DynamicImage::ImageRgb8(img.to_rgb8()).write_to(&mut buf, ImageFormat::Jpeg).map_err(|e| e.to_string())?;
                    Out::one(buf.into_inner())
                }
                "webp" => {
                    let mut buf = Cursor::new(Vec::new());
                    DynamicImage::ImageRgba8(img.to_rgba8()).write_to(&mut buf, ImageFormat::WebP).map_err(|e| e.to_string())?;
                    Out::one(buf.into_inner())
                }
                _ => return Err(format!("Unsupported target {t} for SVG")),
            }
        }
        "libreoffice" => {
            let tmp_dir = std::env::temp_dir().join("sling_lo_out");
            let _ = fs::create_dir_all(&tmp_dir);
            if t == "png" || t == "jpg" {
                let pdf_path = engines::run_libreoffice_convert(input, "pdf", &tmp_dir)?;
                let pdf_bytes = fs::read(&pdf_path).map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&pdf_path);
                pdfin::pages_to_images_at_scale(pdf_bytes, &t, 2.0)?
            } else {
                let out_path = engines::run_libreoffice_convert(input, &t, &tmp_dir)?;
                let bytes = fs::read(&out_path).map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&out_path);
                Out::one(bytes)
            }
        }
        "archive" => Out::one(archive::convert(input, &ext, &t)?),
        _ => return Err("No engine available".into()),
    };
    if outs.is_empty() {
        return Err("Nothing to write".into());
    }
    let out_ext = if engine == "archive" && t == "gz" { "tar.gz".to_string() } else { t.clone() };
    let base_stem = if matches!(ext.as_str(), "gz") { stem.strip_suffix(".tar").unwrap_or(stem) } else { stem };
    let mut first: Option<PathBuf> = None;
    let mut written: Vec<PathBuf> = Vec::new();
    for o in &outs {
        let out = reserve_output(input, base_stem, &o.suffix, &out_ext)?;
        if let Err(e) = fs::write(&out, &o.bytes) {
            let _ = fs::remove_file(&out);
            for w in &written {
                let _ = fs::remove_file(w);
            }
            return Err(format!("Could not write output: {e}"));
        }
        written.push(out.clone());
        first.get_or_insert(out);
    }
    let _ = first;
    Ok(written)
}

fn read_doc(input: &Path, ext: &str, title: &str) -> Result<doc::Doc, String> {
    let d = match ext {
        "txt" => read::read_txt(&read::read_file_text(input)?, title),
        "md" => read::read_md(&read::read_file_text(input)?, title, input.parent()),
        "html" => {
            let dir = input.parent().map(|p| p.to_path_buf());
            let mut res = move |src: &str| -> Option<Vec<u8>> {
                if let Some(rest) = src.strip_prefix("data:") {
                    let b64 = rest.split_once("base64,")?.1;
                    return util::b64_decode(b64);
                }
                // Local images only, and never outside the HTML file's folder.
                let p = util::safe_local_path(dir.as_ref()?, src)?;
                read::usable_image(fs::read(p).ok()?)
            };
            read::read_html(&read::read_file_text(input)?, title, &mut res)
        }
        "rtf" => read::read_rtf(&util::read_bytes(input)?, title)?,
        "docx" => read::read_docx(util::read_bytes(input)?, title)?,
        "epub" => read::read_epub(util::read_bytes(input)?, title)?,
        _ => return Err(format!("Cannot read .{ext} documents")),
    };
    if d.is_empty() {
        return Err("No readable content found in this file".into());
    }
    Ok(d)
}

pub(crate) fn write_doc(d: &doc::Doc, t: &str, title: &str) -> Result<Vec<u8>, String> {
    Ok(match t {
        "pdf" => pdfout::doc_to_pdf(d, &pdfout::Opts { landscape: false, title: title.to_string() })?,
        "docx" => d.to_docx()?,
        "txt" => d.to_txt().into_bytes(),
        "md" => d.to_md().into_bytes(),
        "html" => d.to_html(title).into_bytes(),
        "epub" => d.to_epub(title)?,
        _ => return Err(format!("Cannot write {}", t.to_uppercase())),
    })
}

fn sheet_convert(input: &Path, ext: &str, t: &str, title: &str) -> Result<Vec<Out>, String> {
    let sheets = sheet::read_sheets(input, ext)?;
    Ok(match t {
        "xlsx" => Out::one(sheet::to_xlsx(&sheets)?),
        "ods" => Out::one(sheet::to_ods(&sheets)?),
        "pdf" => Out::one(sheet::to_pdf(&sheets, title)?),
        "csv" | "tsv" => {
            let delim = if t == "csv" { b',' } else { b'\t' };
            let many = sheets.len() > 1;
            let mut v = Vec::new();
            for sh in &sheets {
                v.push(Out { suffix: if many { format!(" - {}", safe_name(&sh.name)) } else { String::new() }, bytes: sheet::to_delimited(sh, delim, true)? });
            }
            v
        }
        _ => return Err("Unsupported spreadsheet format".into()),
    })
}

fn safe_name(s: &str) -> String {
    let c: String = s.chars().map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (c as u32) < 32 { '_' } else { c }).collect();
    let c = c.trim().trim_end_matches('.').to_string();
    if c.is_empty() { "Sheet".into() } else { c }
}

/// Atomically claims a free file name beside the input: `name.ext`, `name (1).ext`, ...
pub(crate) fn reserve_output(input: &Path, stem: &str, suffix: &str, ext: &str) -> Result<PathBuf, String> {
    let dir = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = format!("{stem}{suffix}");
    for n in 0..1000 {
        let name = if n == 0 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") };
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Cannot create output in {}: {e}", dir.display())),
        }
    }
    Err("Too many files with that name already exist".into())
}

fn push_obj(out: &mut Vec<u8>, offs: &mut Vec<usize>, body: &[u8]) {
    offs.push(out.len());
    out.extend(format!("{} 0 obj\n", offs.len()).as_bytes());
    out.extend(body);
    out.extend(b"\nendobj\n");
}

/// Minimal single-page PDF: the image on a page the size of the image (96 dpi), alpha flattened onto white.
fn image_to_pdf(img: &DynamicImage) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for p in rgba.pixels() {
        let a = p[3] as u32;
        for c in 0..3 { rgb.push(((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8); }
    }
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(&rgb).map_err(|e| e.to_string())?;
    let data = enc.finish().map_err(|e| e.to_string())?;
    let (pw, ph) = (w as f32 * 0.75, h as f32 * 0.75);
    let content = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /Im0 Do Q");
    let (mut out, mut offs) = (Vec::new(), Vec::new());
    out.extend(b"%PDF-1.4\n");
    push_obj(&mut out, &mut offs, b"<< /Type /Catalog /Pages 2 0 R >>");
    push_obj(&mut out, &mut offs, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    push_obj(&mut out, &mut offs, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").as_bytes());
    let mut im = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", data.len()).into_bytes();
    im.extend(&data);
    im.extend(b"\nendstream");
    push_obj(&mut out, &mut offs, &im);
    push_obj(&mut out, &mut offs, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).as_bytes());
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs { out.extend(format!("{o:010} 00000 n \n").as_bytes()); }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offs.len() + 1).as_bytes());
    Ok(out)
}


/// Embeds a single image inside a valid Word (.docx) document using the shared `Doc` model.
fn image_to_docx(img: &DynamicImage, title: &str) -> Result<Vec<u8>, String> {
    let mut png_buf = Cursor::new(Vec::new());
    img.write_to(&mut png_buf, ImageFormat::Png).map_err(|e| format!("Could not encode PNG for DOCX: {e}"))?;
    let d = doc::Doc {
        title: title.to_string(),
        blocks: vec![doc::Block::Image(png_buf.into_inner())],
    };
    d.to_docx()
}

fn convert_image(input: &Path, t: &str, title: &str) -> Result<Vec<u8>, String> {
    let img = image::open(input).map_err(|e| format!("Could not read image: {e}"))?;
    let (fmt, img) = match t {
        "png" => (ImageFormat::Png, img),
        "jpg" => (ImageFormat::Jpeg, DynamicImage::ImageRgb8(img.to_rgb8())),
        "webp" => (ImageFormat::WebP, DynamicImage::ImageRgba8(img.to_rgba8())),
        "bmp" => (ImageFormat::Bmp, img),
        "tiff" => (ImageFormat::Tiff, img),
        "gif" => (ImageFormat::Gif, DynamicImage::ImageRgba8(img.to_rgba8())),
        "pdf" => return image_to_pdf(&img),
        "docx" => return image_to_docx(&img, title),
        "ico" => {
            let img = if img.width() > 256 || img.height() > 256 { img.resize(256, 256, FilterType::Lanczos3) } else { img };
            (ImageFormat::Ico, DynamicImage::ImageRgba8(img.to_rgba8()))
        }
        _ => return Err("Unsupported image format".into()),
    };
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, fmt).map_err(|e| format!("Could not encode {}: {e}", t.to_uppercase()))?;
    Ok(buf.into_inner())
}

struct Cue { start: String, end: String, text: Vec<String> }

fn read_text(p: &Path) -> Result<String, String> {
    let s = fs::read_to_string(p).map_err(|e| format!("Could not read file as UTF-8 text: {e}"))?;
    Ok(s.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
}

fn parse_cues(s: &str) -> Result<Vec<Cue>, String> {
    let mut cues = Vec::new();
    for block in s.split("\n\n") {
        let lines: Vec<&str> = block.trim_matches('\n').lines().collect();
        let Some(pos) = lines.iter().position(|l| l.contains("-->")) else { continue };
        let mut parts = lines[pos].split("-->");
        let start = parts.next().unwrap_or("").trim().to_string();
        let end = parts.next().and_then(|x| x.split_whitespace().next()).unwrap_or("").to_string();
        if start.is_empty() || end.is_empty() {
            return Err(format!("Malformed timestamp line: {}", lines[pos]));
        }
        cues.push(Cue { start, end, text: lines[pos + 1..].iter().map(|l| l.to_string()).collect() });
    }
    if cues.is_empty() {
        return Err("No subtitle cues found (expected lines like 00:00:01,000 --> 00:00:02,000)".into());
    }
    Ok(cues)
}

fn norm_time(t: &str, sep: char) -> String {
    let t = t.replace([',', '.'], &sep.to_string());
    if t.matches(':').count() == 1 { format!("00:{t}") } else { t }
}

fn convert_subtitle(input: &Path, _ext: &str, t: &str) -> Result<String, String> {
    let cues = parse_cues(&read_text(input)?)?;
    Ok(match t {
        "vtt" => {
            let body: Vec<String> = cues.iter().map(|c| format!("{} --> {}\n{}", norm_time(&c.start, '.'), norm_time(&c.end, '.'), c.text.join("\n"))).collect();
            format!("WEBVTT\n\n{}\n", body.join("\n\n"))
        }
        "srt" => {
            let body: Vec<String> = cues.iter().enumerate().map(|(i, c)| format!("{}\n{} --> {}\n{}", i + 1, norm_time(&c.start, ','), norm_time(&c.end, ','), c.text.join("\n"))).collect();
            format!("{}\n", body.join("\n\n"))
        }
        "txt" => format!("{}\n", cues.iter().map(|c| c.text.join("\n")).collect::<Vec<_>>().join("\n")),
        _ => return Err("Unsupported subtitle format".into()),
    })
}

fn convert_table(input: &Path, ext: &str) -> Result<Vec<u8>, String> {
    let (from, to) = if ext == "csv" { (b',', b'\t') } else { (b'\t', b',') };
    let mut rdr = csv::ReaderBuilder::new().delimiter(from).has_headers(false).flexible(true).from_path(input).map_err(|e| e.to_string())?;
    let mut w = csv::WriterBuilder::new().delimiter(to).flexible(true).from_writer(Vec::new());
    for rec in rdr.records() {
        let rec = rec.map_err(|e| format!("Malformed row: {e}"))?;
        w.write_record(&rec).map_err(|e| e.to_string())?;
    }
    w.into_inner().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, Rgba, RgbaImage};

    #[test]
    fn image_png_to_jpg_valid_unicode_path_and_no_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("é photo.png");
        RgbaImage::from_pixel(8, 6, Rgba([200, 10, 10, 255])).save(&src).unwrap();
        let out = convert(&src, "JPG").unwrap();
        assert_eq!(out.file_name().unwrap(), "é photo.jpg");
        assert_eq!(image::open(&out).unwrap().dimensions(), (8, 6));
        let out2 = convert(&src, "JPG").unwrap();
        assert_eq!(out2.file_name().unwrap(), "é photo (1).jpg");
        assert!(src.exists());
    }

    #[test]
    fn every_image_target_produces_a_decodable_file() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.png");
        RgbaImage::from_pixel(10, 10, Rgba([0, 120, 255, 128])).save(&src).unwrap();
        for t in targets(&src) {
            if t == "PDF" { continue; }
            let out = convert(&src, &t).unwrap_or_else(|e| panic!("{t}: {e}"));
            if t == "DOCX" {
                let bytes = fs::read(&out).unwrap();
                let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("DOCX output must be a valid ZIP");
                assert!(z.by_name("[Content_Types].xml").is_ok(), "DOCX missing [Content_Types].xml");
                assert!(z.by_name("word/document.xml").is_ok(), "DOCX missing word/document.xml");
                continue;
            }
            assert!(image::open(&out).is_ok(), "{t} output is not decodable");
        }
    }

    #[test]
    fn image_to_pdf_is_structurally_valid() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("p.png");
        RgbaImage::from_pixel(20, 10, Rgba([10, 200, 10, 255])).save(&src).unwrap();
        // Work on bytes: the image stream is binary, so a lossy String would shift offsets.
        let b = fs::read(convert(&src, "PDF").unwrap()).unwrap();
        assert!(b.starts_with(b"%PDF-1.4"));
        let tail = String::from_utf8_lossy(&b[b.len() - 40..]).to_string();
        assert!(tail.trim_end().ends_with("%%EOF"));
        let xr: usize = tail.split("startxref\n").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
        assert!(b[xr..].starts_with(b"xref"));
        let table = String::from_utf8_lossy(&b[xr..]).to_string();
        for (i, line) in table.lines().skip(3).take(5).enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(b[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "bad xref offset for object {}", i + 1);
        }
    }

    #[test]
    fn srt_vtt_roundtrip_keeps_text_and_timestamps() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.srt");
        fs::write(&src, "1\r\n00:00:01,000 --> 00:00:02,500\r\nHello\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nWorld\r\n").unwrap();
        let vtt = convert(&src, "VTT").unwrap();
        let v = fs::read_to_string(&vtt).unwrap();
        assert!(v.starts_with("WEBVTT") && v.contains("00:00:01.000 --> 00:00:02.500"));
        let back = convert(&vtt, "SRT").unwrap();
        let s = fs::read_to_string(&back).unwrap();
        assert!(s.contains("1\n00:00:01,000 --> 00:00:02,500\nHello") && s.contains("2\n00:00:03,000"));
    }

    #[test]
    fn malformed_subtitle_is_rejected_and_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("bad.srt");
        fs::write(&src, "not a subtitle").unwrap();
        assert!(convert(&src, "VTT").is_err());
        assert!(!dir.path().join("bad.vtt").exists());
    }

    #[test]
    fn csv_tsv_and_markdown() {
        let dir = tempfile::tempdir().unwrap();
        let c = dir.path().join("t.csv");
        fs::write(&c, "a,\"b,c\",d\n1,2,3\n").unwrap();
        let tsv = fs::read_to_string(convert(&c, "TSV").unwrap()).unwrap();
        assert_eq!(tsv, "a\tb,c\td\n1\t2\t3\n");
        let m = dir.path().join("n.md");
        fs::write(&m, "# Title\n\nHi").unwrap();
        assert!(fs::read_to_string(convert(&m, "HTML").unwrap()).unwrap().contains("<h1>Title</h1>"));
    }

    #[test]
    fn unsupported_pairs_fail_gracefully() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.foo");
        fs::write(&p, "x").unwrap();
        assert!(targets(&p).is_empty());
        assert!(convert(&p, "PDF").unwrap_err().contains("isn't supported"));
    }
}
