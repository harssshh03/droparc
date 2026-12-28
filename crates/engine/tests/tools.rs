//! The editing tools, each checked by reading its result back.
use droparc_engine::{convert, files, imgtools, load_image, pdfedit, pdftools, targets};
use image::{Rgba, RgbaImage};
use std::fs;
use std::path::{Path, PathBuf};

/// A PDF with one page per word.
fn pdf(dir: &Path, name: &str, words: &[&str]) -> PathBuf {
    let parts: Vec<PathBuf> = words
        .iter()
        .map(|w| {
            let md = dir.join(format!("{name}-{w}.md"));
            fs::write(&md, format!("# {w}\n\nBody of {w}\n")).unwrap();
            convert(&md, "PDF").unwrap()
        })
        .collect();
    let out = if parts.len() > 1 { pdfedit::merge(&parts).unwrap() } else { parts[0].clone() };
    let to = dir.join(format!("{name}.pdf"));
    fs::rename(out, &to).unwrap();
    to
}

fn page_texts(p: &Path) -> Vec<String> {
    pdf_extract::extract_text_by_pages(p).unwrap()
}

#[test]
fn pdf_pages_keep_their_text_through_every_edit() {
    let d = tempfile::tempdir().unwrap();
    let src = pdf(d.path(), "book", &["alpha", "bravo", "charlie"]);
    assert_eq!(pdftools::page_count(&src).unwrap(), 3);

    let t = page_texts(&pdfedit::organize(&src, &[(2, 90), (0, 0), (0, 0)]).unwrap());
    assert_eq!(t.len(), 3);
    assert!(t[0].contains("charlie") && t[1].contains("alpha") && t[2].contains("alpha"));

    let parts = pdfedit::split(&src, &pdfedit::parse_ranges("1-2, 3", 3).unwrap()).unwrap();
    assert_eq!(parts.len(), 2);
    assert!(page_texts(&parts[1])[0].contains("charlie"));
    assert!(!page_texts(&parts[0]).concat().contains("charlie"));

    let t = page_texts(&pdfedit::page_numbers(&src).unwrap());
    assert!(t[1].contains("2 / 3") && t[1].contains("bravo"));

    let c = pdfedit::crop(&src, 0.0, 0.0, 1.0, 0.5, &[]).unwrap();
    let (a, b) = (pdftools::render_page(&src, 0, 1.0).unwrap(), pdftools::render_page(&c, 0, 1.0).unwrap());
    assert_eq!((b.width(), (b.height() as i32 - a.height() as i32 / 2).abs() <= 1), (a.width(), true));
}

#[test]
fn rotated_page_turns_and_drawings_land_where_they_look() {
    let d = tempfile::tempdir().unwrap();
    let src = pdf(d.path(), "one", &["alpha"]);
    let mut png = Vec::new();
    RgbaImage::from_pixel(20, 10, Rgba([255, 0, 0, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    for deg in [0, 90, 180, 270] {
        let turned = pdfedit::organize(&src, &[(0, deg)]).unwrap();
        let st = pdfedit::Stamp { page: 0, x: 0.7, y: 0.1, w: 0.2, h: 0.1, png: png.clone() };
        let img = pdftools::render_page(&pdfedit::stamp(&turned, &[st]).unwrap(), 0, 1.0).unwrap();
        let (w, h) = (img.width() as f32, img.height() as f32);
        assert_eq!(w > h, deg % 180 != 0, "{deg}");
        let at = |x: f32, y: f32| img.get_pixel((x * w) as u32, (y * h) as u32).0;
        assert!(at(0.8, 0.15)[0] > 200 && at(0.8, 0.15)[1] < 60, "{deg}: stamp missing");
        assert!(at(0.8, 0.85)[1] > 200 && at(0.2, 0.15)[1] > 60, "{deg}: stamp in the wrong place");
    }
}

#[test]
fn password_locks_and_unlocks() {
    let d = tempfile::tempdir().unwrap();
    let src = pdf(d.path(), "secret", &["alpha", "bravo"]);
    let locked = pdfedit::set_password(&src, "hunter2").unwrap();
    assert!(!fs::read(&locked).unwrap().windows(5).any(|w| w == b"alpha"));
    assert!(pdfedit::page_numbers(&locked).unwrap_err().contains("password"));
    assert!(pdfedit::remove_password(&locked, "wrong").is_err());
    let open = pdfedit::remove_password(&locked, "hunter2").unwrap();
    assert!(page_texts(&open)[1].contains("bravo"));
}

#[test]
fn redaction_removes_the_text_itself() {
    let d = tempfile::tempdir().unwrap();
    let src = pdf(d.path(), "r", &["alpha", "bravo"]);
    let out = pdftools::redact(&src, &[pdftools::Box01 { page: 0, x: 0.0, y: 0.0, w: 1.0, h: 0.5 }], |_| {}).unwrap();
    assert_eq!(pdftools::page_count(&out).unwrap(), 2);
    assert!(pdftools::text(&out).is_err());
    assert!(pdftools::render_page(&out, 0, 1.0).unwrap().get_pixel(100, 100).0[0] < 10);
}

#[test]
fn compressing_a_photo_pdf_keeps_its_text() {
    let d = tempfile::tempdir().unwrap();
    let mut x = 1u32;
    let mut noise = RgbaImage::new(1800, 1400);
    for p in noise.pixels_mut() {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        *p = Rgba([(x >> 24) as u8, (x >> 16) as u8, 90, 255]);
    }
    noise.save(d.path().join("n.png")).unwrap();
    let md = d.path().join("p.md");
    fs::write(&md, "# caption\n\n![x](n.png)\n").unwrap();
    let src = convert(&md, "PDF").unwrap();
    let out = pdfedit::compress(&src, 60, 900).unwrap();
    assert!(fs::metadata(&out).unwrap().len() * 2 < fs::metadata(&src).unwrap().len());
    assert!(pdftools::text(&out).unwrap().contains("caption"));
}

#[test]
fn pdf_becomes_slides_and_pictures_become_a_pdf() {
    let d = tempfile::tempdir().unwrap();
    let src = pdf(d.path(), "s", &["alpha", "bravo"]);
    let pptx = convert(&src, "PPTX").unwrap();
    let mut z = zip::ZipArchive::new(fs::File::open(pptx).unwrap()).unwrap();
    for n in ["ppt/slides/slide2.xml", "ppt/media/image2.jpg", "ppt/slideMasters/slideMaster1.xml"] {
        assert!(z.by_name(n).is_ok(), "missing {n}");
    }
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().unwrap().to_string();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut f, &mut s).unwrap();
            roxmltree::Document::parse(&s).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
    let pics: Vec<PathBuf> = (0..3)
        .map(|i| {
            let p = d.path().join(format!("{i}.png"));
            RgbaImage::from_pixel(60 + i * 10, 40, Rgba([9, 9, 200, 255])).save(&p).unwrap();
            p
        })
        .collect();
    assert_eq!(pdftools::page_count(&pdftools::pictures_to_pdf(&pics).unwrap()).unwrap(), 3);
    let c = image::open(imgtools::collage(&pics, 0, 10, [255, 255, 255]).unwrap()).unwrap();
    assert!(c.width() > 1000);
}

#[test]
fn page_ranges() {
    assert_eq!(pdfedit::parse_ranges("1-2,4-", 5).unwrap(), vec![vec![0, 1], vec![3, 4]]);
    for bad in ["0", "3-1", "9", "x"] {
        assert!(pdfedit::parse_ranges(bad, 5).is_err(), "{bad}");
    }
}

#[test]
fn plain_background_is_cleared_and_the_subject_stays() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("cup.png");
    let mut im = RgbaImage::from_pixel(120, 120, Rgba([240, 240, 238, 255]));
    for y in 40..80 {
        for x in 40..80 {
            im.put_pixel(x, y, Rgba([200, 30, 30, 255]));
        }
    }
    im.put_pixel(60, 60, Rgba([240, 240, 238, 255])); // a highlight inside the subject
    im.save(&p).unwrap();
    let out = image::open(imgtools::remove_background(&p, 20).unwrap()).unwrap().to_rgba8();
    assert_eq!(out.get_pixel(2, 2)[3], 0);
    assert_eq!(out.get_pixel(50, 50)[3], 255);
    assert_eq!(out.get_pixel(60, 60)[3], 255);
}

#[test]
fn compress_reaches_a_target_size() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.png");
    RgbaImage::from_fn(900, 700, |x, y| Rgba([(x * y % 251) as u8, (x % 256) as u8, (y * 7 % 256) as u8, 255])).save(&p).unwrap();
    let r = imgtools::compress_image(&p, 80, Some(60_000)).unwrap();
    assert!(r.after_bytes <= 60_000 && fs::metadata(&r.path).unwrap().len() == r.after_bytes);
    assert!(imgtools::compress_image(&p, 80, Some(u64::MAX)).is_err());
}

#[test]
fn camera_rotation_is_respected() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("phone.jpg");
    image::RgbImage::new(40, 20).save(&p).unwrap();
    let mut b = fs::read(&p).unwrap();
    // EXIF block with orientation 6 (turn right)
    let exif: &[u8] = b"\xFF\xE1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    b.splice(2..2, exif.iter().copied());
    fs::write(&p, b).unwrap();
    let i = load_image(&p).unwrap();
    assert_eq!((i.width(), i.height()), (20, 40));
}

#[test]
fn transparent_png_to_jpg_is_white_not_black() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("t.png");
    RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 0])).save(&p).unwrap();
    assert!(image::open(convert(&p, "JPG").unwrap()).unwrap().to_rgb8().get_pixel(8, 8)[0] > 250);
}

#[test]
fn svg_draws_and_never_loads_linked_files() {
    let d = tempfile::tempdir().unwrap();
    RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 255])).save(d.path().join("x.png")).unwrap();
    let p = d.path().join("a.svg");
    fs::write(&p, r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="50" height="50" fill="#0000ff"/><image href="x.png" x="50" width="50" height="50"/></svg>"##).unwrap();
    assert!(targets(&p).contains(&"PNG".to_string()));
    let i = image::open(convert(&p, "PNG").unwrap()).unwrap().to_rgba8();
    assert_eq!(i.get_pixel(i.width() / 4, i.height() / 2).0, [0, 0, 255, 255]);
    assert_eq!(i.get_pixel(i.width() * 3 / 4, i.height() / 2)[3], 0);
}

#[test]
fn reads_qr_codes() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("qr.png");
    qrcode::QrCode::new(b"https://droparc.app").unwrap().render::<image::Luma<u8>>().min_dimensions(300, 300).build().save(&p).unwrap();
    assert_eq!(imgtools::read_qr(&p).unwrap(), ["https://droparc.app"]);
}

#[cfg(windows)]
#[test]
fn recognises_text_and_makes_scans_searchable() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("scan.svg");
    fs::write(&p, r##"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="600"><rect width="1000" height="600" fill="#fff"/><text x="80" y="200" font-family="Arial" font-size="80">Invoice total</text></svg>"##).unwrap();
    let png = convert(&p, "PNG").unwrap();
    match imgtools::read_text(&png) {
        Ok(t) => assert!(t.contains("Invoice"), "{t}"),
        Err(e) if e.contains("isn't available") => return, // no OCR language on this PC
        Err(e) => panic!("{e}"),
    }
    let scan = pdftools::pictures_to_pdf(&[png]).unwrap();
    assert!(pdftools::text(&scan).is_err());
    let out = pdfedit::searchable(&scan, |_| {}).unwrap();
    assert!(pdftools::text(&out).unwrap().contains("Invoice"));
}

#[test]
fn file_actions_never_overwrite() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    fs::create_dir_all(a.join("sub")).unwrap();
    fs::create_dir_all(&b).unwrap();
    fs::write(a.join("n.txt"), "one").unwrap();
    fs::write(a.join("sub/m.txt"), "deep").unwrap();
    fs::write(b.join("n.txt"), "keep").unwrap();

    let c = files::copy_to(&[a.join("n.txt")], &b).unwrap();
    assert_eq!(c[0].file_name().unwrap(), "n (1).txt");
    let m = files::move_to(&[a.join("n.txt")], &b).unwrap();
    assert!(!a.join("n.txt").exists() && m[0].1.exists());
    files::move_one(&m[0].1, &m[0].0).unwrap();
    assert_eq!(fs::read_to_string(a.join("n.txt")).unwrap(), "one");
    assert_eq!(fs::read_to_string(b.join("n.txt")).unwrap(), "keep");

    assert!(files::copy_to(&[a.clone()], &a.join("sub")).is_err());
    assert!(files::rename(&a.join("n.txt"), "../x").is_err());
    assert_eq!(files::rename(&a.join("n.txt"), "N.txt").unwrap(), a.join("N.txt"));

    let z = files::zip(&[a.clone(), b.join("n.txt")]).unwrap();
    let mut za = zip::ZipArchive::new(fs::File::open(z).unwrap()).unwrap();
    assert!(za.by_name("a/sub/m.txt").is_ok() && za.by_name("n.txt").is_ok());
}
