//! ZIP <-> TAR <-> GZ (tar.gz) repacking. Entries are kept in memory, names are validated so nothing can
//! escape the archive root (no absolute paths, no `..`, no drive letters), and total size is capped.
use std::io::{Cursor, Read};
use std::path::Path;

use crate::util::{read_bytes, Res, ZipOut};

const MAX_TOTAL: u64 = 1 << 30; // 1 GiB of uncompressed data

struct Ent {
    path: String,
    data: Vec<u8>,
    dir: bool,
}

/// Normalises an entry name; `None` means "unsafe, refuse the archive".
fn clean(name: &str) -> Option<String> {
    let n = name.replace('\\', "/");
    let n = n.trim_start_matches("./");
    if n.starts_with('/') || n.contains(':') {
        return None;
    }
    let parts: Vec<&str> = n.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if parts.is_empty() || parts.iter().any(|p| *p == "..") {
        return None;
    }
    Some(parts.join("/"))
}

pub fn convert(input: &Path, ext: &str, t: &str) -> Res<Vec<u8>> {
    let bytes = read_bytes(input)?;
    let ents = match ext {
        "zip" => read_zip(bytes)?,
        "tar" => read_tar(&bytes)?,
        "gz" => {
            let mut raw = Vec::new();
            flate2::read::GzDecoder::new(Cursor::new(bytes)).take(MAX_TOTAL + 1).read_to_end(&mut raw).map_err(|e| format!("Not a valid .gz file: {e}"))?;
            if raw.len() as u64 > MAX_TOTAL {
                return Err("Archive is too large to repack (over 1 GB)".into());
            }
            if raw.len() > 262 && &raw[257..262] == b"ustar" {
                read_tar(&raw)?
            } else {
                // a plain gzip of a single file
                let name = input.file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string();
                vec![Ent { path: name, data: raw, dir: false }]
            }
        }
        _ => return Err(format!("Not an archive: .{ext}")),
    };
    if ents.is_empty() {
        return Err("The archive is empty".into());
    }
    match t {
        "zip" => write_zip(&ents),
        "tar" => write_tar(&ents),
        "gz" => {
            use std::io::Write;
            let tar = write_tar(&ents)?;
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(&tar).map_err(|e| e.to_string())?;
            enc.finish().map_err(|e| e.to_string())
        }
        _ => Err("Unsupported archive format".into()),
    }
}

fn read_zip(bytes: Vec<u8>) -> Res<Vec<Ent>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Not a valid zip file: {e}"))?;
    let mut total = 0u64;
    let mut out = Vec::new();
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| format!("Could not read zip entry: {e}"))?;
        let raw = String::from_utf8_lossy(f.name_raw()).to_string();
        let path = clean(&raw).ok_or_else(|| format!("Unsafe path in archive: {raw}"))?;
        if f.is_dir() {
            out.push(Ent { path, data: Vec::new(), dir: true });
            continue;
        }
        total += f.size();
        if total > MAX_TOTAL {
            return Err("Archive is too large to repack (over 1 GB)".into());
        }
        let mut data = Vec::with_capacity(f.size().min(1 << 26) as usize);
        f.take(MAX_TOTAL).read_to_end(&mut data).map_err(|e| format!("Could not extract {raw}: {e}"))?;
        out.push(Ent { path, data, dir: false });
    }
    Ok(out)
}

fn read_tar(bytes: &[u8]) -> Res<Vec<Ent>> {
    let mut a = tar::Archive::new(Cursor::new(bytes));
    let mut total = 0u64;
    let mut out = Vec::new();
    for e in a.entries().map_err(|e| format!("Not a valid tar file: {e}"))? {
        let mut e = e.map_err(|e| format!("Could not read tar entry: {e}"))?;
        let raw = e.path().map_err(|e| e.to_string())?.to_string_lossy().to_string();
        let kind = e.header().entry_type();
        if !(kind.is_dir() || kind.is_file()) {
            continue; // links and devices are skipped on purpose
        }
        let path = clean(&raw).ok_or_else(|| format!("Unsafe path in archive: {raw}"))?;
        if kind.is_dir() {
            out.push(Ent { path, data: Vec::new(), dir: true });
            continue;
        }
        total += e.size();
        if total > MAX_TOTAL {
            return Err("Archive is too large to repack (over 1 GB)".into());
        }
        let mut data = Vec::with_capacity(e.size().min(1 << 26) as usize);
        e.read_to_end(&mut data).map_err(|e| format!("Could not extract {raw}: {e}"))?;
        out.push(Ent { path, data, dir: false });
    }
    Ok(out)
}

fn write_zip(ents: &[Ent]) -> Res<Vec<u8>> {
    let mut z = ZipOut::new();
    for e in ents {
        if e.dir {
            z.dir(&format!("{}/", e.path))?;
        } else {
            z.add(&e.path, &e.data)?;
        }
    }
    z.finish()
}

fn write_tar(ents: &[Ent]) -> Res<Vec<u8>> {
    let mut b = tar::Builder::new(Vec::new());
    for e in ents {
        let mut h = tar::Header::new_gnu();
        if e.dir {
            h.set_entry_type(tar::EntryType::Directory);
            h.set_size(0);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, format!("{}/", e.path), std::io::empty()).map_err(|e| e.to_string())?;
        } else {
            h.set_size(e.data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, &e.path, e.data.as_slice()).map_err(|e| e.to_string())?;
        }
    }
    b.into_inner().map_err(|e| e.to_string())
}
