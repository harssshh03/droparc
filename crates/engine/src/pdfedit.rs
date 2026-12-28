//! PDF editing that keeps text selectable: pages are moved and marked, never turned into pictures.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{dictionary, Dictionary, Document, EncryptionState, EncryptionVersion, LoadOptions, Object, ObjectId, Permissions, Stream};

use crate::util::Res;
use crate::{imgtools, oscodec, pdftools, save_new};

const LOCKED: &str = "This PDF has a password. Use \"Remove password\" first.";

fn load(p: &Path) -> Res<Document> {
    let d = Document::load(p).map_err(|e| {
        if matches!(e, lopdf::Error::InvalidPassword) { LOCKED.to_string() } else { format!("Could not open the PDF: {e}") }
    })?;
    if d.is_encrypted() {
        return Err(LOCKED.into());
    }
    if d.get_pages().is_empty() {
        return Err("This PDF has no pages".into());
    }
    Ok(d)
}

fn save(mut d: Document, input: &Path, suffix: &str) -> Res<PathBuf> {
    let mut buf = Vec::new();
    d.save_to(&mut buf).map_err(|e| format!("Could not write the PDF: {e}"))?;
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    save_new(input, stem, suffix, "pdf", &buf)
}

/// Value of a page attribute, looking up the page tree when it is inherited.
fn inherited(d: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut id = page;
    for _ in 0..64 {
        let dict = d.get_dictionary(id).ok()?;
        if let Ok(v) = dict.get(key) {
            return Some(v.clone());
        }
        id = dict.get(b"Parent").and_then(Object::as_reference).ok()?;
    }
    None
}

/// Copies inherited attributes onto each page so pages can be moved freely.
fn own_attributes(d: &mut Document) -> Vec<ObjectId> {
    let ids: Vec<ObjectId> = d.get_pages().into_values().collect();
    for &id in &ids {
        for key in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
            if let Some(v) = inherited(d, id, key) {
                if let Ok(p) = d.get_dictionary_mut(id) {
                    p.set(key, v);
                }
            }
        }
    }
    ids
}

/// Replaces the page tree with exactly `pages`, in that order.
fn set_pages(d: &mut Document, pages: &[ObjectId]) -> Res<()> {
    let root = d.new_object_id();
    let mut seen = std::collections::HashSet::new();
    let mut kids = Vec::new();
    for &p in pages {
        // A page used twice needs its own page object.
        let id = if seen.insert(p) {
            p
        } else {
            let copy = d.get_object(p).map_err(|e| e.to_string())?.clone();
            d.add_object(copy)
        };
        d.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Parent", root);
        kids.push(Object::Reference(id));
    }
    d.objects.insert(root, dictionary! { "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids }.into());
    let cat = d.catalog_mut().map_err(|e| e.to_string())?;
    cat.set("Pages", root);
    // These point at pages that may be gone.
    for k in [&b"Outlines"[..], b"StructTreeRoot", b"PageLabels", b"Dests", b"OpenAction"] {
        cat.remove(k);
    }
    d.prune_objects();
    Ok(())
}

/// New PDF with only the given 0-based pages, in the given order, each turned by its extra rotation.
pub fn organize(input: &Path, order: &[(usize, i64)]) -> Res<PathBuf> {
    let mut d = load(input)?;
    let ids = own_attributes(&mut d);
    if order.is_empty() {
        return Err("Keep at least one page".into());
    }
    let mut turned = BTreeMap::new();
    let mut next = Vec::new();
    for &(i, deg) in order {
        let id = *ids.get(i).ok_or("That page doesn't exist")?;
        next.push(id);
        turned.insert(id, deg);
    }
    for (id, deg) in turned {
        rotate_page(&mut d, id, deg)?;
    }
    set_pages(&mut d, &next)?;
    save(d, input, " Organized")
}

fn rotate_page(d: &mut Document, id: ObjectId, deg: i64) -> Res<()> {
    if deg.rem_euclid(360) == 0 {
        return Ok(());
    }
    let p = d.get_dictionary_mut(id).map_err(|e| e.to_string())?;
    let cur = p.get(b"Rotate").and_then(Object::as_i64).unwrap_or(0);
    p.set("Rotate", (cur + deg).rem_euclid(360) / 90 * 90);
    Ok(())
}

/// Saves page groups as separate PDFs. Each group is a list of 0-based pages.
pub fn split(input: &Path, groups: &[Vec<usize>]) -> Res<Vec<PathBuf>> {
    let mut d = load(input)?;
    let ids = own_attributes(&mut d);
    let mut outs = Vec::new();
    for g in groups.iter().filter(|g| !g.is_empty()) {
        let mut part = d.clone();
        let pages = g.iter().map(|i| ids.get(*i).copied().ok_or("That page doesn't exist")).collect::<Result<Vec<_>, _>>()?;
        set_pages(&mut part, &pages)?;
        let (a, b) = (g[0] + 1, g[g.len() - 1] + 1);
        outs.push(save(part, input, &if a == b { format!(" page {a}") } else { format!(" pages {a}-{b}") })?);
    }
    if outs.is_empty() { Err("Nothing to split".into()) } else { Ok(outs) }
}

/// "1-3, 5, 8-" -> groups of 0-based pages.
pub fn parse_ranges(s: &str, total: usize) -> Res<Vec<Vec<usize>>> {
    let bad = || format!("Write pages like 1-3, 5, 8-{total}");
    s.split([',', ';'])
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(|part| {
            let (a, b) = part.split_once(['-', '–']).unwrap_or((part, part));
            let a: usize = a.trim().parse().map_err(|_| bad())?;
            let b: usize = if b.trim().is_empty() { total } else { b.trim().parse().map_err(|_| bad())? };
            if a < 1 || b < a || b > total { Err(bad()) } else { Ok((a - 1..b).collect()) }
        })
        .collect()
}

pub fn merge(inputs: &[PathBuf]) -> Res<PathBuf> {
    if inputs.len() < 2 {
        return Err("Pick at least two PDFs to merge".into());
    }
    let mut base = load(&inputs[0])?;
    let mut pages = own_attributes(&mut base);
    for p in &inputs[1..] {
        let mut d = load(p).map_err(|e| format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy()))?;
        d.renumber_objects_with(base.max_id + 1);
        pages.extend(own_attributes(&mut d));
        base.max_id = d.max_id;
        base.objects.extend(d.objects);
    }
    set_pages(&mut base, &pages)?;
    save(base, &inputs[0], " Merged")
}

pub fn set_password(input: &Path, password: &str) -> Res<PathBuf> {
    if password.is_empty() {
        return Err("Type a password".into());
    }
    let mut d = load(input)?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| e.to_string())?;
    if d.trailer.get(b"ID").is_err() {
        let id = Object::string_literal(key[..16].to_vec());
        d.trailer.set("ID", vec![id.clone(), id]);
        getrandom::fill(&mut key).map_err(|e| e.to_string())?;
    }
    let f: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), f)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(|e| format!("Could not lock the PDF: {e}"))?;
    d.encrypt(&state).map_err(|e| format!("Could not lock the PDF: {e}"))?;
    save(d, input, " Locked")
}

/// Removes the password. The user has to know it.
pub fn remove_password(input: &Path, password: &str) -> Res<PathBuf> {
    let bytes = crate::util::read_bytes(input)?;
    let mut d = Document::load_mem_with_options(&bytes, LoadOptions::with_password(password)).map_err(|_| "That password doesn't open this PDF".to_string())?;
    if d.is_encrypted() {
        d.decrypt(password).map_err(|_| "That password doesn't open this PDF".to_string())?;
    } else if !d.was_encrypted() {
        return Err("This PDF has no password".into());
    }
    d.trailer.remove(b"Encrypt");
    d.encryption_state = None;
    save(d, input, " Unlocked")
}

// ---- Drawing on pages -------------------------------------------------------------------------------------

struct Frame {
    /// Size of the page as shown on screen, in points
    w: f32,
    h: f32,
    /// Maps "as shown, origin bottom left" to PDF user space
    m: [f32; 6],
}

fn frame(d: &Document, page: ObjectId) -> Frame {
    let rect = |k: &[u8]| -> Option<[f32; 4]> {
        let o = inherited(d, page, k)?;
        let a = d.dereference(&o).ok()?.1.as_array().ok()?;
        let v: Vec<f32> = a.iter().filter_map(|x| d.dereference(x).ok()?.1.as_float().ok()).collect();
        (v.len() == 4).then(|| [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
    };
    let [x0, y0, x1, y1] = rect(b"CropBox").or_else(|| rect(b"MediaBox")).unwrap_or([0.0, 0.0, 612.0, 792.0]);
    let (w, h) = (x1 - x0, y1 - y0);
    let rot = inherited(d, page, b"Rotate").and_then(|r| r.as_i64().ok()).unwrap_or(0).rem_euclid(360);
    match rot {
        90 => Frame { w: h, h: w, m: [0.0, 1.0, -1.0, 0.0, x1, y0] },
        180 => Frame { w, h, m: [-1.0, 0.0, 0.0, -1.0, x1, y1] },
        270 => Frame { w: h, h: w, m: [0.0, -1.0, 1.0, 0.0, x0, y1] },
        _ => Frame { w, h, m: [1.0, 0.0, 0.0, 1.0, x0, y0] },
    }
}

/// Adds drawing commands on top of a page, isolated from whatever state the page leaves behind.
fn draw(d: &mut Document, page: ObjectId, kind: &str, name: &str, res: ObjectId, body: &str) -> Res<()> {
    let e = |e: lopdf::Error| format!("Could not draw on the page: {e}");
    let m = frame(d, page).m;
    let r = inherited(d, page, b"Resources");
    let mut rd: Dictionary = match &r {
        Some(o) => d.dereference(o).ok().and_then(|x| x.1.as_dict().ok()).cloned().unwrap_or_default(),
        None => Dictionary::new(),
    };
    let mut sub: Dictionary = match rd.get(kind.as_bytes()) {
        Ok(o) => d.dereference(o).ok().and_then(|x| x.1.as_dict().ok()).cloned().unwrap_or_default(),
        Err(_) => Dictionary::new(),
    };
    sub.set(name, res);
    rd.set(kind, sub);
    let open = d.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
    let code = format!("\nQ q {} {} {} {} {} {} cm\n{body}\nQ\n", m[0], m[1], m[2], m[3], m[4], m[5]);
    let close = d.add_object(Stream::new(dictionary! {}, code.into_bytes()));
    let mut contents: Vec<Object> = vec![open.into()];
    contents.extend(d.get_page_contents(page).into_iter().map(Object::Reference));
    contents.push(close.into());
    let p = d.get_dictionary_mut(page).map_err(e)?;
    p.set("Resources", rd);
    p.set("Contents", contents);
    Ok(())
}

fn helvetica(d: &mut Document) -> ObjectId {
    d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" })
}

/// Puts "1 / 12" at the bottom centre of every page.
pub fn page_numbers(input: &Path) -> Res<PathBuf> {
    let mut d = load(input)?;
    let ids = own_attributes(&mut d);
    let font = helvetica(&mut d);
    let n = ids.len();
    for (i, id) in ids.into_iter().enumerate() {
        let f = frame(&d, id);
        let t = format!("{} / {n}", i + 1);
        // Digits are 0.556 em wide in Helvetica, the space and slash 0.278.
        let w: f32 = t.chars().map(|c| if c.is_ascii_digit() { 5.56 } else { 2.78 }).sum();
        draw(&mut d, id, "Font", "DropArcNum", font, &format!("BT 0.35 g /DropArcNum 10 Tf {:.2} 22 Td ({t}) Tj ET", (f.w - w) / 2.0))?;
    }
    save(d, input, " Numbered")
}

/// A picture placed on a page. Position and size are fractions of the page as shown, from the top left.
pub struct Stamp {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub png: Vec<u8>,
}

/// Places signatures, text, ticks and stickers on pages.
pub fn stamp(input: &Path, stamps: &[Stamp]) -> Res<PathBuf> {
    if stamps.is_empty() {
        return Err("Add a signature or some text first".into());
    }
    let mut d = load(input)?;
    let ids = own_attributes(&mut d);
    for (n, s) in stamps.iter().enumerate() {
        let page = *ids.get(s.page).ok_or("That page doesn't exist")?;
        let img = image::load_from_memory(&s.png).map_err(|e| format!("Bad picture: {e}"))?.to_rgba8();
        let (w, h) = img.dimensions();
        let alpha: Vec<u8> = img.pixels().map(|p| p[3]).collect();
        let rgb: Vec<u8> = img.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let dict = |cs: &str| dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => cs, "BitsPerComponent" => 8 };
        let mut mask = Stream::new(dict("DeviceGray"), alpha);
        let _ = mask.compress();
        let mask = d.add_object(mask);
        let mut im = Stream::new(dict("DeviceRGB"), rgb);
        im.dict.set("SMask", mask);
        let _ = im.compress();
        let im = d.add_object(im);
        let f = frame(&d, page);
        let (pw, ph) = (s.w * f.w, s.h * f.h);
        let name = format!("DropArcS{n}");
        draw(&mut d, page, "XObject", &name, im, &format!("{pw:.2} 0 0 {ph:.2} {:.2} {:.2} cm /{name} Do", s.x * f.w, f.h - s.y * f.h - ph))?;
    }
    save(d, input, " Signed")
}

/// Hides everything outside the given box on the chosen pages (all pages when `only` is empty).
pub fn crop(input: &Path, x: f32, y: f32, w: f32, h: f32, only: &[usize]) -> Res<PathBuf> {
    if !(w > 0.02 && h > 0.02) {
        return Err("The crop box is too small".into());
    }
    let mut d = load(input)?;
    for (i, id) in own_attributes(&mut d).into_iter().enumerate() {
        if !only.is_empty() && !only.contains(&i) {
            continue;
        }
        let f = frame(&d, id);
        let at = |px: f32, py: f32| (f.m[0] * px + f.m[2] * py + f.m[4], f.m[1] * px + f.m[3] * py + f.m[5]);
        let a = at(x.max(0.0) * f.w, f.h * (1.0 - y.max(0.0)));
        let b = at((x + w).min(1.0) * f.w, f.h * (1.0 - (y + h).min(1.0)));
        let bx = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        d.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("CropBox", bx.iter().map(|v| Object::Real(*v as f64)).collect::<Vec<_>>());
    }
    save(d, input, " Cropped")
}

/// Shrinks a PDF by recompressing its photos. Text and drawings stay as they are.
pub fn compress(input: &Path, quality: u8, max_side: u32) -> Res<PathBuf> {
    let before = std::fs::metadata(input).map_err(|e| e.to_string())?.len();
    let mut d = load(input)?;
    let mut done = Vec::new();
    for (id, o) in &d.objects {
        let Object::Stream(s) = o else { continue };
        let name = |k: &[u8]| s.dict.get(k).and_then(Object::as_name).unwrap_or(b"");
        if name(b"Subtype") != b"Image" || s.dict.has(b"Decode") {
            continue;
        }
        let gray = name(b"ColorSpace") == b"DeviceGray";
        let img = match name(b"Filter") {
            b"DCTDecode" => image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg).ok().filter(|_| {
                // CMYK photos would change colour, so they are left alone.
                let cs = s.dict.get(b"ColorSpace").ok().and_then(|c| d.dereference(c).ok()).map(|c| c.1.clone());
                match cs {
                    Some(Object::Name(n)) => n != b"DeviceCMYK",
                    Some(Object::Array(a)) => a.get(1).and_then(|p| d.dereference(p).ok()).and_then(|p| p.1.as_stream().ok()).and_then(|p| p.dict.get(b"N").and_then(Object::as_i64).ok()).is_some_and(|n| n != 4),
                    _ => false,
                }
            }),
            b"FlateDecode" if gray || name(b"ColorSpace") == b"DeviceRGB" => {
                let dim = |k: &[u8]| s.dict.get(k).and_then(Object::as_i64).unwrap_or(0) as u32;
                let (w, h) = (dim(b"Width"), dim(b"Height"));
                match s.decompressed_content() {
                    Ok(px) if matches!(s.dict.get(b"BitsPerComponent"), Ok(Object::Integer(8))) => {
                        if gray { image::GrayImage::from_raw(w, h, px).map(image::DynamicImage::ImageLuma8) } else { image::RgbImage::from_raw(w, h, px).map(image::DynamicImage::ImageRgb8) }
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        let Some(mut img) = img else { continue };
        if img.width() * img.height() < 10_000 {
            continue;
        }
        if img.width().max(img.height()) > max_side {
            img = img.resize(max_side, max_side, image::imageops::FilterType::Triangle);
        }
        let jpg = imgtools::encode(&img, image::ImageFormat::Jpeg, quality)?;
        if jpg.len() < s.content.len() {
            done.push((*id, jpg, img.width(), img.height()));
        }
    }
    for (id, jpg, w, h) in done {
        if let Ok(Object::Stream(s)) = d.get_object_mut(id) {
            s.dict.set("Filter", "DCTDecode");
            s.dict.remove(b"DecodeParms");
            s.dict.set("ColorSpace", "DeviceRGB");
            s.dict.set("BitsPerComponent", 8);
            s.dict.set("Width", w as i64);
            s.dict.set("Height", h as i64);
            s.set_content(jpg);
        }
    }
    d.prune_objects();
    d.compress();
    let out = save(d, input, " Compressed")?;
    if std::fs::metadata(&out).map(|m| m.len()).unwrap_or(u64::MAX) >= before {
        let _ = std::fs::remove_file(&out);
        return Err("This PDF is already as small as it gets".into());
    }
    Ok(out)
}

/// Recognises text on scanned pages and adds it invisibly, so the PDF can be searched and copied.
pub fn searchable(input: &Path, tick: impl Fn(f32)) -> Res<PathBuf> {
    let mut d = load(input)?;
    let ids = own_attributes(&mut d);
    let font = helvetica(&mut d);
    let (total, mut words) = (ids.len(), 0);
    for (i, id) in ids.into_iter().enumerate() {
        let img = pdftools::render_page(input, i, 2.0)?;
        let f = frame(&d, id);
        let k = f.w / img.width() as f32;
        let mut code = String::from("BT 3 Tr\n");
        for w in oscodec::ocr(&image::DynamicImage::ImageRgba8(img))?.into_iter().flatten() {
            let bytes = encoding_rs::WINDOWS_1252.encode(&format!("{} ", w.text)).0.into_owned();
            let size = (w.h * k).max(1.0);
            let natural = 0.5 * size * w.text.chars().count() as f32;
            let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
            code += &format!("/DropArcOcr {size:.2} Tf {:.1} Tz 1 0 0 1 {:.2} {:.2} Tm <{hex}> Tj\n", (w.w * k / natural * 100.0).clamp(10.0, 400.0), w.x * k, f.h - (w.y + w.h) * k);
            words += 1;
        }
        code.push_str("ET");
        draw(&mut d, id, "Font", "DropArcOcr", font, &code)?;
        tick((i + 1) as f32 / total as f32);
    }
    if words == 0 {
        return Err("No text was found on these pages".into());
    }
    save(d, input, " Searchable")
}
