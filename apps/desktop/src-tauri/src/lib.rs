use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};

mod logfile;
#[cfg(windows)]
mod overlay;
#[cfg(target_os = "macos")]
mod overlay_macos;

use logfile::log;

static BUSY: AtomicBool = AtomicBool::new(false);
static ENTERED: AtomicBool = AtomicBool::new(false);
static SHELF: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PENDING_TOOL: Mutex<Option<(String, String)>> = Mutex::new(None);

// ---- Types shared with frontend --------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TargetsSummary {
    pub targets: Vec<String>,
    pub lossy: Vec<String>,
    pub is_image: bool,
    pub total_bytes: u64,
    pub count: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct RegistryEntryDto {
    pub id: String,
    pub label: String,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub engine: String,
    pub lossy: bool,
    pub note: String,
    pub requires_external: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngineStatusDto {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub path: Option<String>,
    pub install_hint: String,
    pub unlocks: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MetaEntryDto {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CompressResultDto {
    pub path: String,
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub saved_percent: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RedactRectDto {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub mode: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BgOptionsDto {
    pub color_a: [u8; 3],
    pub color_b: [u8; 3],
    pub bg_image: Option<String>,
    pub padding: u32,
    pub radius: u32,
    pub shadow: u32,
    pub ratio: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EditOptionsDto {
    pub rotate_deg: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub resize_w: Option<u32>,
    pub resize_h: Option<u32>,
    pub brightness: i32,
    pub contrast: f32,
    pub saturation: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryItem {
    pub input: String,
    pub action: String,
    pub output: String,
    pub timestamp: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub convert_key: String,
    pub actions_key: String,
    pub output_folder: Option<String>,
    pub quality: u8,
    pub pdf_dpi: u32,
    pub theme: String, // "system" | "light" | "dark"
    pub sound: bool,
    pub terminal_app: String, // "default" | "iterm"
    pub history: Vec<HistoryItem>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            convert_key: "shift".into(),
            actions_key: "ctrl".into(),
            output_folder: None,
            quality: 85,
            pdf_dpi: 144,
            theme: "system".into(),
            sound: true,
            terminal_app: "default".into(),
            history: Vec::new(),
        }
    }
}

fn settings_path() -> PathBuf {
    logfile::data_dir().join("settings.json")
}

fn load_settings() -> Settings {
    let p = settings_path();
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn persist_settings(s: &Settings) -> Result<(), String> {
    let p = settings_path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(p, json).map_err(|e| e.to_string())
}

fn record_history(input: &str, action: &str, output: &str) {
    let mut s = load_settings();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    s.history.insert(
        0,
        HistoryItem {
            input: input.to_string(),
            action: action.to_string(),
            output: output.to_string(),
            timestamp: ts,
        },
    );
    s.history.truncate(50);
    let _ = persist_settings(&s);
}

#[cfg(windows)]
fn apply_keys_to_hook(s: &Settings) {
    let cvk = overlay::vk_from_name(&s.convert_key, 0x10);
    let avk = overlay::vk_from_name(&s.actions_key, 0x11);
    overlay::CONVERT_VK.store(cvk, SeqCst);
    overlay::ACTIONS_VK.store(avk, SeqCst);
}

// ---- Registry & Engines ----------------------------------------------------------------------------------

#[tauri::command]
fn registry_info() -> Vec<RegistryEntryDto> {
    droparc_engine::registry_info()
        .iter()
        .map(|e| RegistryEntryDto {
            id: e.id.into(),
            label: e.label.into(),
            inputs: e.inputs.iter().map(|s| s.to_string()).collect(),
            outputs: e.outputs.iter().map(|s| s.to_string()).collect(),
            engine: e.engine.into(),
            lossy: e.lossy,
            note: e.note.into(),
            requires_external: e.requires_external.map(|s| s.into()),
        })
        .collect()
}

#[tauri::command]
fn detect_engines() -> Vec<EngineStatusDto> {
    droparc_engine::engines::detect_engines()
        .into_iter()
        .map(|e| EngineStatusDto {
            id: e.id.into(),
            name: e.name.into(),
            installed: e.installed,
            path: e.path,
            install_hint: e.install_hint.into(),
            unlocks: e.unlocks.iter().map(|s| s.to_string()).collect(),
        })
        .collect()
}

#[tauri::command]
fn targets_for(path: String) -> Vec<String> {
    droparc_engine::targets(&PathBuf::from(path))
}

#[tauri::command]
fn targets_for_many(paths: Vec<String>) -> TargetsSummary {
    let pbs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let total_bytes: u64 = pbs.iter().filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len())).sum();
    let targets = droparc_engine::shared_targets(&pbs);
    let is_image = !pbs.is_empty() && pbs.iter().all(|p| droparc_engine::is_image_path(p));
    let lossy = if let Some(first) = pbs.first() {
        targets
            .iter()
            .filter(|t| droparc_engine::is_lossy_conversion(first, t))
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    TargetsSummary { targets, lossy, is_image, total_bytes, count: pbs.len() }
}

// ---- Conversions & safe Undo -----------------------------------------------------------------------------

#[tauri::command]
async fn convert_file(input: String, target: String) -> Result<Vec<String>, String> {
    let (i, t) = (input.clone(), target.clone());
    let res = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::convert_all(&PathBuf::from(input), &target)
            .map(|v| v.into_iter().map(|p| p.display().to_string()).collect::<Vec<_>>())
    })
    .await
    .map_err(|e| e.to_string())?;
    match &res {
        Ok(outs) => {
            if let Some(first) = outs.first() {
                record_history(&i, &format!("→ {t}"), first);
                log(&format!("converted {i} -> {t}: {} file(s), first={first}", outs.len()));
            }
        }
        Err(e) => log(&format!("convert FAILED {i} -> {t}: {e}")),
    }
    res
}

#[tauri::command]
fn undo_outputs(paths: Vec<String>) -> Result<usize, String> {
    let mut removed = 0usize;
    for p in paths {
        let pb = PathBuf::from(&p);
        if pb.is_file() {
            std::fs::remove_file(&pb).map_err(|e| format!("Could not undo {p}: {e}"))?;
            removed += 1;
        }
    }
    log(&format!("undo removed {removed} output file(s)"));
    Ok(removed)
}

// ---- Image Tools -----------------------------------------------------------------------------------------

#[tauri::command]
async fn tool_crop(input: String, x: u32, y: u32, w: u32, h: u32) -> Result<String, String> {
    let i = input.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::crop_image(&PathBuf::from(input), x, y, w, h)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "Crop", &out);
    Ok(out)
}

#[tauri::command]
async fn tool_add_bg(input: String, opts: BgOptionsDto) -> Result<String, String> {
    let i = input.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::add_bg_image(
            &PathBuf::from(input),
            &droparc_engine::imgtools::BgOptions {
                color_a: opts.color_a,
                color_b: opts.color_b,
                bg_image: opts.bg_image.map(PathBuf::from),
                padding: opts.padding,
                radius: opts.radius,
                shadow: opts.shadow,
                ratio: opts.ratio,
            },
        )
        .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "Add BG", &out);
    Ok(out)
}

#[tauri::command]
async fn tool_compress(input: String, quality: u8, target_bytes: Option<u64>) -> Result<CompressResultDto, String> {
    let i = input.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::compress_image(&PathBuf::from(input), quality, target_bytes)
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, &format!("Compress (-{}%)", res.saved_percent), &res.path);
    Ok(CompressResultDto {
        path: res.path,
        before_bytes: res.before_bytes,
        after_bytes: res.after_bytes,
        saved_percent: res.saved_percent,
    })
}

#[tauri::command]
fn tool_read_metadata(input: String) -> Result<Vec<MetaEntryDto>, String> {
    droparc_engine::imgtools::read_metadata(&PathBuf::from(input)).map(|v| {
        v.into_iter()
            .map(|m| MetaEntryDto { key: m.key, value: m.value })
            .collect()
    })
}

#[tauri::command]
async fn tool_strip_metadata(input: String, keys: Option<Vec<String>>) -> Result<String, String> {
    let i = input.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::strip_metadata(&PathBuf::from(input), keys)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "Strip Metadata", &out);
    Ok(out)
}

#[tauri::command]
async fn tool_redact(input: String, rects: Vec<RedactRectDto>) -> Result<String, String> {
    let i = input.clone();
    let conv: Vec<droparc_engine::imgtools::RedactRect> = rects
        .into_iter()
        .map(|r| droparc_engine::imgtools::RedactRect {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            mode: r.mode,
        })
        .collect();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::redact_image(&PathBuf::from(input), &conv)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "Redact", &out);
    Ok(out)
}

#[tauri::command]
async fn tool_edit(input: String, opts: EditOptionsDto) -> Result<String, String> {
    let i = input.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::edit_image(
            &PathBuf::from(input),
            &droparc_engine::imgtools::EditOptions {
                rotate_deg: opts.rotate_deg,
                flip_h: opts.flip_h,
                flip_v: opts.flip_v,
                resize_w: opts.resize_w,
                resize_h: opts.resize_h,
                brightness: opts.brightness,
                contrast: opts.contrast,
                saturation: opts.saturation,
            },
        )
        .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "Edit", &out);
    Ok(out)
}

#[tauri::command]
async fn tool_save_annotated(input: String, png_bytes: Vec<u8>) -> Result<String, String> {
    let i = input.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::imgtools::save_annotated(&PathBuf::from(input), &png_bytes)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "Annotate", &out);
    Ok(out)
}

#[tauri::command]
fn get_pending_tool() -> Option<(String, String)> {
    PENDING_TOOL.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
fn open_tool_window(app: tauri::AppHandle, tool: String, path: String) -> Result<(), String> {
    if let Ok(mut g) = PENDING_TOOL.lock() {
        *g = Some((tool.clone(), path.clone()));
    }
    if let Some(w) = app.get_webview_window("tool") {
        let _ = w.set_title(&format!("DropArc — {}", tool.to_uppercase()));
        let _ = w.emit("tool-load", serde_json::json!({ "tool": tool, "path": path }));
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let w = tauri::WebviewWindowBuilder::new(&app, "tool", tauri::WebviewUrl::App("index.html".into()))
        .title(format!("DropArc — {}", tool.to_uppercase()))
        .inner_size(680.0, 640.0)
        .min_inner_size(480.0, 480.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = w.emit("tool-load", serde_json::json!({ "tool": tool, "path": path }));
    Ok(())
}



// ---- Offline image preview helper & PDF Tools ------------------------------------------------------------

fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let n = ((chunk[0] as u32) << 16)
            | ((*chunk.get(1).unwrap_or(&0) as u32) << 8)
            | (*chunk.get(2).unwrap_or(&0) as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}


#[tauri::command]
fn pick_file(filter: String) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        let win_filter = match filter.as_str() {
            "pdf" => "PDF files (*.pdf)|*.pdf|All files (*.*)|*.*",
            "image" => "Images (*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.tiff;*.gif)|*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.tiff;*.gif|All files (*.*)|*.*",
            _ => "All files (*.*)|*.*",
        };
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms;             $d = New-Object System.Windows.Forms.OpenFileDialog;             $d.Filter = '{win_filter}';             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        );
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose file)"])
            .output()
            .map_err(|e| e.to_string())?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(if s.is_empty() { None } else { Some(s) });
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = filter;
        Err("File picker is only wired on Windows and macOS".into())
    }
}

#[tauri::command]
fn read_image_data_url(path: String) -> Result<String, String> {
    let pb = PathBuf::from(&path);
    let bytes = std::fs::read(&pb).map_err(|e| format!("Could not read image: {e}"))?;
    let mime = match pb.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    Ok(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

#[tauri::command]
fn pdf_info(path: String) -> Result<usize, String> {
    droparc_engine::pdftools::pdf_page_count(&PathBuf::from(path))
}

#[tauri::command]
async fn pdf_preview(path: String, page_idx: usize) -> Result<String, String> {
    let png = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_preview_png(&PathBuf::from(path), page_idx)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(format!("data:image/png;base64,{}", encode_base64(&png)))
}

#[tauri::command]
async fn pdf_rotate(path: String, degrees: i32, page_indices: Vec<usize>) -> Result<String, String> {
    let i = path.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_rotate(&PathBuf::from(path), degrees, &page_indices)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, &format!("PDF Rotate {degrees}°"), &out);
    Ok(out)
}

#[tauri::command]
async fn pdf_crop(path: String, ratio: String, apply_all: bool, page_idx: usize) -> Result<String, String> {
    let i = path.clone();
    let r_lbl = ratio.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_crop_ratio(&PathBuf::from(path), &ratio, apply_all, page_idx)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, &format!("PDF Crop {r_lbl}"), &out);
    Ok(out)
}

#[tauri::command]
async fn pdf_reorder(path: String, order: Vec<usize>) -> Result<String, String> {
    let i = path.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_reorder(&PathBuf::from(path), &order)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "PDF Reorder/Delete", &out);
    Ok(out)
}

#[tauri::command]
async fn pdf_split(path: String) -> Result<Vec<String>, String> {
    let i = path.clone();
    let outs = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_split(&PathBuf::from(path))
            .map(|v| v.into_iter().map(|p| p.display().to_string()).collect::<Vec<_>>())
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(f) = outs.first() {
        record_history(&i, &format!("PDF Split ({} pages)", outs.len()), f);
    }
    Ok(outs)
}

#[tauri::command]
async fn pdf_merge(paths: Vec<String>) -> Result<String, String> {
    let first = paths.first().cloned().unwrap_or_default();
    let out = tauri::async_runtime::spawn_blocking(move || {
        let pbs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        droparc_engine::pdftools::pdf_merge(&pbs).map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&first, "PDF Merge", &out);
    Ok(out)
}


#[derive(serde::Serialize)]
struct PdfCompressDto {
    path: String,
    before_bytes: u64,
    after_bytes: u64,
    saved_percent: f32,
}

#[tauri::command]
async fn pdf_compress(path: String, quality: Option<u8>, scale: Option<f32>) -> Result<PdfCompressDto, String> {
    let i = path.clone();
    let q = quality.unwrap_or(68);
    let sc = scale.unwrap_or(1.25);
    let res = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_compress(&PathBuf::from(path), q, sc)
    })
    .await
    .map_err(|e| e.to_string())??;
    let out_str = res.path.display().to_string();
    record_history(&i, "pdf:compress", &out_str);
    Ok(PdfCompressDto {
        path: out_str,
        before_bytes: res.before_bytes,
        after_bytes: res.after_bytes,
        saved_percent: res.saved_percent,
    })
}

#[tauri::command]
async fn pdf_redact(path: String, page_idx: usize, rects: Vec<RedactRectDto>) -> Result<String, String> {
    let i = path.clone();
    let conv: Vec<(u32, u32, u32, u32)> = rects.into_iter().map(|r| (r.x, r.y, r.w, r.h)).collect();
    let out = tauri::async_runtime::spawn_blocking(move || {
        droparc_engine::pdftools::pdf_redact(&PathBuf::from(path), page_idx, &conv)
            .map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    record_history(&i, "PDF Redact", &out);
    Ok(out)
}

// ---- File Actions (Share, Float, Copy, Move, Copy Path, Terminal) ----------------------------------------

#[tauri::command]
fn open_terminal(path: String) -> Result<(), String> {
    let p = PathBuf::from(path);
    let dir = if p.is_dir() { p } else { p.parent().map(|d| d.to_path_buf()).ok_or("No parent folder")? };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if std::process::Command::new("wt.exe").arg("-d").arg(&dir).spawn().is_ok() {
            return Ok(());
        }
        std::process::Command::new("cmd.exe")
            .current_dir(&dir)
            .creation_flags(0x0000_0010)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        let s = load_settings();
        let app_name = if s.terminal_app == "iterm" { "iTerm" } else { "Terminal" };
        std::process::Command::new("open")
            .arg("-a")
            .arg(app_name)
            .arg(&dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = dir;
        Err("Open Terminal is only supported on Windows and macOS".into())
    }
}

#[tauri::command]
fn action_copy_path(paths: Vec<String>) -> Result<(), String> {
    let joined = paths.join("\n");
    #[cfg(windows)]
    {
        use std::io::Write;
        let mut child = std::process::Command::new("clip.exe")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(joined.as_bytes()).map_err(|e| e.to_string())?;
        }
        let _ = child.wait();
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        let mut child = std::process::Command::new("pbcopy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(joined.as_bytes()).map_err(|e| e.to_string())?;
        }
        let _ = child.wait();
        return Ok(());
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = joined;
        Err("Clipboard copy is only wired on Windows and macOS".into())
    }
}

#[tauri::command]
fn action_copy_files(paths: Vec<String>) -> Result<(), String> {
    #[cfg(windows)]
    {
        let list = paths
            .iter()
            .map(|p| format!("'{}'", p.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(",");
        let cmd = format!("Set-Clipboard -Path @({list})");
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &cmd])
            .status()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        let script = paths
            .iter()
            .map(|p| format!("POSIX file \"{}\"", p.replace('"', "\\\"")))
            .collect::<Vec<_>>()
            .join(", ");
        let apple = format!("set the clipboard to {{{script}}}");
        std::process::Command::new("osascript")
            .args(["-e", &apple])
            .status()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = paths;
        Err("File clipboard copy is only wired on Windows and macOS".into())
    }
}

#[tauri::command]
fn action_share(paths: Vec<String>) -> Result<(), String> {
    let first = paths.first().ok_or("No files selected")?;
    #[cfg(windows)]
    {
        // Opens Explorer selecting the file so the native Windows Share sheet is immediately available.
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{first}"))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        // Reveals file(s) in Finder; native NSSharingServicePicker / AirDrop attaches in macOS shim.
        std::process::Command::new("open")
            .arg("-R")
            .arg(first)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = first;
        Err("Native share sheet is only available on Windows and macOS".into())
    }
}

#[tauri::command]
fn action_move_files(paths: Vec<String>, dest_dir: String) -> Result<Vec<String>, String> {
    let dest = PathBuf::from(&dest_dir);
    if !dest.is_dir() {
        return Err(format!("Destination folder does not exist: {dest_dir}"));
    }
    let mut moved = Vec::new();
    for p in paths {
        let src = PathBuf::from(&p);
        let name = src.file_name().ok_or("Invalid file name")?;
        let mut target = dest.join(name);
        if target.exists() {
            let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
            let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("");
            for n in 1..1000 {
                let candidate = if ext.is_empty() {
                    format!("{stem} ({n})")
                } else {
                    format!("{stem} ({n}).{ext}")
                };
                let cpath = dest.join(candidate);
                if !cpath.exists() {
                    target = cpath;
                    break;
                }
            }
        }
        std::fs::rename(&src, &target).map_err(|e| format!("Move failed: {e}"))?;
        moved.push(target.display().to_string());
    }
    Ok(moved)
}

// ---- Float Shelf -----------------------------------------------------------------------------------------

#[tauri::command]
fn shelf_add(app: tauri::AppHandle, paths: Vec<String>) -> Vec<String> {
    let mut items = SHELF.lock().unwrap();
    for p in paths {
        if !items.contains(&p) {
            items.push(p);
        }
    }
    let snapshot = items.clone();
    drop(items);
    if let Some(w) = app.get_webview_window("shelf") {
        let _ = w.emit("shelf-update", &snapshot);
        let _ = w.show();
    }
    snapshot
}

#[tauri::command]
fn shelf_get() -> Vec<String> {
    SHELF.lock().unwrap().clone()
}

#[tauri::command]
fn shelf_remove(app: tauri::AppHandle, path: String) -> Vec<String> {
    let mut items = SHELF.lock().unwrap();
    items.retain(|x| x != &path);
    let snapshot = items.clone();
    drop(items);
    if let Some(w) = app.get_webview_window("shelf") {
        let _ = w.emit("shelf-update", &snapshot);
        if snapshot.is_empty() {
            let _ = w.hide();
        }
    }
    snapshot
}

#[tauri::command]
fn shelf_clear(app: tauri::AppHandle) {
    SHELF.lock().unwrap().clear();
    if let Some(w) = app.get_webview_window("shelf") {
        let _ = w.emit("shelf-update", Vec::<String>::new());
        let _ = w.hide();
    }
}

#[tauri::command]
fn show_shelf(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("shelf") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ---- Settings, packaging & overlay helpers ---------------------------------------------------------------

#[tauri::command]
fn get_settings() -> Settings {
    load_settings()
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    persist_settings(&settings)?;
    #[cfg(windows)]
    apply_keys_to_hook(&settings);
    Ok(())
}

#[tauri::command]
fn macos_accessibility_ok() -> bool {
    #[cfg(target_os = "macos")]
    {
        return overlay_macos::accessibility_trusted();
    }
    #[cfg(not(target_os = "macos"))]
    true
}

#[tauri::command]
fn open_accessibility_settings() {
    #[cfg(target_os = "macos")]
    overlay_macos::request_accessibility();
}

fn packaged() -> bool {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_lowercase().contains("\\windowsapps\\"))
        .unwrap_or(false)
}

fn setup_marker() -> PathBuf {
    logfile::data_dir().join("setup_done")
}

#[tauri::command]
fn is_packaged() -> bool {
    packaged()
}

#[tauri::command]
fn open_startup_settings() -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg("ms-settings:startupapps")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("Only available on Windows".into())
    }
}

#[tauri::command]
fn hide_main(app: tauri::AppHandle) {
    if let Some(dir) = setup_marker().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(setup_marker(), b"1");
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn overlay_entered() {
    ENTERED.store(true, SeqCst);
}

#[tauri::command]
fn overlay_busy(busy: bool) {
    BUSY.store(busy, SeqCst);
}


#[tauri::command]
fn overlay_log(msg: String) {
    log(&format!("[stage][ui] {msg}"));
}

#[tauri::command]
fn read_log_tail() -> String {
    let p = logfile::log_path();
    let Ok(txt) = std::fs::read_to_string(&p) else {
        return format!("No log file yet at {}", p.display());
    };
    let lines: Vec<&str> = txt.lines().collect();
    let start = lines.len().saturating_sub(40);
    lines[start..].join("\n")
}

#[tauri::command]
fn show_test_wheel(app: tauri::AppHandle) -> Result<(), String> {
    let w = app.get_webview_window("overlay").ok_or("Overlay window missing")?;
    BUSY.store(true, SeqCst);
    let _ = w.emit("overlay-test", "sample.pdf");
    #[cfg(windows)]
    {
        let h = w.hwnd().map_err(|e| e.to_string())?;
        let size = w.outer_size().map(|s| s.width.max(260) as i32).unwrap_or(340);
        overlay::prepare(h.0 as _);
        overlay::show_centered(h.0 as _, size);
    }
    #[cfg(not(windows))]
    {
        let _ = w.center();
        let _ = w.show();
    }
    log("[stage] test wheel opened without dragging");
    Ok(())
}

#[tauri::command]
fn log_location() -> String {
    logfile::log_path().display().to_string()
}

#[tauri::command]
fn hide_overlay(app: tauri::AppHandle) {
    BUSY.store(false, SeqCst);
    park_overlay(&app);
}

fn park_overlay(_app: &tauri::AppHandle) {
    #[cfg(windows)]
    {
        if let Some(w) = _app.get_webview_window("overlay") {
            if let Ok(h) = w.hwnd() {
                overlay::park(h.0 as _);
            }
        }
    }
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open DropArc", true, None::<&str>)?;
    let shelf = MenuItem::with_id(app, "shelf", "Show Float Shelf", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DropArc", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &shelf, &quit])?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("DropArc: drag files, tap Shift (Convert) or Ctrl (Actions)")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id.as_ref() {
            "open" => show_main(app),
            "shelf" => show_shelf(app.clone()),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    #[cfg(target_os = "macos")]
    {
        tray = tray.icon_as_template(true);
    }
    tray.build(app)?;
    Ok(())
}

#[cfg(windows)]
fn start_overlay(app: tauri::AppHandle) {
    apply_keys_to_hook(&load_settings());
    if let Some(w) = app.get_webview_window("overlay") {
        if let Ok(h) = w.hwnd() {
            overlay::prepare(h.0 as _);
            overlay::park(h.0 as _);
            log("overlay window ready (parked off-screen)");
        }
    }
    let (tx, rx) = std::sync::mpsc::channel();
    overlay::start(tx);
    std::thread::spawn(move || {
        for ev in rx {
            let Some(w) = app.get_webview_window("overlay") else { continue };
            match ev {
                overlay::Ev::Show(x, y, mode) => {
                    let Ok(h) = w.hwnd() else { continue };
                    let size = w.outer_size().map(|s| s.width.max(260) as i32).unwrap_or(340);
                    BUSY.store(false, SeqCst);
                    ENTERED.store(false, SeqCst);
                    let _ = w.emit("overlay-reset", mode.as_str());
                    overlay::prepare(h.0 as _);
                    overlay::show_at(h.0 as _, x, y, size);
                    overlay::nudge();
                    log(&format!("[stage] overlay shown ({}) at {x},{y} + nudge sent", mode.as_str()));
                    // Staggered nudges so WebView2's IDropTarget attaches reliably after moving from (-32000,-32000).
                    std::thread::spawn(|| {
                        for delay_ms in [40u64, 90u64] {
                            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                            if !ENTERED.load(SeqCst) {
                                overlay::nudge();
                                log(&format!("[stage] retry nudge sent at +{delay_ms}ms"));
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1050));
                        if !ENTERED.load(SeqCst) {
                            log("[stage][WARN] no drag-enter received within 1.2s after overlay shown");
                        }
                    });
                }
                overlay::Ev::ToggleMode => {
                    let _ = w.emit("overlay-toggle-mode", ());
                }
                overlay::Ev::Cancel => {
                    BUSY.store(false, SeqCst);
                    park_overlay(&app);
                    log("overlay cancelled via Esc");
                }
                overlay::Ev::Release => {
                    let app = app.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(900));
                        if !BUSY.load(SeqCst) {
                            park_overlay(&app);
                        }
                    });
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log("DropArc starting");
    let mut builder = tauri::Builder::default();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)));
        builder = builder.plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ));
    }
    builder
        .setup(|app| {
            if let Err(e) = setup_tray(app) {
                log(&format!("tray failed: {e}"));
            }
            if std::env::args().any(|a| a == "--hidden") || (packaged() && setup_marker().exists()) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            #[cfg(windows)]
            start_overlay(app.handle().clone());
            #[cfg(target_os = "macos")]
            {
                let (tx, _rx) = std::sync::mpsc::channel();
                overlay_macos::start(tx);
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if matches!(w.label(), "main" | "shelf" | "tool") {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            registry_info,
            detect_engines,
            targets_for,
            targets_for_many,
            convert_file,
            undo_outputs,
            tool_crop,
            tool_add_bg,
            tool_compress,
            tool_read_metadata,
            tool_strip_metadata,
            tool_redact,
            tool_edit,
            tool_save_annotated,
            get_pending_tool,
            open_tool_window,
            pick_file,
            read_image_data_url,
            pdf_info,
            pdf_preview,
            pdf_rotate,
            pdf_crop,
            pdf_reorder,
            pdf_split,
            pdf_merge,
            pdf_redact,
            pdf_compress,
            open_terminal,
            action_copy_path,
            action_copy_files,
            action_share,
            action_move_files,
            shelf_add,
            shelf_get,
            shelf_remove,
            shelf_clear,
            show_shelf,
            get_settings,
            save_settings,
            macos_accessibility_ok,
            open_accessibility_settings,
            is_packaged,
            open_startup_settings,
            hide_main,
            overlay_entered,
            overlay_busy,
            overlay_log,
            read_log_tail,
            show_test_wheel,
            log_location,
            hide_overlay,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DropArc");
}
