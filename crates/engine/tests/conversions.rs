//! End-to-end checks: every advertised conversion must run and produce a file that opens again.
use droparc_engine::{convert, targets};
use std::fs;
use std::path::{Path, PathBuf};

const MD: &str = "# Quarterly report\n\nHello **world**, this is the first paragraph with some words.\n\n- apples\n- oranges\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nLast paragraph here.\n";

fn txt_of(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}

fn run(src: &Path, t: &str) -> PathBuf {
    convert(src, t).unwrap_or_else(|e| panic!("{} -> {t}: {e}", src.display()))
}

#[test]
fn document_chain_md_to_everything_and_back() {
    let d = tempfile::tempdir().unwrap();
    let md = d.path().join("report.md");
    fs::write(&md, MD).unwrap();

    for t in ["PDF", "DOCX", "TXT", "HTML", "EPUB"] {
        let out = run(&md, t);
        assert!(fs::metadata(&out).unwrap().len() > 100, "{t} output is tiny");
    }
    assert!(fs::read(d.path().join("report.pdf")).unwrap().starts_with(b"%PDF"));

    // DOCX back to text / markdown / pdf
    let docx = d.path().join("report.docx");
    let t = run(&docx, "TXT");
    assert!(txt_of(&t).contains("first paragraph"), "docx->txt lost text");
    assert!(txt_of(&run(&docx, "MD")).contains("Quarterly report"));
    run(&docx, "PDF");

    // EPUB and HTML back to text
    assert!(txt_of(&run(&d.path().join("report.epub"), "TXT")).contains("oranges"));
    assert!(txt_of(&run(&d.path().join("report.html"), "TXT")).contains("Last paragraph"));
}

#[test]
fn rtf_reads() {
    let d = tempfile::tempdir().unwrap();
    let rtf = d.path().join("note.rtf");
    fs::write(&rtf, r"{\rtf1\ansi\deff0 {\fonttbl{\f0 Arial;}}\f0\fs24 Hello {\b bold} RTF world\par Second line\par}").unwrap();
    assert!(txt_of(&run(&rtf, "TXT")).contains("Hello bold RTF world"));
    run(&rtf, "DOCX");
    run(&rtf, "PDF");
}

#[test]
fn pdf_input_text_and_images() {
    let d = tempfile::tempdir().unwrap();
    let md = d.path().join("doc.md");
    fs::write(&md, MD).unwrap();
    let pdf = run(&md, "PDF");
    assert_eq!(pdf.file_name().unwrap(), "doc.pdf");

    let tg = targets(&pdf);
    for t in ["TXT", "MD", "DOCX", "EPUB", "PNG", "JPG"] {
        assert!(tg.iter().any(|x| x == t), "missing {t} for pdf");
    }
    let t = txt_of(&run(&pdf, "TXT"));
    assert!(t.contains("Quarterly") && t.contains("first paragraph"), "pdf text: {t:?}");
    assert!(txt_of(&run(&pdf, "MD")).contains("oranges"));
    assert!(fs::metadata(run(&pdf, "DOCX")).unwrap().len() > 100);
    assert!(fs::metadata(run(&pdf, "EPUB")).unwrap().len() > 100);

    let png = run(&pdf, "PNG");
    let img = image::open(&png).expect("png page decodes");
    assert!(img.width() > 400 && img.height() > 400);
    // the rendered page must not be blank
    let rgb = img.to_rgb8();
    assert!(rgb.pixels().any(|p| p[0] < 100), "rendered page is blank");
    let jpg = run(&pdf, "JPG");
    assert!(image::open(&jpg).is_ok());
}

#[test]
fn multi_page_pdf_makes_one_image_per_page() {
    let d = tempfile::tempdir().unwrap();
    let mut s = String::new();
    for i in 0..120 {
        s.push_str(&format!("Paragraph number {i} with enough words to fill a line and then some more words.\n\n"));
    }
    let md = d.path().join("long.md");
    fs::write(&md, s).unwrap();
    let pdf = run(&md, "PDF");
    let first = run(&pdf, "PNG");
    assert_eq!(first.file_name().unwrap(), "long page 1.png");
    assert!(d.path().join("long page 2.png").exists());
}

#[test]
fn spreadsheets_all_directions() {
    let d = tempfile::tempdir().unwrap();
    let csv = d.path().join("sales.csv");
    fs::write(&csv, "Item,Qty,Price,Date\nApple,3,1.5,2026-01-02\nPear,10,0.25,2026-02-03\n").unwrap();
    for t in ["XLSX", "ODS", "PDF", "TSV"] {
        run(&csv, t);
    }
    assert_eq!(txt_of(&d.path().join("sales.tsv")).lines().next().unwrap(), "Item\tQty\tPrice\tDate");

    let xlsx = d.path().join("sales.xlsx");
    let ods = d.path().join("sales.ods");
    for t in ["CSV", "ODS", "PDF", "TSV"] {
        run(&xlsx, t);
    }
    let back = txt_of(&d.path().join("sales (1).csv"));
    assert!(back.contains("Apple") && back.contains("Pear"), "xlsx->csv: {back}");
    assert!(back.contains('3') && back.contains("1.5"));
    for t in ["XLSX", "CSV", "PDF"] {
        run(&ods, t);
    }
    assert!(fs::read(d.path().join("sales.pdf")).unwrap().starts_with(b"%PDF"));
}

#[test]
fn archives_repack_and_refuse_traversal() {
    use std::io::Write;
    let d = tempfile::tempdir().unwrap();
    let zp = d.path().join("pack.zip");
    {
        let mut z = zip::ZipWriter::new(fs::File::create(&zp).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("a.txt", o).unwrap();
        z.write_all(b"hello").unwrap();
        z.start_file("dir/b.txt", o).unwrap();
        z.write_all(b"world").unwrap();
        z.finish().unwrap();
    }
    let tar = run(&zp, "TAR");
    let gz = run(&zp, "GZ");
    assert_eq!(gz.file_name().unwrap(), "pack.tar.gz");
    let back = run(&tar, "ZIP"); // pack (1).zip
    let mut a = zip::ZipArchive::new(fs::File::open(&back).unwrap()).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut a.by_name("dir/b.txt").unwrap(), &mut s).unwrap();
    assert_eq!(s, "world");
    let from_gz = run(&gz, "ZIP");
    assert_eq!(from_gz.file_name().unwrap(), "pack (2).zip");

    // zip-slip
    let evil = d.path().join("evil.zip");
    {
        let mut z = zip::ZipWriter::new(fs::File::create(&evil).unwrap());
        z.start_file("../../escape.txt", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
    }
    let err = convert(&evil, "TAR").unwrap_err();
    assert!(err.contains("Unsafe path"), "{err}");
    assert!(!d.path().join("evil.tar").exists());
}

#[test]
fn every_advertised_target_works_for_every_input() {
    // Build one sample per input type, then try every target the wheel would show.
    let d = tempfile::tempdir().unwrap();
    let w = |name: &str| d.path().join(name);
    fs::write(w("a.md"), MD).unwrap();
    fs::write(w("a.txt"), "plain text\n\nsecond paragraph").unwrap();
    fs::write(w("a.html"), "<html><title>T</title><body><h1>Hi</h1><p>para</p></body></html>").unwrap();
    fs::write(w("a.csv"), "x,y\n1,2\n").unwrap();
    fs::write(w("a.srt"), "1\n00:00:01,000 --> 00:00:02,000\nHi\n").unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([10, 20, 200, 255])).save(w("a.png")).unwrap();
    let mut seeds = vec!["a.md", "a.txt", "a.html", "a.csv", "a.srt", "a.png"];
    // derive more input types from the ones above
    for (src, t) in [("a.md", "DOCX"), ("a.md", "EPUB"), ("a.md", "PDF"), ("a.csv", "XLSX"), ("a.csv", "ODS")] {
        let p = convert(&w(src), t).unwrap();
        let name = format!("seed.{}", t.to_lowercase());
        fs::rename(&p, w(&name)).unwrap();
        seeds.push(Box::leak(name.into_boxed_str()));
    }
    let mut ran = 0;
    for s in seeds {
        let src = w(s);
        for t in targets(&src) {
            let out = convert(&src, &t).unwrap_or_else(|e| panic!("{s} -> {t}: {e}"));
            assert!(fs::metadata(&out).unwrap().len() > 0, "{s} -> {t} wrote an empty file");
            ran += 1;
        }
    }
    assert!(ran > 45, "only {ran} conversions ran");
}

#[test]
fn image_only_pdf_still_converts_to_docx_and_epub() {
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("photo.png");
    image::RgbaImage::from_pixel(120, 160, image::Rgba([30, 90, 200, 255])).save(&png).unwrap();
    let pdf = run(&png, "PDF"); // a scan-like PDF: one picture, no text
    assert!(fs::metadata(run(&pdf, "DOCX")).unwrap().len() > 100);
    assert!(fs::metadata(run(&pdf, "EPUB")).unwrap().len() > 100);
    // plain text has nothing to extract: a clear message, and no empty file left behind
    let err = convert(&pdf, "TXT").unwrap_err();
    assert!(err.contains("scan"), "unexpected message: {err}");
}

#[test]
fn markdown_blocks_image_path_traversal() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("notes");
    fs::create_dir_all(&sub).unwrap();
    let secret = d.path().join("secret.png");
    let ok_img = sub.join("ok.png");
    image::RgbaImage::from_pixel(12, 12, image::Rgba([255, 0, 0, 255])).save(&secret).unwrap();
    image::RgbaImage::from_pixel(12, 12, image::Rgba([0, 255, 0, 255])).save(&ok_img).unwrap();

    let md = sub.join("doc.md");
    fs::write(
        &md,
        "Hello\n\n![escape](../secret.png)\n\n![enc](..%2Fsecret.png)\n\n![abs](/etc/passwd)\n\n![valid](ok.png)\n",
    )
    .unwrap();

    let html = txt_of(&run(&md, "HTML"));
    let img_count = html.matches("<img ").count();
    assert_eq!(img_count, 1, "expected only the sibling ok.png image, got {img_count}");
}

#[test]
fn registry_info_has_no_empty_entries() {
    let reg = droparc_engine::registry_info();
    assert!(reg.len() >= 7);
    for e in reg {
        assert!(!e.inputs.is_empty() && !e.outputs.is_empty(), "empty entry {}", e.id);
    }
}

#[test]
fn shared_targets_intersection_works() {
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("a.png");
    let pdf = d.path().join("b.pdf");
    let common = droparc_engine::shared_targets(&[png, pdf]);
    assert!(common.contains(&"JPG".to_string()));
    assert!(!common.contains(&"TXT".to_string()));
    assert!(!common.contains(&"PNG".to_string()));
}

#[test]
fn image_to_docx_and_doc_to_images() {
    let d = tempfile::tempdir().unwrap();
    let png = d.path().join("pic.png");
    image::RgbaImage::from_pixel(64, 48, image::Rgba([37, 99, 235, 255])).save(&png).unwrap();
    let docx = run(&png, "DOCX");
    assert!(fs::metadata(&docx).unwrap().len() > 200);

    let md = d.path().join("note.md");
    fs::write(&md, MD).unwrap();
    let out_png = run(&md, "PNG");
    assert!(image::open(&out_png).is_ok());
    let out_jpg = run(&md, "JPG");
    assert!(image::open(&out_jpg).is_ok());
}

#[test]
fn imgtools_crop_bg_compress_redact_metadata_edit() {
    use droparc_engine::imgtools;
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("sample.png");
    let mut im = image::RgbaImage::new(80, 60);
    for (x, y, p) in im.enumerate_pixels_mut() {
        *p = image::Rgba([(x * 3) as u8, (y * 4) as u8, 200, 255]);
    }
    im.save(&src).unwrap();

    // Crop
    let cropped = imgtools::crop_image(&src, 10, 10, 40, 30).unwrap();
    assert_eq!(image::open(&cropped).unwrap().width(), 40);
    assert_eq!(image::open(&cropped).unwrap().height(), 30);

    // Add BG
    let bg = imgtools::add_bg_image(
        &src,
        &imgtools::BgOptions {
            colors: [[37, 99, 235], [29, 78, 216], [37, 99, 235], [29, 78, 216]],
            bg_image: None,
            padding: 20,
            radius: 8,
            shadow: 10,
            ratio: "1:1".into(),
        },
    )
    .unwrap();
    let bg_im = image::open(&bg).unwrap();
    assert_eq!(bg_im.width(), bg_im.height());

    // Redact permanently destroys pixels (solid black)
    let red = imgtools::redact_image(
        &src,
        &[imgtools::RedactRect { x: 0, y: 0, w: 20, h: 20, mode: "solid".into() }],
    )
    .unwrap();
    let red_im = image::open(&red).unwrap().to_rgba8();
    assert_eq!(*red_im.get_pixel(5, 5), image::Rgba([0, 0, 0, 255]));

    // Metadata read + strip
    let meta = imgtools::read_metadata(&src).unwrap();
    assert!(!meta.is_empty());
    let clean = imgtools::strip_metadata(&src, None).unwrap();
    assert!(clean.exists());

    // Edit rotate 90 swaps dimensions
    let ed = imgtools::edit_image(
        &src,
        &imgtools::EditOptions {
            rotate_deg: 90,
            flip_h: false,
            flip_v: false,
            resize_w: None,
            resize_h: None,
            brightness: 0,
            contrast: 0.0,
            saturation: 0.0,
        },
    )
    .unwrap();
    let ed_im = image::open(&ed).unwrap();
    assert_eq!(ed_im.width(), 60);
    assert_eq!(ed_im.height(), 80);
}
