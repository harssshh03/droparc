//! Small shared helpers: escaping, base64, text decoding and zip access.
use std::io::{Cursor, Read, Write};
use std::path::Path;

pub type Res<T> = Result<T, String>;

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {} // not valid in XML 1.0
            c => o.push(c),
        }
    }
    o
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut o = String::with_capacity(data.len() * 4 / 3 + 4);
    for ch in data.chunks(3) {
        let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
        o.push(B64[(n >> 18) as usize & 63] as char);
        o.push(B64[(n >> 12) as usize & 63] as char);
        o.push(if ch.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if ch.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    o
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Decodes bytes as text: UTF-8 (with or without BOM), UTF-16 with BOM, otherwise Windows-1252.
pub fn decode_text(b: &[u8]) -> String {
    let s = if b.starts_with(&[0xFF, 0xFE]) {
        encoding_rs::UTF_16LE.decode_with_bom_removal(b).0.into_owned()
    } else if b.starts_with(&[0xFE, 0xFF]) {
        encoding_rs::UTF_16BE.decode_with_bom_removal(b).0.into_owned()
    } else {
        match std::str::from_utf8(b) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            Err(_) => encoding_rs::WINDOWS_1252.decode(b).0.into_owned(),
        }
    };
    s.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn read_bytes(p: &Path) -> Res<Vec<u8>> {
    std::fs::read(p).map_err(|e| format!("Could not read file: {e}"))
}

// ---- zip ------------------------------------------------------------------------------------------------

pub type Zip = zip::ZipArchive<Cursor<Vec<u8>>>;

pub fn zip_open(bytes: Vec<u8>) -> Res<Zip> {
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Not a valid zip-based file: {e}"))
}

pub fn zip_entry(z: &mut Zip, name: &str) -> Option<Vec<u8>> {
    let mut f = z.by_name(name).ok()?;
    let mut v = Vec::with_capacity(f.size().min(1 << 28) as usize);
    f.read_to_end(&mut v).ok()?;
    Some(v)
}

pub fn zip_text(z: &mut Zip, name: &str) -> Option<String> {
    zip_entry(z, name).map(|b| decode_text(&b))
}

/// Builds a zip file in memory.
pub struct ZipOut {
    w: zip::ZipWriter<Cursor<Vec<u8>>>,
}

impl ZipOut {
    pub fn new() -> Self {
        ZipOut { w: zip::ZipWriter::new(Cursor::new(Vec::new())) }
    }
    pub fn add(&mut self, name: &str, data: &[u8]) -> Res<()> {
        self.add_with(name, data, zip::CompressionMethod::Deflated)
    }
    pub fn add_stored(&mut self, name: &str, data: &[u8]) -> Res<()> {
        self.add_with(name, data, zip::CompressionMethod::Stored)
    }
    fn add_with(&mut self, name: &str, data: &[u8], m: zip::CompressionMethod) -> Res<()> {
        let o = zip::write::SimpleFileOptions::default().compression_method(m);
        self.w.start_file(name, o).map_err(|e| e.to_string())?;
        self.w.write_all(data).map_err(|e| e.to_string())
    }
    pub fn dir(&mut self, name: &str) -> Res<()> {
        let o = zip::write::SimpleFileOptions::default();
        self.w.add_directory(name, o).map_err(|e| e.to_string())
    }
    pub fn finish(self) -> Res<Vec<u8>> {
        self.w.finish().map(|c| c.into_inner()).map_err(|e| e.to_string())
    }
}

/// `a/b/../c.png` relative to `base_dir` -> normalized archive path.
pub fn join_zip_path(base_dir: &str, rel: &str) -> String {
    let rel = rel.split(['#', '?']).next().unwrap_or("");
    let mut parts: Vec<&str> = if rel.starts_with('/') { vec![] } else { base_dir.split('/').filter(|s| !s.is_empty()).collect() };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolves a relative local asset path strictly inside `base_dir`.
/// Blocks URLs, data URIs, absolute paths, drive letters, NUL bytes,
/// `..` traversal (including percent-encoded), and symlinks escaping `base_dir`.
pub fn safe_local_path(base_dir: &Path, raw: &str) -> Option<std::path::PathBuf> {
    if raw.contains("://") || raw.starts_with("data:") {
        return None;
    }
    let rel = percent_decode(raw.split(['#', '?']).next()?);
    if rel.is_empty()
        || rel.contains('\0')
        || rel.contains("://")
        || rel.starts_with('/')
        || rel.starts_with('\\')
        || rel.contains(':')
        || rel.split(['/', '\\']).any(|c| c == "..")
    {
        return None;
    }
    let base = std::fs::canonicalize(base_dir).ok()?;
    let target = std::fs::canonicalize(base.join(&rel)).ok()?;
    if !target.starts_with(&base) || !target.is_file() {
        return None;
    }
    Some(target)
}

/// A command that never flashes a console window.
pub fn quiet(exe: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(exe);
    c.stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// A number that differs on every call, for temporary names.
pub fn stamp() -> u128 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    t * 1000 + N.fetch_add(1, Ordering::Relaxed) as u128 % 1000
}
