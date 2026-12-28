//! Finds the two optional helper programs (ffmpeg, LibreOffice). They are never bundled.
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use crate::util::{quiet, Res};

#[derive(Clone, Debug)]
pub struct EngineStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub path: Option<PathBuf>,
    pub unlocks: &'static str,
    /// winget package id used by the setup guide
    pub winget: &'static str,
}

#[derive(Clone, Default)]
struct Found {
    ffmpeg: Option<PathBuf>,
    libreoffice: Option<PathBuf>,
}

/// Looking through PATH on every hover would be slow, so the result is kept until `refresh`.
static FOUND: RwLock<Option<Found>> = RwLock::new(None);

fn on_path(exe: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| p.is_file())
}

fn find_ffmpeg() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DROPARC_FFMPEG").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    if let Some(p) = on_path("ffmpeg.exe") {
        return Some(p);
    }
    // winget updates PATH only for new programs, so look where it puts things too.
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    let link = local.join(r"Microsoft\WinGet\Links\ffmpeg.exe");
    if link.is_file() {
        return Some(link);
    }
    for pkg in std::fs::read_dir(local.join(r"Microsoft\WinGet\Packages")).ok()?.flatten() {
        if !pkg.file_name().to_string_lossy().starts_with("Gyan.FFmpeg") {
            continue;
        }
        for sub in std::fs::read_dir(pkg.path()).ok()?.flatten() {
            let p = sub.path().join(r"bin\ffmpeg.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn find_libreoffice() -> Option<PathBuf> {
    [r"C:\Program Files\LibreOffice\program\soffice.exe", r"C:\Program Files (x86)\LibreOffice\program\soffice.exe"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .or_else(|| on_path("soffice.exe"))
}

pub fn refresh() {
    let f = Found { ffmpeg: find_ffmpeg(), libreoffice: find_libreoffice() };
    if let Ok(mut g) = FOUND.write() {
        *g = Some(f);
    }
}

fn found() -> Found {
    if let Some(f) = FOUND.read().ok().and_then(|g| g.clone()) {
        return f;
    }
    refresh();
    FOUND.read().ok().and_then(|g| g.clone()).unwrap_or_default()
}

pub fn ffmpeg() -> Option<PathBuf> {
    found().ffmpeg
}

pub fn installed(id: &str) -> bool {
    match id {
        "ffmpeg" => found().ffmpeg.is_some(),
        "libreoffice" => found().libreoffice.is_some(),
        _ => true,
    }
}

pub fn missing_message(id: &str) -> String {
    match id {
        "ffmpeg" => "Video and audio need ffmpeg. Install it in DropArc under Settings.".into(),
        _ => "Slides need LibreOffice. Install it in DropArc under Settings.".into(),
    }
}

pub fn detect_engines() -> Vec<EngineStatus> {
    let f = found();
    vec![
        EngineStatus { id: "ffmpeg", name: "ffmpeg", path: f.ffmpeg, unlocks: "Video and audio", winget: "Gyan.FFmpeg" },
        EngineStatus { id: "libreoffice", name: "LibreOffice", path: f.libreoffice, unlocks: "PowerPoint slides", winget: "TheDocumentFoundation.LibreOffice" },
    ]
}

/// Runs LibreOffice headless and returns the PDF it made.
pub(crate) fn libreoffice_to_pdf(input: &Path) -> Res<Vec<u8>> {
    let exe = found().libreoffice.ok_or_else(|| missing_message("libreoffice"))?;
    // A private folder per run, so two jobs with the same file name can't mix.
    let dir = std::env::temp_dir().join(format!("droparc-lo-{}-{}", std::process::id(), crate::util::stamp()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let run = || -> Res<Vec<u8>> {
        let st = quiet(&exe)
            .args(["--headless", "--convert-to", "pdf", "--outdir"])
            .arg(&dir)
            .arg(input)
            .status()
            .map_err(|e| format!("Could not start LibreOffice: {e}"))?;
        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
        if !st.success() {
            return Err("LibreOffice could not open this file".into());
        }
        std::fs::read(dir.join(format!("{stem}.pdf"))).map_err(|_| "LibreOffice could not convert this file. If it is open, close it and try again.".into())
    };
    let res = run();
    let _ = std::fs::remove_dir_all(&dir);
    res
}
