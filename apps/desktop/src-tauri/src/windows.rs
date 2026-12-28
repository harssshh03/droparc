//! Creating and showing the app's windows. Windows other than main and the wheel are made on first
//! use and most are destroyed when closed, so an idle DropArc stays light.
//!
//! Commands that create windows are async on purpose: creating one from a sync command deadlocks.
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use tauri::window::{Effect, EffectsBuilder};

use crate::settings;

/// A light, frosted window without a title bar. The page draws its own header.
fn glass<'a>(app: &'a AppHandle, label: &'a str, w: f64, h: f64) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("index.html#{label}").into()))
        .title("DropArc")
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .resizable(false)
        .theme(Some(tauri::Theme::Light))
        .effects(EffectsBuilder::new().effect(Effect::Acrylic).build())
        .center()
}

pub fn show_main(app: &AppHandle) {
    let w = app.get_webview_window("main").or_else(|| glass(app, "main", 440.0, 600.0).build().ok());
    if let Some(w) = w {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ---- Tool panel -------------------------------------------------------------------------------------------

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ToolJob {
    pub tool: String,
    pub paths: Vec<String>,
}

static TOOL: Mutex<Option<ToolJob>> = Mutex::new(None);

/// The tool panel, hidden until a tool needs it.
pub fn tool_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    match app.get_webview_window("tool") {
        Some(w) => Ok(w),
        None => glass(app, "tool", 440.0, 640.0).visible(false).always_on_top(true).build().map_err(|e| e.to_string()),
    }
}

#[tauri::command]
pub async fn open_tool(app: AppHandle, tool: String, paths: Vec<String>, width: f64, height: f64) -> Result<(), String> {
    let job = ToolJob { tool, paths };
    if let Ok(mut g) = TOOL.lock() {
        *g = Some(job.clone());
    }
    let w = tool_window(&app)?;
    let _ = w.emit("tool-load", job);
    if let Some(m) = monitor_at_cursor(&w) {
        // Never larger than the screen it opens on.
        let (a, s) = (m.work_area(), m.scale_factor());
        let (width, height) = (width.min(a.size.width as f64 / s - 40.0), height.min(a.size.height as f64 / s - 40.0));
        let _ = w.set_position(tauri::PhysicalPosition::new(a.position.x + (a.size.width as i32 - (width * s) as i32) / 2, a.position.y + (a.size.height as i32 - (height * s) as i32) / 2));
        let _ = w.set_size(LogicalSize::new(width, height));
    }
    let _ = w.show();
    w.set_focus().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn tool_job() -> Option<ToolJob> {
    TOOL.lock().ok().and_then(|g| g.clone())
}

// ---- Floating files ---------------------------------------------------------------------------------------

static FLOAT: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn floating<'a>(app: &'a AppHandle, label: &'a str, w: f64, h: f64) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("index.html#{label}").into()))
        .title("DropArc")
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
}

/// Shows the floating files. A new one appears right where the files were dropped.
#[tauri::command]
pub async fn show_float(app: AppHandle) -> Result<(), String> {
    let w = match app.get_webview_window("float") {
        Some(w) => w,
        None => floating(&app, "float", 112.0, 124.0).focused(false).visible(false).build().map_err(|e| e.to_string())?,
    };
    if !w.is_visible().unwrap_or(false) {
        if let (Ok(c), Some(m)) = (w.cursor_position(), monitor_at_cursor(&w)) {
            let (a, s) = (m.work_area(), m.scale_factor());
            let fit = |v: f64, lo: i32, len: u32, size: f64| (v as i32).clamp(lo, lo + len as i32 - (size * s) as i32);
            let _ = w.set_position(tauri::PhysicalPosition::new(fit(c.x - 56.0 * s, a.position.x, a.size.width, 112.0), fit(c.y - 62.0 * s, a.position.y, a.size.height, 124.0)));
        }
    }
    w.show().map_err(|e| e.to_string())
}

/// Grows and shrinks the floating window with its list, keeping it on the screen.
#[tauri::command]
pub async fn float_size(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    let w = app.get_webview_window("float").ok_or("Nothing is floating")?;
    let (width, height) = (width.clamp(60.0, 400.0), height.clamp(60.0, 640.0));
    w.set_size(LogicalSize::new(width, height)).map_err(|e| e.to_string())?;
    if let (Ok(p), Ok(Some(m))) = (w.outer_position(), w.current_monitor()) {
        let (a, s) = (m.work_area(), m.scale_factor());
        let right = (a.position.x + a.size.width as i32 - (width * s) as i32).max(a.position.x);
        let bottom = (a.position.y + a.size.height as i32 - (height * s) as i32).max(a.position.y);
        if p.y > bottom || p.x > right {
            let _ = w.set_position(tauri::PhysicalPosition::new(p.x.min(right), p.y.min(bottom)));
        }
    }
    Ok(())
}

fn float_changed(app: &AppHandle, f: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let mut g = FLOAT.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g);
    let _ = app.emit("float-update", g.clone());
    g.clone()
}

#[tauri::command]
pub async fn float_add(app: AppHandle, paths: Vec<String>) -> Result<Vec<String>, String> {
    let v = float_changed(&app, |s| {
        for p in paths {
            if !s.contains(&p) {
                s.push(p);
            }
        }
    });
    show_float(app).await?;
    Ok(v)
}

#[tauri::command]
pub fn float_get(app: AppHandle) -> Vec<String> {
    // Forget files that were moved or deleted meanwhile.
    float_changed(&app, |s| s.retain(|p| PathBuf::from(p).exists()))
}

#[tauri::command]
pub fn float_remove(app: AppHandle, path: Option<String>) -> Vec<String> {
    float_changed(&app, |s| match path {
        Some(p) => s.retain(|x| *x != p),
        None => s.clear(),
    })
}

// ---- Quick panel ------------------------------------------------------------------------------------------

#[tauri::command]
pub async fn toggle_panel(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("panel") {
        if w.is_visible().unwrap_or(false) {
            return w.hide().map_err(|e| e.to_string());
        }
        let _ = w.emit("panel-open", ());
        place_panel(&w);
        let _ = w.show();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let w = glass(&app, "panel", 540.0, 400.0).visible(false).always_on_top(true).skip_taskbar(true).build().map_err(|e| e.to_string())?;
    place_panel(&w);
    let _ = w.show();
    w.set_focus().map_err(|e| e.to_string())
}

fn monitor_at_cursor(w: &WebviewWindow) -> Option<tauri::Monitor> {
    w.cursor_position().ok().and_then(|c| w.monitor_from_point(c.x, c.y).ok().flatten()).or_else(|| w.primary_monitor().ok().flatten())
}

fn place_panel(w: &WebviewWindow) {
    if let Some(m) = monitor_at_cursor(w) {
        let (a, s) = (m.work_area(), m.scale_factor());
        let _ = w.set_position(tauri::PhysicalPosition::new(a.position.x + (a.size.width as i32 - (540.0 * s) as i32) / 2, a.position.y + (a.size.height as i32 - (400.0 * s) as i32) / 3));
    }
}

// ---- Stickers on the screen -------------------------------------------------------------------------------

/// One sticker. Position is a fraction of the screen, size is in pixels at 100% scale.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sticker {
    pub id: String,
    /// Built-in drawing name, or a path to the user's own picture
    pub art: String,
    pub color: Option<String>,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub angle: f64,
}

static STICKERS: Mutex<Option<Vec<Sticker>>> = Mutex::new(None);

fn stickers() -> Vec<Sticker> {
    let mut g = STICKERS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(|| settings::read_json("stickers.json").unwrap_or_default()).clone()
}

#[tauri::command]
pub fn stickers_get(app: AppHandle) -> Vec<Sticker> {
    let v = stickers();
    for s in &v {
        allow(&app, &s.art);
    }
    v
}

#[tauri::command]
pub fn stickers_save(list: Vec<Sticker>) -> Result<(), String> {
    settings::write_json("stickers.json", &list)?;
    *STICKERS.lock().unwrap_or_else(|e| e.into_inner()) = Some(list);
    Ok(())
}

/// Shows the sticker layer. While editing it takes the mouse; otherwise clicks go straight through it.
#[tauri::command]
pub async fn stickers_mode(app: AppHandle, edit: bool) -> Result<(), String> {
    STICKER_EDIT.store(edit, std::sync::atomic::Ordering::Relaxed);
    let open = app.get_webview_window("stickers");
    if !edit && stickers().is_empty() {
        // Nothing to show: remove the layer completely.
        return open.map_or(Ok(()), |w| w.destroy().map_err(|e| e.to_string()));
    }
    let w = match open {
        Some(w) => w,
        None => {
            let w = floating(&app, "stickers", 800.0, 600.0).focused(false).visible(false).build().map_err(|e| e.to_string())?;
            if let Some(m) = monitor_at_cursor(&w) {
                let a = m.work_area();
                let _ = w.set_position(a.position);
                let _ = w.set_size(a.size);
            } else {
                let _ = w.set_size(LogicalSize::new(1280.0, 720.0));
            }
            w
        }
    };
    w.set_ignore_cursor_events(!edit).map_err(|e| e.to_string())?;
    let _ = w.show();
    let _ = w.emit("stickers-edit", edit);
    if edit {
        let _ = w.set_focus();
    }
    Ok(())
}

static STICKER_EDIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
pub fn stickers_editing() -> bool {
    STICKER_EDIT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Lets the interface display this one file.
pub fn allow(app: &AppHandle, path: &str) {
    if std::path::Path::new(path).is_file() {
        let _ = app.asset_protocol_scope().allow_file(path);
    }
}
