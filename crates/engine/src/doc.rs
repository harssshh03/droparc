//! A tiny shared document model. Readers (DOCX, MD, HTML, RTF, EPUB, TXT, PDF text) fill it,
//! writers (PDF, TXT, MD, HTML, EPUB, DOCX) drain it. Everything document-like goes through here.
use crate::util::{b64_encode, esc, Res, ZipOut};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

impl Run {
    pub fn plain(t: impl Into<String>) -> Run {
        Run { text: t.into(), ..Default::default() }
    }
}

#[derive(Clone, Debug)]
pub enum Block {
    Heading(u8, Vec<Run>),
    Para(Vec<Run>),
    /// level (0-based), number (None = bullet)
    Item(u8, Option<usize>, Vec<Run>),
    Code(String),
    Quote(Vec<Run>),
    Table { rows: Vec<Vec<String>>, header: bool },
    /// Raw PNG/JPEG bytes
    Image(Vec<u8>),
    Rule,
    PageBreak,
}

#[derive(Clone, Default, Debug)]
pub struct Doc {
    /// Kept for callers that build a Doc with a title; the writers take the title as an argument.
    #[allow(dead_code)]
    pub title: String,
    pub blocks: Vec<Block>,
}

pub fn runs_text(r: &[Run]) -> String {
    r.iter().map(|x| x.text.as_str()).collect()
}

impl Doc {
    pub fn is_empty(&self) -> bool {
        !self.blocks.iter().any(|b| match b {
            Block::Heading(_, r) | Block::Para(r) | Block::Quote(r) | Block::Item(_, _, r) => !runs_text(r).trim().is_empty(),
            Block::Code(c) => !c.trim().is_empty(),
            Block::Table { rows, .. } => rows.iter().flatten().any(|c| !c.trim().is_empty()),
            Block::Image(_) => true,
            _ => false,
        })
    }

    // ---- TXT ------------------------------------------------------------------------------------------
    pub fn to_txt(&self) -> String {
        let mut out = String::new();
        for b in &self.blocks {
            match b {
                Block::Heading(_, r) | Block::Para(r) | Block::Quote(r) => {
                    out.push_str(&runs_text(r));
                    out.push_str("\n\n");
                }
                Block::Item(l, n, r) => {
                    out.push_str(&"  ".repeat(*l as usize));
                    match n {
                        Some(n) => out.push_str(&format!("{n}. ")),
                        None => out.push_str("- "),
                    }
                    out.push_str(&runs_text(r));
                    out.push('\n');
                }
                Block::Code(c) => {
                    out.push_str(c);
                    out.push_str("\n\n");
                }
                Block::Table { rows, .. } => {
                    for r in rows {
                        out.push_str(&r.join("\t"));
                        out.push('\n');
                    }
                    out.push('\n');
                }
                Block::PageBreak | Block::Rule => out.push_str("\n"),
                Block::Image(_) => {}
            }
        }
        let mut s = out.trim_end().to_string();
        s.push('\n');
        s
    }

    // ---- Markdown ---------------------------------------------------------------------------------------
    pub fn to_md(&self) -> String {
        fn inl(r: &[Run]) -> String {
            let mut s = String::new();
            for x in r {
                let t = x.text.replace('\n', "  \n");
                if t.trim().is_empty() {
                    s.push_str(&t);
                    continue;
                }
                let lead = &t[..t.len() - t.trim_start().len()];
                let trail = &t[t.trim_end().len()..];
                let core = t.trim();
                let wrapped = if x.mono {
                    format!("`{core}`")
                } else {
                    let mut c = core.to_string();
                    if x.bold && x.italic {
                        c = format!("***{c}***");
                    } else if x.bold {
                        c = format!("**{c}**");
                    } else if x.italic {
                        c = format!("*{c}*");
                    }
                    c
                };
                s.push_str(lead);
                s.push_str(&wrapped);
                s.push_str(trail);
            }
            s
        }
        let mut out = String::new();
        let mut prev_item = false;
        for b in &self.blocks {
            let is_item = matches!(b, Block::Item(..));
            if prev_item && !is_item {
                out.push('\n');
            }
            prev_item = is_item;
            match b {
                Block::Heading(l, r) => out.push_str(&format!("{} {}\n\n", "#".repeat((*l).clamp(1, 6) as usize), runs_text(r).trim())),
                Block::Para(r) => out.push_str(&format!("{}\n\n", inl(r).trim())),
                Block::Quote(r) => out.push_str(&format!("> {}\n\n", inl(r).trim().replace('\n', "\n> "))),
                Block::Item(l, n, r) => {
                    let m = match n {
                        Some(n) => format!("{n}."),
                        None => "-".into(),
                    };
                    out.push_str(&format!("{}{} {}\n", "  ".repeat(*l as usize), m, inl(r).trim()));
                }
                Block::Code(c) => out.push_str(&format!("```\n{c}\n```\n\n")),
                Block::Table { rows, .. } => {
                    if let Some(first) = rows.first() {
                        let w = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                        let line = |r: &Vec<String>| {
                            let mut cells: Vec<String> = r.iter().map(|c| c.replace('|', "\\|").replace('\n', " ")).collect();
                            cells.resize(w, String::new());
                            format!("| {} |\n", cells.join(" | "))
                        };
                        out.push_str(&line(first));
                        out.push_str(&format!("|{}\n", " --- |".repeat(w)));
                        for r in &rows[1..] {
                            out.push_str(&line(r));
                        }
                        out.push('\n');
                    }
                }
                Block::Rule => out.push_str("---\n\n"),
                Block::PageBreak | Block::Image(_) => {}
            }
        }
        let mut s = out.trim_end().to_string();
        s.push('\n');
        s
    }

    // ---- HTML / XHTML (also used for EPUB) ----------------------------------------------------------------
    /// `img_src(i, bytes)` decides what goes in `src` for the i-th image.
    pub fn body_html(&self, mut img_src: impl FnMut(usize, &[u8]) -> String) -> String {
        fn inl(r: &[Run]) -> String {
            let mut s = String::new();
            for x in r {
                let mut t = esc(&x.text).replace('\n', "<br/>");
                if x.mono {
                    t = format!("<code>{t}</code>");
                }
                if x.italic {
                    t = format!("<em>{t}</em>");
                }
                if x.bold {
                    t = format!("<strong>{t}</strong>");
                }
                s.push_str(&t);
            }
            s
        }
        let mut out = String::new();
        let mut open_list: Option<bool> = None; // Some(ordered)
        let mut img_n = 0;
        for b in &self.blocks {
            if !matches!(b, Block::Item(..)) {
                if let Some(o) = open_list.take() {
                    out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
                }
            }
            match b {
                Block::Heading(l, r) => {
                    let l = (*l).clamp(1, 6);
                    out.push_str(&format!("<h{l}>{}</h{l}>\n", inl(r)));
                }
                Block::Para(r) => out.push_str(&format!("<p>{}</p>\n", inl(r))),
                Block::Quote(r) => out.push_str(&format!("<blockquote><p>{}</p></blockquote>\n", inl(r))),
                Block::Item(_, n, r) => {
                    let ordered = n.is_some();
                    if open_list != Some(ordered) {
                        if let Some(o) = open_list {
                            out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
                        }
                        out.push_str(if ordered { "<ol>\n" } else { "<ul>\n" });
                        open_list = Some(ordered);
                    }
                    out.push_str(&format!("<li>{}</li>\n", inl(r)));
                }
                Block::Code(c) => out.push_str(&format!("<pre><code>{}</code></pre>\n", esc(c))),
                Block::Table { rows, header } => {
                    out.push_str("<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\">\n");
                    for (i, r) in rows.iter().enumerate() {
                        out.push_str("<tr>");
                        let tag = if *header && i == 0 { "th" } else { "td" };
                        for c in r {
                            out.push_str(&format!("<{tag}>{}</{tag}>", esc(c).replace('\n', "<br/>")));
                        }
                        out.push_str("</tr>\n");
                    }
                    out.push_str("</table>\n");
                }
                Block::Image(bytes) => {
                    out.push_str(&format!("<p><img alt=\"\" src=\"{}\" style=\"max-width:100%\"/></p>\n", img_src(img_n, bytes)));
                    img_n += 1;
                }
                Block::Rule => out.push_str("<hr/>\n"),
                Block::PageBreak => {}
            }
        }
        if let Some(o) = open_list {
            out.push_str(if o { "</ol>\n" } else { "</ul>\n" });
        }
        out
    }

    pub fn to_html(&self, title: &str) -> String {
        let body = self.body_html(|_, b| format!("data:{};base64,{}", mime_of(b), b64_encode(b)));
        format!(
            "<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title>\n<style>body{{font-family:Segoe UI,Arial,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem;line-height:1.55;color:#111}}pre{{background:#f4f4f4;padding:.8rem;overflow:auto}}table{{border-collapse:collapse}}blockquote{{border-left:3px solid #ccc;margin-left:0;padding-left:1rem;color:#444}}</style></head>\n<body>\n{body}</body></html>\n",
            esc(title)
        )
    }

    // ---- EPUB -------------------------------------------------------------------------------------------
    pub fn to_epub(&self, title: &str) -> Res<Vec<u8>> {
        let mut imgs: Vec<(String, Vec<u8>, &'static str)> = Vec::new();
        let body = self.body_html(|i, b| {
            let ext = if mime_of(b) == "image/png" { "png" } else { "jpg" };
            let name = format!("images/img{i}.{ext}");
            imgs.push((name.clone(), b.to_vec(), mime_of(b)));
            name
        });
        let t = esc(title);
        let uid = format!("urn:droparc:{:x}", title.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)));
        let mut z = ZipOut::new();
        z.add_stored("mimetype", b"application/epub+zip")?;
        z.add("META-INF/container.xml", br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#)?;
        let mut manifest = String::from("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"c1\" href=\"chapter1.xhtml\" media-type=\"application/xhtml+xml\"/>");
        for (i, (n, _, m)) in imgs.iter().enumerate() {
            manifest.push_str(&format!("<item id=\"i{i}\" href=\"{n}\" media-type=\"{m}\"/>"));
        }
        let opf = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"uid\">{uid}</dc:identifier><dc:title>{t}</dc:title><dc:language>en</dc:language><meta property=\"dcterms:modified\">2026-01-01T00:00:00Z</meta></metadata><manifest>{manifest}</manifest><spine><itemref idref=\"c1\"/></spine></package>");
        z.add("OEBPS/content.opf", opf.as_bytes())?;
        z.add("OEBPS/nav.xhtml", format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>{t}</title></head><body><nav epub:type=\"toc\"><ol><li><a href=\"chapter1.xhtml\">{t}</a></li></ol></nav></body></html>").as_bytes())?;
        z.add("OEBPS/chapter1.xhtml", format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>{t}</title><style>pre{{white-space:pre-wrap}}table{{border-collapse:collapse}}</style></head><body>\n{body}</body></html>").as_bytes())?;
        for (n, b, _) in &imgs {
            z.add(&format!("OEBPS/{n}"), b)?;
        }
        z.finish()
    }

    // ---- DOCX -------------------------------------------------------------------------------------------
    pub fn to_docx(&self) -> Res<Vec<u8>> {
        fn runs_xml(r: &[Run], base_bold: bool) -> String {
            let mut s = String::new();
            for x in r {
                for (i, line) in x.text.split('\n').enumerate() {
                    if i > 0 {
                        s.push_str("<w:r><w:br/></w:r>");
                    }
                    if line.is_empty() {
                        continue;
                    }
                    let mut pr = String::new();
                    if x.bold || base_bold {
                        pr.push_str("<w:b/>");
                    }
                    if x.italic {
                        pr.push_str("<w:i/>");
                    }
                    if x.mono {
                        pr.push_str("<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/>");
                    }
                    s.push_str(&format!("<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>", if pr.is_empty() { String::new() } else { format!("<w:rPr>{pr}</w:rPr>") }, esc(line)));
                }
            }
            s
        }
        let mut body = String::new();
        let mut media: Vec<(String, Vec<u8>)> = Vec::new();
        for b in &self.blocks {
            match b {
                Block::Heading(l, r) => body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Heading{}\"/></w:pPr>{}</w:p>", (*l).clamp(1, 6), runs_xml(r, false))),
                Block::Para(r) => body.push_str(&format!("<w:p>{}</w:p>", runs_xml(r, false))),
                Block::Quote(r) => body.push_str(&format!("<w:p><w:pPr><w:ind w:left=\"720\"/></w:pPr>{}</w:p>", runs_xml(r, false))),
                Block::Item(l, n, r) => {
                    let m = match n {
                        Some(n) => format!("{n}.\u{a0}"),
                        None => "\u{2022}\u{a0}".into(),
                    };
                    body.push_str(&format!("<w:p><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{m}</w:t></w:r>{}</w:p>", 720 + 360 * *l as i32, runs_xml(r, false)));
                }
                Block::Code(c) => {
                    for line in c.split('\n') {
                        body.push_str(&format!("<w:p><w:pPr><w:spacing w:after=\"0\"/></w:pPr>{}</w:p>", runs_xml(&[Run { text: line.into(), mono: true, ..Default::default() }], false)));
                    }
                }
                Block::Table { rows, header } => {
                    body.push_str("<w:tbl><w:tblPr><w:tblBorders>");
                    for e in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                        body.push_str(&format!("<w:{e} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"999999\"/>"));
                    }
                    body.push_str("</w:tblBorders></w:tblPr>");
                    for (i, r) in rows.iter().enumerate() {
                        body.push_str("<w:tr>");
                        for c in r {
                            body.push_str(&format!("<w:tc><w:p>{}</w:p></w:tc>", runs_xml(&[Run::plain(c.clone())], *header && i == 0)));
                        }
                        if r.is_empty() {
                            body.push_str("<w:tc><w:p/></w:tc>");
                        }
                        body.push_str("</w:tr>");
                    }
                    body.push_str("</w:tbl><w:p/>");
                }
                Block::Image(bytes) => {
                    if let Ok(img) = image::load_from_memory(bytes) {
                        let (w, h) = (img.width().max(1) as f64, img.height().max(1) as f64);
                        let maxw = 6.0 * 914400.0;
                        let cx = (w * 9525.0).min(maxw);
                        let cy = cx * h / w;
                        let n = media.len() + 1;
                        let ext = if mime_of(bytes) == "image/png" { "png" } else { "jpg" };
                        media.push((format!("image{n}.{ext}"), bytes.clone()));
                        body.push_str(&format!("<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx:.0}\" cy=\"{cy:.0}\"/><wp:docPr id=\"{n}\" name=\"Picture {n}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"image{n}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx:.0}\" cy=\"{cy:.0}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"));
                    }
                }
                Block::Rule => body.push_str("<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"999999\"/></w:pBdr></w:pPr></w:p>"),
                Block::PageBreak => body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"),
            }
        }
        let ns = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"";
        let document = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document {ns}><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>");
        let mut styles = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\" w:eastAsia=\"Calibri\"/><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>");
        for (i, sz) in [40, 32, 28, 26, 24, 22].iter().enumerate() {
            let n = i + 1;
            styles.push_str(&format!("<w:style w:type=\"paragraph\" w:styleId=\"Heading{n}\"><w:name w:val=\"heading {n}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/><w:outlineLvl w:val=\"{i}\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"{sz}\"/></w:rPr></w:style>"));
        }
        styles.push_str("</w:styles>");
        let mut rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>");
        for (i, (n, _)) in media.iter().enumerate() {
            rels.push_str(&format!("<Relationship Id=\"rIdImg{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/{n}\"/>", i + 1));
        }
        rels.push_str("</Relationships>");
        let mut z = ZipOut::new();
        z.add("[Content_Types].xml", b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>")?;
        z.add("_rels/.rels", b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>")?;
        z.add("word/document.xml", document.as_bytes())?;
        z.add("word/styles.xml", styles.as_bytes())?;
        z.add("word/_rels/document.xml.rels", rels.as_bytes())?;
        for (n, b) in &media {
            z.add_stored(&format!("word/media/{n}"), b)?;
        }
        z.finish()
    }
}

pub fn mime_of(b: &[u8]) -> &'static str {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" }
}
