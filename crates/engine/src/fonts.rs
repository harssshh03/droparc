//! Fonts for PDF output and layout: bundled open-licence fonts first (so output looks the same on every PC),
//! then fonts installed on this computer for characters the bundled ones lack (Devanagari, CJK, symbols, ...).
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use krilla::text::Font as KFont;

static SANS: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
static SANS_B: &[u8] = include_bytes!("../fonts/LiberationSans-Bold.ttf");
static SANS_I: &[u8] = include_bytes!("../fonts/LiberationSans-Italic.ttf");
static SANS_BI: &[u8] = include_bytes!("../fonts/LiberationSans-BoldItalic.ttf");
static MONO: &[u8] = include_bytes!("../fonts/LiberationMono-Regular.ttf");
static MONO_B: &[u8] = include_bytes!("../fonts/LiberationMono-Bold.ttf");
static DEJAVU: &[u8] = include_bytes!("../fonts/DejaVuSans.ttf");
static DEJAVU_B: &[u8] = include_bytes!("../fonts/DejaVuSans-Bold.ttf");

/// Every bundled font file (also registered with the SVG renderer so slides can fall back to them).
pub const BUNDLED: [&[u8]; 8] = [SANS, SANS_B, SANS_I, SANS_BI, MONO, MONO_B, DEJAVU, DEJAVU_B];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

/// One usable font: PDF-embeddable handle plus shaping/metrics access.
pub struct Fnt {
    pub k: KFont,
    buzz: rustybuzz::Face<'static>,
    upem: f32,
    pub ascent: f32,
    pub descent: f32,
}

impl Fnt {
    fn load(bytes: &'static [u8], index: u32) -> Option<Arc<Fnt>> {
        let k = KFont::new(bytes.into(), index)?;
        let buzz = rustybuzz::Face::from_slice(bytes, index)?;
        let upem = buzz.units_per_em() as f32;
        let (ascent, descent) = (buzz.ascender() as f32 / upem, -(buzz.descender() as f32) / upem);
        Some(Arc::new(Fnt { k, buzz, upem, ascent, descent }))
    }

    pub fn has(&self, c: char) -> bool {
        self.buzz.glyph_index(c).is_some()
    }

    /// Width of `text` at `size` points, after shaping.
    pub fn width(&self, text: &str, size: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut buf = rustybuzz::UnicodeBuffer::new();
        buf.push_str(text);
        let out = rustybuzz::shape(&self.buzz, &[], buf);
        out.glyph_positions().iter().map(|p| p.x_advance as f32).sum::<f32>() * size / self.upem
    }
}

/// Bundled faces plus lazily found system fallbacks. Cheap to create.
pub struct Fonts {
    list: Vec<Arc<Fnt>>,
    sys: Vec<Arc<Fnt>>,
}

const SANS_I_: usize = 0; // Sans, SansB, SansI, SansBI, Mono, MonoB, DejaVu, DejaVuB
fn bundled_faces() -> &'static Vec<Arc<Fnt>> {
    static CELL: OnceLock<Vec<Arc<Fnt>>> = OnceLock::new();
    CELL.get_or_init(|| BUNDLED.iter().map(|b| Fnt::load(b, 0).expect("bundled font is valid")).collect())
}

impl Fonts {
    pub fn new() -> Self {
        Fonts { list: bundled_faces().clone(), sys: Vec::new() }
    }

    fn primary(&self, s: Style) -> usize {
        if s.mono {
            return if s.bold { 5 } else { 4 };
        }
        SANS_I_ + (s.bold as usize) + 2 * (s.italic as usize)
    }

    pub fn get(&self, id: usize) -> &Arc<Fnt> {
        if id < self.list.len() { &self.list[id] } else { &self.sys[id - self.list.len()] }
    }

    /// Ascent/descent (in em) of the font used for ordinary text of this style.
    pub fn metrics(&self, s: Style) -> (f32, f32) {
        let f = &self.list[self.primary(s)];
        (f.ascent, f.descent)
    }

    fn find_for(&mut self, c: char, s: Style) -> usize {
        let p = self.primary(s);
        if self.list[p].has(c) {
            return p;
        }
        let dv = if s.bold { 7 } else { 6 };
        if self.list[dv].has(c) {
            return dv;
        }
        if self.list[6].has(c) {
            return 6;
        }
        for (i, f) in self.sys.iter().enumerate() {
            if f.has(c) {
                return self.list.len() + i;
            }
        }
        if let Some(f) = system_fallback(c) {
            self.sys.push(f);
            return self.list.len() + self.sys.len() - 1;
        }
        p // nothing has it: the primary font draws its "missing" box
    }

    /// Splits text into runs that each use one font, so every glyph exists and scripts aren't mixed in a run.
    pub fn split(&mut self, text: &str, s: Style) -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = Vec::new();
        let mut cur_class = Class::Neutral;
        for c in text.chars() {
            if c == '\n' || c == '\r' {
                continue;
            }
            let class = class_of(c);
            let neutral = class == Class::Neutral;
            let cur_font = out.last().map(|(f, _)| *f);
            // Neutral characters (spaces, digits, punctuation) stay in the current run when its font has them.
            let font = match cur_font {
                Some(f) if (neutral || class == cur_class) && self.get(f).has(c) => f,
                _ => self.find_for(c, s),
            };
            let same_run = cur_font == Some(font) && (neutral || class == cur_class || cur_class == Class::Neutral);
            if same_run {
                out.last_mut().unwrap().1.push(c);
            } else {
                out.push((font, c.to_string()));
            }
            if !neutral {
                cur_class = class;
            }
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Neutral,
    Latin,
    Other(u32),
}

fn class_of(c: char) -> Class {
    let u = c as u32;
    if c.is_whitespace() || c.is_ascii_digit() || c.is_ascii_punctuation() || u == 0xA0 || (0x2000..=0x206F).contains(&u) {
        return Class::Neutral;
    }
    if u < 0x250 || (0x1E00..=0x1EFF).contains(&u) {
        return Class::Latin;
    }
    Class::Other(u >> 7)
}

// ---------------------------------------------------------------------------------------------------------
// System fonts

/// All fonts installed on this computer plus the bundled ones.
pub fn system_db() -> &'static fontdb::Database {
    static DB: OnceLock<fontdb::Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        for b in BUNDLED {
            db.load_font_data(b.to_vec());
        }
        db
    })
}

const PREFERRED: &[&str] = &[
    "Segoe UI", "Nirmala UI", "Segoe UI Symbol", "Arial Unicode MS", "Microsoft YaHei", "Yu Gothic", "Malgun Gothic",
    "Leelawadee UI", "Gadugi", "Ebrima", "Segoe UI Emoji", "Noto Sans", "Noto Sans CJK SC", "Noto Sans Devanagari", "FreeSans",
];

fn system_fallback(c: char) -> Option<Arc<Fnt>> {
    static CACHE: OnceLock<Mutex<HashMap<fontdb::ID, Option<Arc<Fnt>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let db = system_db();
    let covers = |id: fontdb::ID| db.with_face_data(id, |d, i| ttf_parser::Face::parse(d, i).ok().and_then(|f| f.glyph_index(c)).is_some()).unwrap_or(false);

    let mut ids: Vec<fontdb::ID> = Vec::new();
    for fam in PREFERRED {
        let q = fontdb::Query { families: &[fontdb::Family::Name(fam)], ..Default::default() };
        if let Some(id) = db.query(&q) {
            ids.push(id);
        }
    }
    ids.extend(db.faces().map(|f| f.id));
    let id = ids.into_iter().find(|id| covers(*id))?;

    let mut guard = cache.lock().ok()?;
    if let Some(hit) = guard.get(&id) {
        return hit.clone();
    }
    let loaded = db
        .with_face_data(id, |d, i| {
            let leaked: &'static [u8] = Box::leak(d.to_vec().into_boxed_slice());
            Fnt::load(leaked, i)
        })
        .flatten();
    guard.insert(id, loaded.clone());
    loaded
}
