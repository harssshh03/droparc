//! Document model -> PDF. Text is shaped and wrapped here (bundled fonts first, installed fonts as fallback for
//! other scripts), then pages are written with krilla, so the PDF has real, selectable, embedded-font text.
use std::sync::Arc;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::TextDirection;
use krilla::Document;

use crate::doc::{Block, Doc, Run};
use crate::fonts::{Fnt, Fonts, Style};
use crate::util::Res;

type Rgb = [u8; 3];
const BLACK: Rgb = [0, 0, 0];
const GREY: Rgb = [150, 150, 150];

enum Cmd {
    Text { x: f32, y: f32, font: Arc<Fnt>, size: f32, text: String, color: Rgb },
    Box { x: f32, y: f32, w: f32, h: f32, color: Rgb },
    Img { x: f32, y: f32, w: f32, h: f32, img: Image },
}

/// One drawable piece of a line: (font id, text, width in pt).
type Part = (usize, String, f32);

enum Tok {
    Word(Vec<Part>, f32),
    Space(Vec<Part>, f32),
    Break,
}

pub struct Opts {
    pub landscape: bool,
    pub title: String,
}

struct Lay {
    fonts: Fonts,
    pages: Vec<Vec<Cmd>>,
    y: f32,
    pw: f32,
    ph: f32,
    m: f32,
}

impl Lay {
    fn new(o: &Opts) -> Lay {
        let (pw, ph) = if o.landscape { (841.89, 595.28) } else { (595.28, 841.89) };
        let mut l = Lay { fonts: Fonts::new(), pages: Vec::new(), y: 0.0, pw, ph, m: 54.0 };
        l.new_page();
        l
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = self.m;
    }

    fn avail(&self) -> f32 {
        self.pw - 2.0 * self.m
    }

    /// Starts a new page when `h` doesn't fit on the current one.
    fn ensure(&mut self, h: f32) {
        if self.y + h > self.ph - self.m && self.y > self.m + 0.5 {
            self.new_page();
        }
    }

    fn push(&mut self, c: Cmd) {
        self.pages.last_mut().unwrap().push(c);
    }

    fn style(bold: bool, r: &Run) -> Style {
        Style { bold: bold || r.bold, italic: r.italic, mono: r.mono }
    }

    fn parts(&mut self, text: &str, st: Style, size: f32) -> (Vec<Part>, f32) {
        let mut out = Vec::new();
        let mut total = 0.0;
        for (id, t) in self.fonts.split(text, st) {
            let w = self.fonts.get(id).width(&t, size);
            total += w;
            out.push((id, t, w));
        }
        (out, total)
    }

    /// Splits runs into words / spaces / hard breaks with measured widths.
    fn tokens(&mut self, runs: &[Run], size: f32, bold: bool, width: f32) -> Vec<Tok> {
        let mut toks = Vec::new();
        for r in runs {
            let st = Self::style(bold, r);
            let mut buf = String::new();
            let mut buf_space = false;
            let flush = |this: &mut Lay, buf: &mut String, is_space: bool, toks: &mut Vec<Tok>| {
                if buf.is_empty() {
                    return;
                }
                if is_space {
                    let (p, w) = this.parts(buf, st, size);
                    toks.push(Tok::Space(p, w));
                } else {
                    let (p, w) = this.parts(buf, st, size);
                    if w <= width || buf.chars().count() < 2 {
                        toks.push(Tok::Word(p, w));
                    } else {
                        // A word wider than the line (long URL, CJK text): cut it into line-sized chunks.
                        let mut chunk = String::new();
                        for ch in buf.chars() {
                            chunk.push(ch);
                            let (_, cw) = this.parts(&chunk, st, size);
                            if cw > width && chunk.chars().count() > 1 {
                                let last = chunk.pop().unwrap();
                                let (p, w) = this.parts(&chunk, st, size);
                                toks.push(Tok::Word(p, w));
                                chunk = last.to_string();
                            }
                        }
                        if !chunk.is_empty() {
                            let (p, w) = this.parts(&chunk, st, size);
                            toks.push(Tok::Word(p, w));
                        }
                    }
                }
                buf.clear();
            };
            for ch in r.text.chars() {
                if ch == '\n' {
                    flush(self, &mut buf, buf_space, &mut toks);
                    toks.push(Tok::Break);
                    continue;
                }
                let sp = ch.is_whitespace();
                if sp != buf_space {
                    flush(self, &mut buf, buf_space, &mut toks);
                    buf_space = sp;
                }
                if ch == '\t' {
                    buf.push_str("    ");
                } else if ch == '\r' {
                } else {
                    buf.push(ch);
                }
            }
            flush(self, &mut buf, buf_space, &mut toks);
        }
        toks
    }

    /// Greedy line breaking.
    fn wrap(&mut self, runs: &[Run], size: f32, bold: bool, width: f32) -> Vec<Vec<Part>> {
        let toks = self.tokens(runs, size, bold, width.max(10.0));
        let mut lines: Vec<Vec<Part>> = Vec::new();
        let mut cur: Vec<Part> = Vec::new();
        let (mut cw, mut pend): (f32, Option<(Vec<Part>, f32)>) = (0.0, None);
        for t in toks {
            match t {
                Tok::Break => {
                    lines.push(std::mem::take(&mut cur));
                    cw = 0.0;
                    pend = None;
                }
                Tok::Space(p, w) => {
                    if !cur.is_empty() {
                        match &mut pend {
                            Some((pp, pw)) => {
                                pp.extend(p);
                                *pw += w;
                            }
                            None => pend = Some((p, w)),
                        }
                    }
                }
                Tok::Word(p, w) => {
                    let sw = pend.as_ref().map(|x| x.1).unwrap_or(0.0);
                    if !cur.is_empty() && cw + sw + w > width + 0.01 {
                        lines.push(std::mem::take(&mut cur));
                        cw = 0.0;
                        pend = None;
                    }
                    if let Some((pp, pw)) = pend.take() {
                        if !cur.is_empty() {
                            cur.extend(pp);
                            cw += pw;
                        }
                    }
                    cur.extend(p);
                    cw += w;
                }
            }
        }
        if !cur.is_empty() || lines.is_empty() {
            lines.push(cur);
        }
        lines
    }

    fn emit_line(&mut self, parts: Vec<Part>, x: f32, base: f32, size: f32, color: Rgb) {
        let mut cx = x;
        let mut acc: Option<(usize, String, f32)> = None;
        let mut out: Vec<(usize, String, f32, f32)> = Vec::new(); // font, text, x, width
        for (id, t, w) in parts {
            match &mut acc {
                Some((aid, at, aw)) if *aid == id => {
                    at.push_str(&t);
                    *aw += w;
                }
                _ => {
                    if let Some((aid, at, aw)) = acc.take() {
                        out.push((aid, at, cx, aw));
                        cx += aw;
                    }
                    acc = Some((id, t, w));
                }
            }
        }
        if let Some((aid, at, aw)) = acc.take() {
            out.push((aid, at, cx, aw));
        }
        for (id, text, x, _) in out {
            let font = self.fonts.get(id).clone();
            self.push(Cmd::Text { x, y: base, font, size, text, color });
        }
    }

    fn line_h(size: f32) -> f32 {
        size * 1.38
    }

    fn baseline(&self, top: f32, size: f32, bold: bool) -> f32 {
        let (a, d) = self.fonts.metrics(Style { bold, ..Default::default() });
        let lh = Self::line_h(size);
        top + (lh - (a + d) * size) / 2.0 + a * size
    }

    /// A wrapped paragraph. `x` is the left edge of the text; `marker` is drawn left of the first line.
    fn para(&mut self, runs: &[Run], size: f32, bold: bool, x: f32, color: Rgb, marker: Option<(String, f32)>, after: f32) {
        let width = self.pw - self.m - x;
        let lines = self.wrap(runs, size, bold, width);
        let lh = Self::line_h(size);
        let mut first = true;
        for l in lines {
            self.ensure(lh);
            let base = self.baseline(self.y, size, bold);
            if first {
                if let Some((m, mx)) = &marker {
                    let (p, _) = self.parts(m, Style { bold, ..Default::default() }, size);
                    self.emit_line(p, *mx, base, size, color);
                }
                first = false;
            }
            self.emit_line(l, x, base, size, color);
            self.y += lh;
        }
        self.y += after;
    }

    fn code(&mut self, text: &str) {
        let size = 9.0;
        let lh = Self::line_h(size);
        let x = self.m + 6.0;
        let width = self.avail() - 12.0;
        self.y += 2.0;
        for line in text.split('\n') {
            let runs = [Run { text: line.to_string(), mono: true, ..Default::default() }];
            let lines = self.wrap(&runs, size, false, width);
            for l in lines {
                self.ensure(lh);
                let (bx, by, bw) = (self.m, self.y, self.avail());
                self.push(Cmd::Box { x: bx, y: by, w: bw, h: lh, color: [243, 243, 243] });
                let base = self.baseline(self.y, size, false);
                self.emit_line(l, x, base, size, BLACK);
                self.y += lh;
            }
        }
        self.y += 8.0;
    }

    fn rule(&mut self) {
        self.ensure(12.0);
        let (x, y, w) = (self.m, self.y + 5.0, self.avail());
        self.push(Cmd::Box { x, y, w, h: 0.8, color: [190, 190, 190] });
        self.y += 12.0;
    }

    fn image(&mut self, bytes: &[u8]) {
        let Ok(dynimg) = image::load_from_memory(bytes) else { return };
        let (iw, ih) = (dynimg.width().max(1) as f32, dynimg.height().max(1) as f32);
        let max_w = self.avail();
        let max_h = (self.ph - 2.0 * self.m) * 0.92;
        // Images are 96 dpi on screen (1 px = 0.75 pt), shrunk to fit the page when larger.
        let scale = (max_w / iw).min(max_h / ih).min(0.75);
        let (w, h) = (iw * scale, ih * scale);
        let img = if bytes.starts_with(&[0xFF, 0xD8]) {
            Image::from_jpeg(bytes.to_vec().into(), true).ok()
        } else {
            None
        };
        let img = img.unwrap_or_else(|| {
            let rgba = dynimg.to_rgba8();
            let (rw, rh) = rgba.dimensions();
            Image::from_rgba8(rgba.into_raw(), rw, rh)
        });
        self.ensure(h);
        let (x, y) = (self.m, self.y);
        self.push(Cmd::Img { x, y, w, h, img });
        self.y += h + 8.0;
    }

    fn table(&mut self, rows: &[Vec<String>], header: bool, base: f32) {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let avail = self.avail();
        let mut size = base;
        let min_w = if cols > 14 {
            size = size.min(6.5);
            avail / cols as f32
        } else {
            30.0f32.min(avail / cols as f32)
        };
        // Column weights from content length.
        let mut weight = vec![3.0f32; cols];
        for r in rows {
            for (i, c) in r.iter().enumerate() {
                let longest = c.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
                weight[i] = weight[i].max(longest.min(32.0));
            }
        }
        let sum: f32 = weight.iter().sum();
        let mut w: Vec<f32> = weight.iter().map(|x| (avail * x / sum).max(min_w)).collect();
        let tot: f32 = w.iter().sum();
        if tot > avail {
            let k = avail / tot;
            for x in &mut w {
                *x *= k;
            }
        }
        let pad = 3.0;
        let lh = Self::line_h(size);
        let page_inner = self.ph - 2.0 * self.m;
        let max_lines = (((page_inner - 2.0 * pad) / lh) as usize).max(1);
        let mut first_row_of_page = true;
        let mut header_row: Option<Vec<Vec<Vec<Part>>>> = None;
        let mut idx = 0;
        while idx < rows.len() {
            let r = &rows[idx];
            let is_header = header && idx == 0;
            let mut cells: Vec<Vec<Vec<Part>>> = Vec::new();
            for c in 0..cols {
                let text = r.get(c).cloned().unwrap_or_default();
                let mut lines = self.wrap(&[Run::plain(text)], size, is_header, w[c] - 2.0 * pad);
                if lines.len() > max_lines {
                    lines.truncate(max_lines);
                }
                cells.push(lines);
            }
            let nlines = cells.iter().map(|c| c.len()).max().unwrap_or(1).max(1);
            let rh = nlines as f32 * lh + 2.0 * pad;
            if self.y + rh > self.ph - self.m && self.y > self.m + 0.5 {
                self.new_page();
                first_row_of_page = true;
                if let (Some(h), false) = (header_row.clone(), is_header) {
                    self.draw_row(&h, &w, size, pad, lh, true);
                }
            }
            let _ = first_row_of_page;
            self.draw_row(&cells, &w, size, pad, lh, is_header);
            if is_header {
                header_row = Some(cells);
            }
            first_row_of_page = false;
            idx += 1;
        }
        self.y += 10.0;
    }

    fn draw_row(&mut self, cells: &[Vec<Vec<Part>>], w: &[f32], size: f32, pad: f32, lh: f32, shade: bool) {
        let nlines = cells.iter().map(|c| c.len()).max().unwrap_or(1).max(1);
        let rh = nlines as f32 * lh + 2.0 * pad;
        let top = self.y;
        let total: f32 = w.iter().sum();
        if shade {
            let x = self.m;
            self.push(Cmd::Box { x, y: top, w: total, h: rh, color: [236, 236, 236] });
        }
        let mut x = self.m;
        for (c, lines) in cells.iter().enumerate() {
            for (i, l) in lines.iter().enumerate() {
                let base = self.baseline(top + pad + i as f32 * lh, size, shade);
                self.emit_line(l.clone(), x + pad, base, size, BLACK);
            }
            self.push(Cmd::Box { x, y: top, w: 0.5, h: rh, color: GREY });
            x += w[c];
        }
        let mx = self.m;
        self.push(Cmd::Box { x, y: top, w: 0.5, h: rh, color: GREY });
        self.push(Cmd::Box { x: mx, y: top, w: total, h: 0.5, color: GREY });
        self.push(Cmd::Box { x: mx, y: top + rh, w: total + 0.5, h: 0.5, color: GREY });
        self.y += rh;
    }

    fn block(&mut self, b: &Block) {
        let m = self.m;
        match b {
            Block::Heading(l, r) => {
                let size = [22.0, 18.0, 15.0, 13.0, 12.0, 11.0][((*l).clamp(1, 6) - 1) as usize];
                if self.y > self.m {
                    self.y += if *l <= 2 { 8.0 } else { 4.0 };
                }
                self.ensure(Self::line_h(size) * 2.5);
                self.para(r, size, true, m, BLACK, None, 6.0);
            }
            Block::Para(r) => self.para(r, 11.0, false, m, BLACK, None, 7.0),
            Block::Quote(r) => {
                let top = self.y;
                let page = self.pages.len();
                self.para(r, 11.0, false, m + 18.0, [80, 80, 80], None, 7.0);
                if self.pages.len() == page {
                    let h = (self.y - top - 7.0).max(4.0);
                    self.push(Cmd::Box { x: m + 6.0, y: top, w: 2.5, h, color: [190, 190, 190] });
                }
            }
            Block::Item(level, n, r) => {
                let indent = 14.0 + 18.0 * *level as f32;
                let marker = match n {
                    Some(n) => format!("{n}."),
                    None => "\u{2022}".to_string(),
                };
                self.para(r, 11.0, false, m + indent + 14.0, BLACK, Some((marker, m + indent)), 3.0);
            }
            Block::Code(c) => self.code(c),
            Block::Table { rows, header } => self.table(rows, *header, 9.5),
            Block::Image(bytes) => self.image(bytes),
            Block::Rule => self.rule(),
            Block::PageBreak => {
                if self.y > self.m + 0.5 {
                    self.new_page();
                }
            }
        }
    }
}

pub fn doc_to_pdf(doc: &Doc, o: &Opts) -> Res<Vec<u8>> {
    let mut lay = Lay::new(o);
    for b in &doc.blocks {
        lay.block(b);
    }
    render(lay, o)
}

fn render(lay: Lay, o: &Opts) -> Res<Vec<u8>> {
    let (pw, ph) = (lay.pw, lay.ph);
    let mut d = Document::new();
    if !o.title.is_empty() {
        d.set_metadata(Metadata::new().title(o.title.clone()).creator("DropArc".to_string()));
    }
    for cmds in lay.pages {
        let mut page = d.start_page_with(PageSettings::from_wh(pw, ph).ok_or("Bad page size")?);
        let mut s = page.surface();
        for c in cmds {
            match c {
                Cmd::Text { x, y, font, size, text, color } => {
                    s.set_fill(Some(fill(color)));
                    s.draw_text(Point::from_xy(x, y), font.k.clone(), size, &text, false, TextDirection::Auto);
                }
                Cmd::Box { x, y, w, h, color } => {
                    if let Some(r) = Rect::from_xywh(x, y, w.max(0.1), h.max(0.1)) {
                        let mut pb = PathBuilder::new();
                        pb.push_rect(r);
                        if let Some(p) = pb.finish() {
                            s.set_fill(Some(fill(color)));
                            s.draw_path(&p);
                        }
                    }
                }
                Cmd::Img { x, y, w, h, img } => {
                    if let Some(size) = Size::from_wh(w, h) {
                        s.push_transform(&Transform::from_translate(x, y));
                        s.draw_image(img, size);
                        s.pop();
                    }
                }
            }
        }
        s.finish();
        page.finish();
    }
    d.finish().map_err(|e| format!("Could not write PDF: {e:?}"))
}

fn fill(c: Rgb) -> Fill {
    Fill { paint: rgb::Color::new(c[0], c[1], c[2]).into(), opacity: NormalizedF32::ONE, rule: Default::default() }
}
