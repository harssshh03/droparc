//! Readers: TXT, Markdown, HTML, RTF, DOCX and EPUB are turned into the shared `Doc` model.
use std::collections::HashMap;
use std::path::Path;

use ego_tree::NodeRef;
use scraper::{ElementRef, Html, Node};

use crate::doc::{Block, Doc, Run};
use crate::util::{b64_decode, decode_text, join_zip_path, percent_decode, zip_entry, zip_open, zip_text, Res};

/// PNG/JPEG bytes ready for the Doc model; other raster formats are re-encoded as PNG. None if undecodable.
pub fn usable_image(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8]) {
        return Some(bytes);
    }
    let img = image::load_from_memory(&bytes).ok()?;
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

// ---- TXT ----------------------------------------------------------------------------------------------------

pub fn read_txt(text: &str, title: &str) -> Doc {
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    let mut para: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, doc: &mut Doc| {
        if !para.is_empty() {
            doc.blocks.push(Block::Para(vec![Run::plain(para.join("\n"))]));
            para.clear();
        }
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&mut para, &mut doc);
        } else {
            para.push(line.trim_end());
        }
    }
    flush(&mut para, &mut doc);
    doc
}

// ---- Markdown -----------------------------------------------------------------------------------------------

pub fn read_md(text: &str, title: &str, base: Option<&Path>) -> Doc {
    use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let (mut runs, mut bold, mut italic): (Vec<Run>, u32, u32) = (Vec::new(), 0, 0);
    let mut lists: Vec<Option<usize>> = Vec::new();
    let mut in_item = 0u32;
    let mut quote = 0u32;
    let mut code: Option<String> = None;
    let mut heading: Option<u8> = None;
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();

    fn flush(runs: &mut Vec<Run>, doc: &mut Doc, as_item: Option<(u8, Option<usize>)>, quote: bool) {
        if runs.iter().all(|r| r.text.trim().is_empty()) {
            runs.clear();
            return;
        }
        let r = std::mem::take(runs);
        doc.blocks.push(match (as_item, quote) {
            (Some((l, n)), _) => Block::Item(l, n, r),
            (None, true) => Block::Quote(r),
            _ => Block::Para(r),
        });
    }

    for ev in Parser::new_ext(text, opts) {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                flush(&mut runs, &mut doc, None, false);
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                let r = std::mem::take(&mut runs);
                if let Some(l) = heading.take() {
                    doc.blocks.push(Block::Heading(l, r));
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                flush(&mut runs, &mut doc, None, false);
                quote += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush(&mut runs, &mut doc, None, true);
                quote = quote.saturating_sub(1);
            }
            Event::Start(Tag::List(start)) => {
                if in_item > 0 {
                    let n = lists.last().copied().flatten().map(|n| n.saturating_sub(1));
                    flush(&mut runs, &mut doc, Some((lists.len().saturating_sub(1) as u8, n)), false);
                }
                lists.push(start.map(|s| s as usize));
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                in_item += 1;
            }
            Event::End(TagEnd::Item) => {
                let n = lists.last_mut().and_then(|x| x.as_mut()).map(|c| {
                    let v = *c;
                    *c += 1;
                    v
                });
                flush(&mut runs, &mut doc, Some((lists.len().saturating_sub(1) as u8, n)), false);
                in_item = in_item.saturating_sub(1);
            }
            Event::End(TagEnd::Paragraph) => {
                if in_item > 0 {
                    // loose list item: the paragraph is the item's text
                    let n = lists.last().copied().flatten();
                    flush(&mut runs, &mut doc, Some((lists.len().saturating_sub(1) as u8, n)), false);
                } else {
                    flush(&mut runs, &mut doc, None, quote > 0);
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let _ = matches!(kind, CodeBlockKind::Fenced(_));
                flush(&mut runs, &mut doc, None, false);
                code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(c) = code.take() {
                    doc.blocks.push(Block::Code(c.trim_end_matches('\n').to_string()));
                }
            }
            Event::Start(Tag::Table(_)) => {
                flush(&mut runs, &mut doc, None, false);
                table = Some(Vec::new());
            }
            Event::End(TagEnd::Table) => {
                if let Some(rows) = table.take() {
                    doc.blocks.push(Block::Table { rows, header: true });
                }
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => row.clear(),
            Event::End(TagEnd::TableHead) | Event::End(TagEnd::TableRow) => {
                if let Some(t) = &mut table {
                    t.push(std::mem::take(&mut row));
                }
            }
            Event::Start(Tag::TableCell) => cell.clear(),
            Event::End(TagEnd::TableCell) => row.push(std::mem::take(&mut cell)),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Image { dest_url, .. }) => {
                if let Some(b) = base.and_then(|b| load_local_image(b, &dest_url)) {
                    flush(&mut runs, &mut doc, None, quote > 0);
                    doc.blocks.push(Block::Image(b));
                }
            }
            Event::Text(t) => {
                if let Some(c) = &mut code {
                    c.push_str(&t);
                } else if table.is_some() {
                    cell.push_str(&t);
                } else {
                    runs.push(Run { text: t.to_string(), bold: bold > 0, italic: italic > 0, mono: false });
                }
            }
            Event::Code(t) => {
                if table.is_some() {
                    cell.push_str(&t);
                } else {
                    runs.push(Run { text: t.to_string(), bold: bold > 0, italic: italic > 0, mono: true });
                }
            }
            Event::SoftBreak => {
                if table.is_some() {
                    cell.push(' ');
                } else {
                    runs.push(Run::plain(" "));
                }
            }
            Event::HardBreak => runs.push(Run::plain("\n")),
            Event::Rule => doc.blocks.push(Block::Rule),
            _ => {}
        }
    }
    flush(&mut runs, &mut doc, None, false);
    doc
}

fn load_local_image(base: &Path, url: &str) -> Option<Vec<u8>> {
    let p = crate::util::safe_local_path(base, url)?;
    usable_image(std::fs::read(p).ok()?)
}

// ---- HTML ---------------------------------------------------------------------------------------------------

pub type ImgResolver<'a> = &'a mut dyn FnMut(&str) -> Option<Vec<u8>>;

struct H<'a> {
    doc: Doc,
    runs: Vec<Run>,
    bold: u32,
    italic: u32,
    mono: u32,
    quote: u32,
    lists: Vec<Option<usize>>,
    li: Vec<()>,
    res: ImgResolver<'a>,
}

impl<'a> H<'a> {
    fn flush(&mut self) {
        let mut runs = std::mem::take(&mut self.runs);
        // trim the paragraph edges
        if let Some(f) = runs.first_mut() {
            f.text = f.text.trim_start().to_string();
        }
        if let Some(l) = runs.last_mut() {
            l.text = l.text.trim_end().to_string();
        }
        runs.retain(|r| !r.text.is_empty());
        if runs.is_empty() {
            return;
        }
        if !self.li.is_empty() {
            let lvl = self.lists.len().saturating_sub(1) as u8;
            let num = self.lists.last_mut().and_then(|x| x.as_mut()).map(|c| {
                let v = *c;
                *c += 1;
                v
            });
            self.doc.blocks.push(Block::Item(lvl, num, runs));
        } else if self.quote > 0 {
            self.doc.blocks.push(Block::Quote(runs));
        } else {
            self.doc.blocks.push(Block::Para(runs));
        }
    }

    fn add_text(&mut self, t: &str, pre: bool) {
        let text = if pre {
            t.to_string()
        } else {
            let mut s = String::with_capacity(t.len());
            let mut last_space = self.runs.last().map(|r| r.text.ends_with(' ') || r.text.ends_with('\n')).unwrap_or(true);
            for c in t.chars() {
                if c.is_whitespace() && c != '\u{a0}' {
                    if !last_space {
                        s.push(' ');
                    }
                    last_space = true;
                } else {
                    s.push(c);
                    last_space = false;
                }
            }
            s
        };
        if text.is_empty() {
            return;
        }
        self.runs.push(Run { text, bold: self.bold > 0, italic: self.italic > 0, mono: self.mono > 0 });
    }

    fn text_of(n: NodeRef<Node>) -> String {
        let mut s = String::new();
        for d in n.descendants() {
            if let Node::Text(t) = d.value() {
                s.push_str(t);
            }
        }
        s
    }

    fn walk_children(&mut self, n: NodeRef<Node>) {
        for c in n.children() {
            self.walk(c);
        }
    }

    fn walk(&mut self, n: NodeRef<Node>) {
        match n.value() {
            Node::Text(t) => self.add_text(t, false),
            Node::Element(e) => {
                let name = e.name().to_ascii_lowercase();
                match name.as_str() {
                    "script" | "style" | "head" | "title" | "noscript" | "svg" | "template" => {}
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        self.flush();
                        self.bold += 1;
                        self.walk_children(n);
                        self.bold -= 1;
                        let mut runs = std::mem::take(&mut self.runs);
                        for r in &mut runs {
                            r.bold = false;
                        }
                        let lvl = name.as_bytes()[1] - b'0';
                        let text: String = runs.iter().map(|r| r.text.as_str()).collect();
                        if !text.trim().is_empty() {
                            let mut runs = runs;
                            if let Some(f) = runs.first_mut() {
                                f.text = f.text.trim_start().to_string();
                            }
                            if let Some(l) = runs.last_mut() {
                                l.text = l.text.trim_end().to_string();
                            }
                            self.doc.blocks.push(Block::Heading(lvl, runs));
                        }
                    }
                    "p" | "div" | "section" | "article" | "main" | "header" | "footer" | "figure" | "figcaption" | "dd" | "dt" | "address" | "nav" | "aside" | "center" | "body" | "html" | "form" => {
                        self.flush();
                        self.walk_children(n);
                        self.flush();
                    }
                    "br" => self.runs.push(Run::plain("\n")),
                    "b" | "strong" => {
                        self.bold += 1;
                        self.walk_children(n);
                        self.bold -= 1;
                    }
                    "i" | "em" | "cite" | "dfn" | "var" => {
                        self.italic += 1;
                        self.walk_children(n);
                        self.italic -= 1;
                    }
                    "code" | "kbd" | "samp" | "tt" => {
                        self.mono += 1;
                        self.walk_children(n);
                        self.mono -= 1;
                    }
                    "ul" | "ol" => {
                        self.flush();
                        let start = if name == "ol" { Some(e.attr("start").and_then(|s| s.parse().ok()).unwrap_or(1)) } else { None };
                        self.lists.push(start);
                        let saved_li = std::mem::take(&mut self.li);
                        self.walk_children(n);
                        self.li = saved_li;
                        self.lists.pop();
                    }
                    "li" => {
                        self.flush();
                        self.li.push(());
                        if self.lists.is_empty() {
                            self.lists.push(None);
                        }
                        self.walk_children(n);
                        self.flush();
                        self.li.pop();
                    }
                    "pre" => {
                        self.flush();
                        let t = Self::text_of(n);
                        if !t.trim().is_empty() {
                            self.doc.blocks.push(Block::Code(t.trim_matches('\n').to_string()));
                        }
                    }
                    "blockquote" => {
                        self.flush();
                        self.quote += 1;
                        self.walk_children(n);
                        self.flush();
                        self.quote -= 1;
                    }
                    "hr" => {
                        self.flush();
                        self.doc.blocks.push(Block::Rule);
                    }
                    "table" => {
                        self.flush();
                        let mut rows: Vec<Vec<String>> = Vec::new();
                        let mut header = false;
                        for d in n.descendants() {
                            if let Node::Element(te) = d.value() {
                                if te.name().eq_ignore_ascii_case("tr") {
                                    let mut cells = Vec::new();
                                    let mut has_th = false;
                                    for c in d.children() {
                                        if let Node::Element(ce) = c.value() {
                                            let cn = ce.name().to_ascii_lowercase();
                                            if cn == "td" || cn == "th" {
                                                has_th |= cn == "th";
                                                let t = Self::text_of(c);
                                                cells.push(t.split_whitespace().collect::<Vec<_>>().join(" "));
                                            }
                                        }
                                    }
                                    if rows.is_empty() {
                                        header = has_th;
                                    }
                                    if !cells.is_empty() {
                                        rows.push(cells);
                                    }
                                }
                            }
                        }
                        if !rows.is_empty() {
                            self.doc.blocks.push(Block::Table { rows, header });
                        }
                    }
                    "img" => {
                        if let Some(src) = e.attr("src") {
                            let bytes = if let Some(rest) = src.strip_prefix("data:") {
                                rest.split_once("base64,").and_then(|(_, b)| b64_decode(b))
                            } else {
                                (self.res)(src)
                            };
                            if let Some(b) = bytes.and_then(usable_image) {
                                self.flush();
                                self.doc.blocks.push(Block::Image(b));
                            }
                        }
                    }
                    _ => self.walk_children(n),
                }
            }
            Node::Document | Node::Fragment => self.walk_children(n),
            _ => {}
        }
    }
}

pub fn read_html(src: &str, title: &str, res: ImgResolver) -> Doc {
    let html = Html::parse_document(src);
    let mut doc_title = title.to_string();
    if let Ok(sel) = scraper::Selector::parse("title") {
        if let Some(t) = html.select(&sel).next() {
            let t = t.text().collect::<String>();
            if !t.trim().is_empty() {
                doc_title = t.trim().to_string();
            }
        }
    }
    let mut h = H { doc: Doc { title: doc_title, blocks: Vec::new() }, runs: Vec::new(), bold: 0, italic: 0, mono: 0, quote: 0, lists: Vec::new(), li: Vec::new(), res };
    let root: ElementRef = html.root_element();
    h.walk(*root);
    h.flush();
    h.doc
}

// ---- RTF ----------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct RtfState {
    bold: bool,
    italic: bool,
    skip: bool,
    uc: u32,
}

pub fn read_rtf(bytes: &[u8], title: &str) -> Res<Doc> {
    if !bytes.starts_with(b"{\\rtf") {
        return Err("This doesn't look like an RTF file".into());
    }
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    let mut runs: Vec<Run> = Vec::new();
    let mut cur = String::new();
    let mut stack: Vec<RtfState> = Vec::new();
    let mut st = RtfState { uc: 1, ..Default::default() };
    let mut cp: &'static encoding_rs::Encoding = encoding_rs::WINDOWS_1252;
    let mut skip_chars = 0u32;
    let mut i = 0;
    let n = bytes.len();

    fn push_cur(runs: &mut Vec<Run>, cur: &mut String, st: &RtfState) {
        if !cur.is_empty() {
            runs.push(Run { text: std::mem::take(cur), bold: st.bold, italic: st.italic, mono: false });
        }
    }
    fn end_para(runs: &mut Vec<Run>, doc: &mut Doc) {
        if runs.iter().any(|r| !r.text.trim().is_empty()) {
            doc.blocks.push(Block::Para(std::mem::take(runs)));
        } else {
            runs.clear();
        }
    }

    while i < n {
        let c = bytes[i];
        match c {
            b'{' => {
                push_cur(&mut runs, &mut cur, &st);
                stack.push(st);
                i += 1;
            }
            b'}' => {
                push_cur(&mut runs, &mut cur, &st);
                if let Some(s) = stack.pop() {
                    st = s;
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= n {
                    break;
                }
                let d = bytes[i];
                if d == b'\'' {
                    let hex = std::str::from_utf8(bytes.get(i + 1..i + 3).unwrap_or(b"")).unwrap_or("");
                    i += 3;
                    if skip_chars > 0 {
                        skip_chars -= 1;
                    } else if !st.skip {
                        if let Ok(v) = u8::from_str_radix(hex, 16) {
                            let one = [v];
                            let (s, _, _) = cp.decode(&one);
                            cur.push_str(&s);
                        }
                    }
                } else if d.is_ascii_alphabetic() {
                    let start = i;
                    while i < n && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&bytes[start..i]).unwrap_or("");
                    let (mut neg, mut num, mut has_num) = (false, 0i64, false);
                    if i < n && bytes[i] == b'-' {
                        neg = true;
                        i += 1;
                    }
                    while i < n && bytes[i].is_ascii_digit() {
                        num = num * 10 + (bytes[i] - b'0') as i64;
                        has_num = true;
                        i += 1;
                    }
                    if i < n && bytes[i] == b' ' {
                        i += 1;
                    }
                    let val = if neg { -num } else { num };
                    match word {
                        "par" | "sect" | "page" => {
                            push_cur(&mut runs, &mut cur, &st);
                            if !st.skip {
                                end_para(&mut runs, &mut doc);
                            }
                        }
                        "line" => {
                            if !st.skip {
                                cur.push('\n');
                            }
                        }
                        "tab" => {
                            if !st.skip {
                                cur.push('\t');
                            }
                        }
                        "emdash" => cur.push('\u{2014}'),
                        "endash" => cur.push('\u{2013}'),
                        "bullet" => cur.push('\u{2022}'),
                        "lquote" => cur.push('\u{2018}'),
                        "rquote" => cur.push('\u{2019}'),
                        "ldblquote" => cur.push('\u{201C}'),
                        "rdblquote" => cur.push('\u{201D}'),
                        "b" => {
                            push_cur(&mut runs, &mut cur, &st);
                            st.bold = !has_num || val != 0;
                        }
                        "i" => {
                            push_cur(&mut runs, &mut cur, &st);
                            st.italic = !has_num || val != 0;
                        }
                        "uc" => st.uc = val.max(0) as u32,
                        "u" => {
                            if !st.skip {
                                let code = if val < 0 { (val + 65536) as u32 } else { val as u32 };
                                if let Some(ch) = char::from_u32(code) {
                                    cur.push(ch);
                                }
                            }
                            skip_chars = st.uc;
                        }
                        "ansicpg" => {
                            if let Some(e) = encoding_rs::Encoding::for_label(format!("windows-{val}").as_bytes()) {
                                cp = e;
                            }
                        }
                        "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header" | "footer" | "headerl" | "headerr" | "footerl" | "footerr" | "footnote" | "listtable" | "listoverridetable" | "listtext" | "pntext" | "pntxta" | "pntxtb" | "generator" | "themedata" | "colorschememapping" | "latentstyles" | "datastore" | "rsidtbl" | "object" | "fldinst" | "bkmkstart" | "bkmkend" | "xmlnstbl" => {
                            st.skip = true;
                        }
                        _ => {}
                    }
                } else {
                    i += 1;
                    match d {
                        b'\\' | b'{' | b'}' => {
                            if !st.skip && skip_chars == 0 {
                                cur.push(d as char);
                            }
                        }
                        b'~' => cur.push('\u{a0}'),
                        b'-' | b'_' => cur.push('-'),
                        b'*' => st.skip = true,
                        b'\n' | b'\r' => {
                            push_cur(&mut runs, &mut cur, &st);
                            end_para(&mut runs, &mut doc);
                        }
                        _ => {}
                    }
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                if skip_chars > 0 {
                    skip_chars -= 1;
                } else if !st.skip {
                    // Plain text byte: decode lazily using the code page (ASCII is the common case).
                    if c < 0x80 {
                        cur.push(c as char);
                    } else {
                        let one = [c];
                        let (s, _, _) = cp.decode(&one);
                        cur.push_str(&s);
                    }
                }
                i += 1;
            }
        }
    }
    push_cur(&mut runs, &mut cur, &st);
    end_para(&mut runs, &mut doc);
    if doc.blocks.is_empty() {
        return Err("No readable text found in this RTF file".into());
    }
    Ok(doc)
}

// ---- DOCX ---------------------------------------------------------------------------------------------------

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn wn<'a, 'b>(n: roxmltree::Node<'a, 'b>, name: &str) -> Option<roxmltree::Node<'a, 'b>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == name && c.tag_name().namespace() == Some(W))
}

fn wattr<'a>(n: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name && (a.namespace() == Some(W) || a.namespace().is_none())).map(|a| a.value())
}

fn on(n: Option<roxmltree::Node>) -> bool {
    match n {
        None => false,
        Some(n) => !matches!(wattr(n, "val"), Some("0") | Some("false") | Some("off")),
    }
}

struct DocxCtx {
    styles: HashMap<String, String>,    // styleId -> lowercase name
    based: HashMap<String, String>,     // styleId -> basedOn
    num_fmt: HashMap<(String, u8), String>, // (numId, ilvl) -> numFmt
    rels: HashMap<String, String>,      // rId -> target
    counters: HashMap<(String, u8), usize>,
}

impl DocxCtx {
    fn heading_level(&self, style: &str) -> Option<u8> {
        let mut id = style.to_string();
        for _ in 0..6 {
            let name = self.styles.get(&id).cloned().unwrap_or_else(|| id.to_lowercase());
            let name = name.to_lowercase();
            if name == "title" {
                return Some(1);
            }
            if let Some(rest) = name.strip_prefix("heading") {
                if let Ok(n) = rest.trim().parse::<u8>() {
                    return Some(n.clamp(1, 6));
                }
            }
            match self.based.get(&id) {
                Some(b) => id = b.clone(),
                None => break,
            }
        }
        None
    }
}

fn docx_runs(p: roxmltree::Node, ctx: &DocxCtx, z: &mut crate::util::Zip, images: &mut Vec<Vec<u8>>, page_break: &mut bool) -> Vec<Run> {
    let mut out = Vec::new();
    for c in p.children().filter(|c| c.is_element()) {
        let tag = c.tag_name().name();
        match tag {
            "r" => {
                let rpr = wn(c, "rPr");
                let bold = on(rpr.and_then(|r| wn(r, "b")));
                let italic = on(rpr.and_then(|r| wn(r, "i")));
                let mono = rpr
                    .and_then(|r| wn(r, "rFonts"))
                    .and_then(|f| wattr(f, "ascii"))
                    .map(|f| matches!(f.to_lowercase().as_str(), "consolas" | "courier new" | "courier" | "lucida console" | "cascadia code" | "cascadia mono"))
                    .unwrap_or(false);
                let mut text = String::new();
                for rc in c.children().filter(|x| x.is_element()) {
                    match rc.tag_name().name() {
                        "t" => text.push_str(rc.text().unwrap_or("")),
                        "tab" => text.push('\t'),
                        "br" | "cr" => {
                            if wattr(rc, "type") == Some("page") {
                                *page_break = true;
                            } else {
                                text.push('\n');
                            }
                        }
                        "noBreakHyphen" => text.push('-'),
                        "drawing" | "pict" | "object" => {
                            for d in rc.descendants().filter(|d| d.is_element()) {
                                let nm = d.tag_name().name();
                                let rid = if nm == "blip" {
                                    d.attributes().find(|a| a.name() == "embed").map(|a| a.value())
                                } else if nm == "imagedata" {
                                    d.attributes().find(|a| a.name() == "id").map(|a| a.value())
                                } else {
                                    None
                                };
                                if let Some(rid) = rid {
                                    if let Some(t) = ctx.rels.get(rid) {
                                        let path = join_zip_path("word", t);
                                        if let Some(b) = zip_entry(z, &path).and_then(usable_image) {
                                            images.push(b);
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if !text.is_empty() {
                    out.push(Run { text, bold, italic, mono });
                }
            }
            "hyperlink" | "smartTag" | "ins" | "sdt" | "sdtContent" | "fldSimple" | "customXml" => {
                out.extend(docx_runs(c, ctx, z, images, page_break));
            }
            _ => {}
        }
    }
    out
}

fn docx_para(p: roxmltree::Node, ctx: &mut DocxCtx, z: &mut crate::util::Zip, doc: &mut Doc) {
    let ppr = wn(p, "pPr");
    let style = ppr.and_then(|x| wn(x, "pStyle")).and_then(|s| wattr(s, "val")).unwrap_or("").to_string();
    let mut page_break = ppr.and_then(|x| wn(x, "pageBreakBefore")).is_some();
    if page_break {
        doc.blocks.push(Block::PageBreak);
        page_break = false;
    }
    let mut images = Vec::new();
    let mut runs = docx_runs(p, ctx, z, &mut images, &mut page_break);
    let heading = if style.is_empty() { None } else { ctx.heading_level(&style) };
    let numpr = ppr.and_then(|x| wn(x, "numPr"));
    let has_text = runs.iter().any(|r| !r.text.trim().is_empty());
    if has_text {
        if let Some(l) = heading {
            for r in &mut runs {
                r.bold = false;
            }
            doc.blocks.push(Block::Heading(l, runs));
        } else if let Some(np) = numpr.filter(|np| wn(*np, "numId").and_then(|n| wattr(n, "val")) != Some("0")) {
            let ilvl: u8 = wn(np, "ilvl").and_then(|n| wattr(n, "val")).and_then(|v| v.parse().ok()).unwrap_or(0);
            let num_id = wn(np, "numId").and_then(|n| wattr(n, "val")).unwrap_or("0").to_string();
            let fmt = ctx.num_fmt.get(&(num_id.clone(), ilvl)).cloned().unwrap_or_else(|| "bullet".into());
            let number = if fmt == "bullet" || fmt == "none" {
                None
            } else {
                ctx.counters.retain(|(n, l), _| !(n == &num_id && *l > ilvl));
                let c = ctx.counters.entry((num_id, ilvl)).or_insert(0);
                *c += 1;
                Some(*c)
            };
            doc.blocks.push(Block::Item(ilvl, number, runs));
        } else if style.eq_ignore_ascii_case("quote") || style.eq_ignore_ascii_case("intensequote") {
            doc.blocks.push(Block::Quote(runs));
        } else if !runs.is_empty() && runs.iter().all(|r| r.mono) {
            doc.blocks.push(Block::Code(runs.iter().map(|r| r.text.as_str()).collect()));
        } else {
            doc.blocks.push(Block::Para(runs));
        }
    }
    for img in images {
        doc.blocks.push(Block::Image(img));
    }
    if page_break {
        doc.blocks.push(Block::PageBreak);
    }
}

fn docx_cell_text(tc: roxmltree::Node, ctx: &DocxCtx, z: &mut crate::util::Zip) -> String {
    let mut parts = Vec::new();
    for p in tc.children().filter(|c| c.is_element() && c.tag_name().name() == "p") {
        let (mut imgs, mut pb) = (Vec::new(), false);
        let runs = docx_runs(p, ctx, z, &mut imgs, &mut pb);
        parts.push(runs.iter().map(|r| r.text.as_str()).collect::<String>());
    }
    parts.join("\n")
}

fn docx_body(body: roxmltree::Node, ctx: &mut DocxCtx, z: &mut crate::util::Zip, doc: &mut Doc) {
    for c in body.children().filter(|c| c.is_element()) {
        match c.tag_name().name() {
            "p" => docx_para(c, ctx, z, doc),
            "tbl" => {
                let mut rows = Vec::new();
                let mut header = false;
                for (ri, tr) in c.children().filter(|x| x.is_element() && x.tag_name().name() == "tr").enumerate() {
                    if ri == 0 {
                        header = wn(tr, "trPr").and_then(|p| wn(p, "tblHeader")).is_some();
                    }
                    let cells: Vec<String> = tr.children().filter(|x| x.is_element() && x.tag_name().name() == "tc").map(|tc| docx_cell_text(tc, ctx, z)).collect();
                    if !cells.is_empty() {
                        rows.push(cells);
                    }
                }
                if !rows.is_empty() {
                    doc.blocks.push(Block::Table { rows, header });
                }
            }
            "sdt" => {
                if let Some(content) = wn(c, "sdtContent") {
                    docx_body(content, ctx, z, doc);
                }
            }
            _ => {}
        }
    }
}

pub fn read_docx(bytes: Vec<u8>, title: &str) -> Res<Doc> {
    let mut z = zip_open(bytes)?;
    let main = zip_text(&mut z, "word/document.xml").ok_or("This isn't a valid .docx (word/document.xml is missing)")?;
    let mut ctx = DocxCtx { styles: HashMap::new(), based: HashMap::new(), num_fmt: HashMap::new(), rels: HashMap::new(), counters: HashMap::new() };

    if let Some(s) = zip_text(&mut z, "word/styles.xml") {
        if let Ok(x) = roxmltree::Document::parse(&s) {
            for st in x.descendants().filter(|n| n.is_element() && n.tag_name().name() == "style") {
                if let Some(id) = wattr(st, "styleId") {
                    if let Some(nm) = wn(st, "name").and_then(|n| wattr(n, "val")) {
                        ctx.styles.insert(id.to_string(), nm.to_string());
                    }
                    if let Some(b) = wn(st, "basedOn").and_then(|n| wattr(n, "val")) {
                        ctx.based.insert(id.to_string(), b.to_string());
                    }
                }
            }
        }
    }
    if let Some(s) = zip_text(&mut z, "word/numbering.xml") {
        if let Ok(x) = roxmltree::Document::parse(&s) {
            let mut abs: HashMap<String, HashMap<u8, String>> = HashMap::new();
            for a in x.descendants().filter(|n| n.is_element() && n.tag_name().name() == "abstractNum") {
                let Some(id) = wattr(a, "abstractNumId") else { continue };
                let mut lv = HashMap::new();
                for l in a.children().filter(|n| n.is_element() && n.tag_name().name() == "lvl") {
                    let il: u8 = wattr(l, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
                    let f = wn(l, "numFmt").and_then(|n| wattr(n, "val")).unwrap_or("decimal");
                    lv.insert(il, f.to_string());
                }
                abs.insert(id.to_string(), lv);
            }
            for nm in x.descendants().filter(|n| n.is_element() && n.tag_name().name() == "num") {
                let (Some(nid), Some(aid)) = (wattr(nm, "numId"), wn(nm, "abstractNumId").and_then(|n| wattr(n, "val"))) else { continue };
                if let Some(lv) = abs.get(aid) {
                    for (il, f) in lv {
                        ctx.num_fmt.insert((nid.to_string(), *il), f.clone());
                    }
                }
            }
        }
    }
    if let Some(s) = zip_text(&mut z, "word/_rels/document.xml.rels") {
        if let Ok(x) = roxmltree::Document::parse(&s) {
            for r in x.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Relationship") {
                if let (Some(id), Some(t)) = (r.attribute("Id"), r.attribute("Target")) {
                    ctx.rels.insert(id.to_string(), t.to_string());
                }
            }
        }
    }

    let x = roxmltree::Document::parse(&main).map_err(|e| format!("Could not parse the document: {e}"))?;
    let body = x.descendants().find(|n| n.is_element() && n.tag_name().name() == "body").ok_or("The document has no body")?;
    let mut doc = Doc { title: title.to_string(), blocks: Vec::new() };
    docx_body(body, &mut ctx, &mut z, &mut doc);
    // A page break as the very last block is just noise.
    while matches!(doc.blocks.last(), Some(Block::PageBreak)) {
        doc.blocks.pop();
    }
    Ok(doc)
}

// ---- EPUB ---------------------------------------------------------------------------------------------------

pub fn read_epub(bytes: Vec<u8>, title: &str) -> Res<Doc> {
    let mut z = zip_open(bytes)?;
    let container = zip_text(&mut z, "META-INF/container.xml").ok_or("This isn't a valid .epub (container.xml is missing)")?;
    let cx = roxmltree::Document::parse(&container).map_err(|e| e.to_string())?;
    let opf_path = cx
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "rootfile")
        .and_then(|n| n.attribute("full-path"))
        .ok_or("The EPUB has no package file")?
        .to_string();
    let opf = zip_text(&mut z, &opf_path).ok_or("The EPUB package file is missing")?;
    let ox = roxmltree::Document::parse(&opf).map_err(|e| e.to_string())?;
    let opf_dir = opf_path.rsplit_once('/').map(|x| x.0).unwrap_or("").to_string();

    let mut manifest: HashMap<String, (String, String)> = HashMap::new();
    for it in ox.descendants().filter(|n| n.is_element() && n.tag_name().name() == "item") {
        if let (Some(id), Some(href)) = (it.attribute("id"), it.attribute("href")) {
            manifest.insert(id.to_string(), (href.to_string(), it.attribute("media-type").unwrap_or("").to_string()));
        }
    }
    let book_title = ox
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "title")
        .and_then(|n| n.text())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| title.to_string());

    let mut doc = Doc { title: book_title, blocks: Vec::new() };
    let mut first = true;
    for ir in ox.descendants().filter(|n| n.is_element() && n.tag_name().name() == "itemref") {
        let Some((href, mt)) = ir.attribute("idref").and_then(|id| manifest.get(id)) else { continue };
        if !mt.contains("html") && !mt.contains("xml") {
            continue;
        }
        let path = join_zip_path(&opf_dir, &percent_decode(href));
        let Some(text) = zip_text(&mut z, &path) else { continue };
        let chap_dir = path.rsplit_once('/').map(|x| x.0).unwrap_or("").to_string();
        let mut resolver = |src: &str| -> Option<Vec<u8>> { zip_entry(&mut z, &join_zip_path(&chap_dir, &percent_decode(src))) };
        let part = read_html(&text, "", &mut resolver);
        if part.is_empty() {
            continue;
        }
        if !first {
            doc.blocks.push(Block::PageBreak);
        }
        first = false;
        doc.blocks.extend(part.blocks);
    }
    if doc.is_empty() {
        return Err("No readable text found in this EPUB".into());
    }
    Ok(doc)
}

/// Decodes text-like files (TXT, MD, HTML) from disk.
pub fn read_file_text(p: &Path) -> Res<String> {
    let b = std::fs::read(p).map_err(|e| format!("Could not read file: {e}"))?;
    Ok(decode_text(&b))
}
