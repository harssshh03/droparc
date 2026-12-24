//! Optional external engine detection (never bundled, never auto-downloaded).
//! Sling keeps its binary strictly permissive-licensed; if the user installs LibreOffice,
//! Sling detects it and can advertise guided conversion paths (PAGES, PPT/PPTX, layout DOCX).
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct EngineStatus {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
    pub path: Option<String>,
    pub install_hint: &'static str,
    pub unlocks: &'static [&'static str],
}

fn find_libreoffice() -> Option<PathBuf> {
    #[cfg(windows)]
    let candidates: &[&str] = &[
        r"C:\Program Files\LibreOffice\program\soffice.exe",
        r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
    ];
    #[cfg(target_os = "macos")]
    let candidates: &[&str] = &[
        "/Applications/LibreOffice.app/Contents/MacOS/soffice",
        "/opt/homebrew/bin/soffice",
        "/usr/local/bin/soffice",
    ];
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let candidates: &[&str] = &[
        "/usr/bin/libreoffice",
        "/usr/bin/soffice",
        "/usr/local/bin/soffice",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        let names: &[&str] = if cfg!(windows) { &["soffice.exe"] } else { &["soffice", "libreoffice"] };
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn detect_engines() -> Vec<EngineStatus> {
    let lo = find_libreoffice();
    vec![
        EngineStatus {
            id: "libreoffice",
            name: "LibreOffice",
            installed: lo.is_some(),
            path: lo.map(|p| p.display().to_string()),
            install_hint: "Install LibreOffice (libreoffice.org) to enable high-fidelity PPT/PPTX, XLS, and layout-preserving PDF conversions.",
            unlocks: &["PPT → PDF/PNG/JPG", "PPTX → PDF/PNG/JPG", "Layout PDF → DOCX"],
        },
    ]
}

/// Converts a document/presentation using user-installed LibreOffice (`--headless --convert-to`).
/// Arguments are passed directly via `Command::arg`, never through a shell string.
pub fn run_libreoffice_convert(input: &std::path::Path, out_ext: &str, out_dir: &std::path::Path) -> Result<PathBuf, String> {
    let soffice = find_libreoffice().ok_or_else(|| {
        "LibreOffice is not installed. Install it from libreoffice.org (Settings → External Engines) to convert this format.".to_string()
    })?;
    let status = std::process::Command::new(soffice)
        .arg("--headless")
        .arg("--convert-to")
        .arg(out_ext)
        .arg("--outdir")
        .arg(out_dir)
        .arg(input)
        .status()
        .map_err(|e| format!("Failed to start LibreOffice: {e}"))?;
    if !status.success() {
        return Err(format!("LibreOffice exited with status {status}"));
    }
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
    let expected = out_dir.join(format!("{stem}.{out_ext}"));
    if expected.is_file() {
        Ok(expected)
    } else {
        Err(format!("LibreOffice did not produce {}", expected.display()))
    }
}
