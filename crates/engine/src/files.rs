//! Plain file actions: copy, move, duplicate, rename, zip.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::util::Res;

/// First free path for `name` in `dir`: `a.txt`, `a (1).txt`, ...
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let mut out = dir.join(name);
    let mut n = 1;
    while out.exists() {
        out = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    out
}

fn name_of(p: &Path) -> Res<&str> {
    p.file_name().and_then(|s| s.to_str()).ok_or_else(|| format!("Can't use this item: {}", p.display()))
}

fn copy_any(src: &Path, dst: &Path) -> io::Result<()> {
    if src.is_dir() {
        fs::create_dir(dst)?;
        // List first: a folder copied into itself must not see its own copy.
        for e in fs::read_dir(src)?.collect::<io::Result<Vec<_>>>()? {
            copy_any(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(src, dst).map(|_| ())
    }
}

fn remove_any(p: &Path) -> io::Result<()> {
    if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

fn guard_nested(src: &Path, dir: &Path) -> Res<()> {
    let (s, d) = (fs::canonicalize(src).map_err(|e| e.to_string())?, fs::canonicalize(dir).map_err(|_| "That folder doesn't exist")?);
    if s.is_dir() && d.starts_with(&s) {
        return Err("A folder can't go inside itself".into());
    }
    Ok(())
}

pub fn copy_to(paths: &[PathBuf], dir: &Path) -> Res<Vec<PathBuf>> {
    let mut out = Vec::new();
    for p in paths {
        guard_nested(p, dir)?;
        let dst = free_path(dir, name_of(p)?);
        copy_any(p, &dst).map_err(|e| {
            let _ = remove_any(&dst);
            format!("Could not copy {}: {e}", p.display())
        })?;
        out.push(dst);
    }
    Ok(out)
}

/// Moves one item to an exact path, also between drives.
pub fn move_one(src: &Path, dst: &Path) -> Res<()> {
    if dst.exists() {
        return Err(format!("{} already exists", dst.display()));
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Another drive: copy, and only then remove the original.
    copy_any(src, dst).map_err(|e| {
        let _ = remove_any(dst);
        format!("Could not move {}: {e}", src.display())
    })?;
    remove_any(src).map_err(|e| format!("Copied, but the original could not be removed: {e}"))
}

/// Moves items into `dir`. Returns (from, to) pairs so the move can be undone.
pub fn move_to(paths: &[PathBuf], dir: &Path) -> Res<Vec<(PathBuf, PathBuf)>> {
    let mut done = Vec::new();
    for p in paths {
        guard_nested(p, dir)?;
        if p.parent().and_then(|x| fs::canonicalize(x).ok()) == fs::canonicalize(dir).ok() {
            continue; // already there
        }
        let dst = free_path(dir, name_of(p)?);
        move_one(p, &dst)?;
        done.push((p.clone(), dst));
    }
    if done.is_empty() {
        return Err("Already in that folder".into());
    }
    Ok(done)
}

pub fn duplicate(paths: &[PathBuf]) -> Res<Vec<PathBuf>> {
    let mut out = Vec::new();
    for p in paths {
        out.extend(copy_to(std::slice::from_ref(p), p.parent().ok_or("This item has no folder")?)?);
    }
    Ok(out)
}

pub fn rename(path: &Path, new_name: &str) -> Res<PathBuf> {
    let n = new_name.trim();
    if n.is_empty() || n.ends_with('.') || n.chars().any(|c| "<>:\"/\\|?*".contains(c) || (c as u32) < 32) {
        return Err("A name can't be empty or contain < > : \" / \\ | ? *".into());
    }
    let dst = path.with_file_name(n);
    // Changing only upper/lower case refers to the same file, which is fine.
    if dst.exists() && fs::canonicalize(&dst).ok() != fs::canonicalize(path).ok() {
        return Err(format!("\"{n}\" already exists here"));
    }
    fs::rename(path, &dst).map_err(|e| format!("Could not rename: {e}"))?;
    Ok(dst)
}

/// Zips files and folders, streaming from disk.
pub fn zip(paths: &[PathBuf]) -> Res<PathBuf> {
    let first = paths.first().ok_or("Nothing to zip")?;
    let stem = if paths.len() > 1 { "Archive" } else { first.file_stem().and_then(|s| s.to_str()).unwrap_or("Archive") };
    let out = crate::reserve_output(first, stem, "", "zip")?;
    let write = || -> Res<()> {
        let mut z = zip::ZipWriter::new(io::BufWriter::new(fs::File::create(&out).map_err(|e| e.to_string())?));
        let mut used = std::collections::HashSet::new();
        for p in paths {
            let mut name = name_of(p)?.to_string();
            while !used.insert(name.to_lowercase()) {
                name = format!("_{name}");
            }
            add(&mut z, p, &name, &out)?;
        }
        z.finish().map_err(|e| e.to_string())?;
        Ok(())
    };
    match write() {
        Ok(()) => Ok(out),
        Err(e) => {
            let _ = fs::remove_file(&out);
            Err(format!("Could not make the zip: {e}"))
        }
    }
}

fn add(z: &mut zip::ZipWriter<io::BufWriter<fs::File>>, p: &Path, name: &str, skip: &Path) -> Res<()> {
    if p == skip || p.is_symlink() {
        return Ok(());
    }
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    if p.is_dir() {
        z.add_directory(format!("{name}/"), opt).map_err(|e| e.to_string())?;
        for e in fs::read_dir(p).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            add(z, &e.path(), &format!("{name}/{}", e.file_name().to_string_lossy()), skip)?;
        }
    } else {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        io::copy(&mut fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?, z).map_err(|e| e.to_string())?;
    }
    Ok(())
}
