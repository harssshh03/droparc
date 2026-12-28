//! DropArc for Windows: tray app, drag wheel, studio, shelf and quick panel.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use droparc_engine as engine;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

mod clip;
mod hook;
mod jobs;
mod logfile;
mod selection;
mod settings;
mod share;
mod system;
mod windows;

use logfile::log;
use settings::Settings;

/// The wheel is working or showing a result, so letting go of the mouse must not hide it.
static WHEEL_BUSY: AtomicBool = AtomicBool::new(false);
/// The dragged file has reached the wheel window.
static WHEEL_ENTERED: AtomicBool = AtomicBool::new(false);
/// Counts the wheels, so a late timer never closes a newer one.
static WHEEL_COUNT: AtomicU32 = AtomicU32::new(0);
/// The colour picker is open, so the quick panel must stay although it lost the focus.
static PANEL_HOLD: AtomicBool = AtomicBool::new(false);

// ---- What can be done with these files --------------------------------------------------------------------

#[derive(Serialize)]
struct Info {
    kind: String,
    targets: Vec<String>,
    lossy: Vec<String>,
    bytes: u64,
    count: usize,
    /// "ffmpeg" or "libreoffice" when that is what's missing
    missing: Option<String>,
}

#[tauri::command]
async fn inspect(app: AppHandle, paths: Vec<String>) -> Info {
    let p: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    paths.iter().for_each(|x| windows::allow(&app, x));
    let kind = p.first().map(|f| engine::kind_of(f)).unwrap_or("file");
    let same = p.iter().all(|f| engine::kind_of(f) == kind);
    let targets = engine::shared_targets(&p);
    Info {
        kind: if same { kind } else { "file" }.into(),
        lossy: targets.iter().filter(|t| p.iter().any(|f| engine::is_lossy_conversion(f, t))).cloned().collect(),
        targets,
        bytes: p.iter().filter_map(|f| std::fs::metadata(f).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum(),
        count: p.len(),
        missing: p.iter().find_map(|f| engine::missing_engine(f)).map(Into::into),
    }
}

#[derive(Serialize)]
struct Helper {
    id: String,
    name: String,
    installed: bool,
    unlocks: String,
}

#[tauri::command]
async fn helpers(refresh: bool) -> Vec<Helper> {
    if refresh {
        engine::engines::refresh();
    }
    engine::engines::detect_engines().into_iter().map(|e| Helper { id: e.id.into(), name: e.name.into(), installed: e.path.is_some(), unlocks: e.unlocks.into() }).collect()
}

#[tauri::command]
async fn install_helper(id: String) -> Result<(), String> {
    // Only the two known packages can be installed.
    let e = engine::engines::detect_engines().into_iter().find(|e| e.id == id).ok_or("Unknown helper")?;
    tauri::async_runtime::spawn_blocking(move || system::install(e.winget)).await.map_err(|e| e.to_string())?
}

// ---- Previews ---------------------------------------------------------------------------------------------

/// Path of a picture the interface can show. Formats the web view can't draw get a temporary PNG.
#[tauri::command]
async fn preview_image(app: AppHandle, path: String, max: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = Path::new(&path);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let small = std::fs::metadata(p).map(|m| m.len() < 400_000).unwrap_or(false);
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") && (max.is_none() || small) {
            windows::allow(&app, &path);
            return Ok(path);
        }
        let img = engine::load_image(p)?;
        let img = match max {
            Some(m) => img.thumbnail(m, m),
            None => img,
        };
        let meta = std::fs::metadata(p).ok().and_then(|m| m.modified().ok());
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&path, meta, max).hash(&mut h);
        let dir = std::env::temp_dir().join("droparc-preview");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let out = dir.join(format!("{:x}.png", h.finish()));
        if !out.is_file() {
            std::fs::write(&out, engine::imgtools::encode(&img, engine::PNG, 90)?).map_err(|e| e.to_string())?;
        }
        let s = out.display().to_string();
        windows::allow(&app, &s);
        Ok(s)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pdf_pages(path: String) -> Result<usize, String> {
    engine::pdftools::page_count(Path::new(&path))
}

/// One page as JPEG bytes.
#[tauri::command]
async fn pdf_page(path: String, page: usize, width: u32) -> Result<tauri::ipc::Response, String> {
    let b = tauri::async_runtime::spawn_blocking(move || engine::pdftools::page_jpeg(Path::new(&path), page, width.min(2400))).await.map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(b))
}

#[derive(Serialize)]
struct MediaInfo {
    duration: f64,
    width: u32,
    height: u32,
    has_video: bool,
    has_audio: bool,
}

#[tauri::command]
async fn media_info(path: String) -> Result<MediaInfo, String> {
    let p = tauri::async_runtime::spawn_blocking(move || engine::media::probe(Path::new(&path))).await.map_err(|e| e.to_string())??;
    Ok(MediaInfo { duration: p.duration, width: p.width, height: p.height, has_video: p.has_video, has_audio: p.has_audio })
}

#[tauri::command]
async fn metadata(path: String) -> Result<Vec<(String, String)>, String> {
    Ok(engine::imgtools::read_metadata(Path::new(&path))?.into_iter().map(|m| (m.key, m.value)).collect())
}

// ---- File and system actions ------------------------------------------------------------------------------

#[tauri::command]
async fn copy_text(text: String) -> Result<(), String> {
    clip::set_text(&text)
}

#[tauri::command]
async fn copy_files(paths: Vec<String>) -> Result<(), String> {
    clip::set_files(&paths)
}

#[tauri::command]
fn clipboard_items() -> Vec<String> {
    clip::history()
}

#[tauri::command]
fn clipboard_clear() {
    clip::clear()
}

#[tauri::command]
fn open_terminal(path: String) -> Result<(), String> {
    system::open_terminal(Path::new(&path))
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    system::reveal(Path::new(&path))
}

#[tauri::command]
async fn share_files(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Nothing to share".into());
    }
    // The share window attaches to one of our own, so bring the app forward first.
    windows::show_main(&app);
    let w = app.get_webview_window("main").ok_or("DropArc's window isn't open")?;
    let (tx, rx) = std::sync::mpsc::channel();
    let w2 = w.clone();
    w.run_on_main_thread(move || {
        let _ = tx.send(w2.hwnd().map_err(|e| e.to_string()).and_then(|h| share::show(h.0 as _, paths).map_err(|e| e.message().to_string())));
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "The share window didn't open")?
}

#[tauri::command]
async fn system_action(app: AppHandle, id: String) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("panel") {
        // Give the keyboard back to the previous app before pressing its keys.
        let _ = w.hide();
        tokio_sleep(120).await;
    }
    system::run(&id)
}

async fn tokio_sleep(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(Duration::from_millis(ms))).await;
}

#[derive(Serialize)]
struct SystemState {
    awake: bool,
    dark: bool,
    clipboard: bool,
}

#[tauri::command]
fn system_state() -> SystemState {
    SystemState { awake: system::is_awake(), dark: system::is_dark(), clipboard: settings::get().clipboard_history }
}

// ---- Settings, setup and log ------------------------------------------------------------------------------

#[tauri::command]
fn get_settings() -> Settings {
    settings::get()
}

/// Saves settings. Fails, keeping the old ones, when a shortcut is already used by another app.
#[tauri::command]
async fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let old = settings::get();
    if old.panel_shortcut != settings.panel_shortcut {
        if let Err(e) = register_shortcuts(&app, &settings) {
            let _ = register_shortcuts(&app, &old);
            return Err(e);
        }
    }
    settings::set(settings.clone())?;
    let _ = app.emit("settings", settings);
    Ok(())
}

#[tauri::command]
fn get_history() -> Vec<settings::HistoryItem> {
    settings::history()
}

#[tauri::command]
fn clear_history() {
    settings::clear_history()
}

/// Opens a folder with sample files, for the "try it" step of the setup guide.
#[tauri::command]
async fn open_practice() -> Result<(), String> {
    let dir = logfile::data_dir().join("Practice");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let md = dir.join("Try me.md");
    if !md.exists() {
        std::fs::write(&md, "# Hello from DropArc\n\nClick this file, tap Shift, and pick PDF.\n").map_err(|e| e.to_string())?;
    }
    let png = dir.join("Try me.png");
    if !png.exists() {
        std::fs::write(&png, include_bytes!("../icons/128x128@2x.png")).map_err(|e| e.to_string())?;
    }
    system::reveal(&md)
}

fn packaged() -> bool {
    std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase().contains("\\windowsapps\\")).unwrap_or(false)
}

/// Store builds manage startup in Windows Settings instead of the registry.
#[tauri::command]
fn is_packaged() -> bool {
    packaged()
}

#[tauri::command]
fn open_link(id: String) -> Result<(), String> {
    let url = match id.as_str() {
        "startup" => "ms-settings:startupapps",
        "heic" => "ms-windows-store://pdp/?ProductId=9PMMSR1CGPWG",
        "support" => "https://www.buymeacoffee.com/harssh",
        _ => return Err("Unknown link".into()),
    };
    std::process::Command::new("explorer.exe").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn panel_hold(on: bool) {
    PANEL_HOLD.store(on, Relaxed);
}

#[tauri::command]
async fn open_main(app: AppHandle) {
    windows::show_main(&app);
}

#[tauri::command]
fn read_log() -> String {
    let t = std::fs::read_to_string(logfile::log_path()).unwrap_or_else(|_| "The log is empty.".into());
    let l: Vec<&str> = t.lines().collect();
    format!("{}\n\n{}", logfile::log_path().display(), l[l.len().saturating_sub(60)..].join("\n"))
}

// ---- The wheel --------------------------------------------------------------------------------------------

#[tauri::command]
fn wheel_entered() {
    WHEEL_ENTERED.store(true, Relaxed);
}

#[tauri::command]
fn wheel_busy() {
    hook::unpin();
    WHEEL_BUSY.store(true, Relaxed);
}

#[tauri::command]
fn wheel_hide(app: AppHandle) {
    WHEEL_BUSY.store(false, Relaxed);
    park(&app);
}

/// Hides the wheel and clears it, so the next one never shows old content.
fn close(app: &AppHandle) {
    hook::give_back();
    park(app);
    let _ = app.emit_to("wheel", "wheel-closed", ());
}

fn wheel(app: &AppHandle) -> Option<(tauri::WebviewWindow, *mut std::ffi::c_void)> {
    let w = app.get_webview_window("wheel")?;
    let h = w.hwnd().ok()?.0 as _;
    Some((w, h))
}

/// Keeps the wheel off screen instead of hidden, so it is ready to receive a drag at once.
fn park(app: &AppHandle) {
    hook::unpin();
    if let Some((_, h)) = wheel(app) {
        hook::park(h);
    }
}

/// Turns the wheel's window into a note at the bottom of the screen. The height is in CSS pixels.
#[tauri::command]
fn wheel_note(app: AppHandle, height: f32) {
    if let Some((_, h)) = wheel(&app) {
        WHEEL_BUSY.store(true, Relaxed);
        hook::note(h, 380.0, height.clamp(40.0, 400.0));
    }
}

const WHEEL_SIZE: f32 = 360.0;
/// The wheels in the order of their keys, for the log
const NAMES: [&str; 3] = ["convert", "tools", "files"];

#[derive(Clone, Serialize)]
struct Open {
    wheel: u8,
    /// What is behind the wheel, as base64 RGBA
    glass: String,
    /// The selected files. Empty during a drag, which brings its own.
    paths: Vec<String>,
}

/// Shows the wheel around a point and returns its number.
fn show_wheel(w: &tauri::WebviewWindow, h: *mut std::ffi::c_void, (x, y): (i32, i32), wheel: u8, paths: Vec<String>) -> u32 {
    WHEEL_BUSY.store(false, Relaxed);
    WHEEL_ENTERED.store(false, Relaxed);
    let n = WHEEL_COUNT.fetch_add(1, Relaxed) + 1;
    let at = hook::place(x, y, WHEEL_SIZE);
    log(format!("{} wheel opened at {x},{y} {}", NAMES[wheel as usize], if paths.is_empty() { "for a drag" } else { "for the selection" }));
    let _ = w.emit("wheel-open", Open { wheel, glass: engine::b64_encode(&hook::behind(at)), paths });
    hook::show(h, at);
    n
}

fn start_wheel(app: AppHandle) {
    if let Some((_, h)) = wheel(&app) {
        hook::prepare(h);
        hook::park(h);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    hook::start(tx);
    std::thread::spawn(move || {
        for ev in rx {
            let Some((w, h)) = wheel(&app) else { continue };
            match ev {
                hook::Ev::Show(x, y, wheel) => {
                    hook::unpin();
                    let n = show_wheel(&w, h, (x, y), wheel, Vec::new());
                    // Windows only notices the new drop target when the mouse moves, so nudge it.
                    hook::nudge();
                    let app = app.clone();
                    std::thread::spawn(move || {
                        for wait in [40, 90, 200] {
                            std::thread::sleep(Duration::from_millis(wait));
                            if WHEEL_ENTERED.load(Relaxed) {
                                return;
                            }
                            hook::nudge();
                        }
                        std::thread::sleep(Duration::from_millis(900));
                        if !WHEEL_ENTERED.load(Relaxed) && WHEEL_COUNT.load(Relaxed) == n {
                            // Nothing is being dragged, for example a selection box in Explorer.
                            log("no file reached the wheel, closing it");
                            close(&app);
                        }
                    });
                }
                hook::Ev::Alt => {
                    if hook::files_window().is_some() {
                        hook::quiet_alt();
                    }
                }
                hook::Ev::Tap(p) => match hook::pinned() {
                    // The same key again puts the wheel away.
                    Some(now) if now == p => close(&app),
                    Some(_) => {
                        hook::pin(p);
                        let _ = w.emit("wheel-page", p);
                        log(format!("switched to the {} wheel", NAMES[p as usize]));
                    }
                    None => {
                        let Some(front) = hook::files_window().map(|h| h as isize) else { continue };
                        let at = hook::pointer();
                        hook::set_front(front);
                        // Explorer may be slow to answer, so ask it on another thread.
                        std::thread::spawn(move || match selection::files(front as _) {
                            Ok(paths) if !paths.is_empty() => hook::send(hook::Ev::Files(at.0, at.1, p, paths)),
                            Ok(_) => log(format!("{} key tapped, but no file is selected", NAMES[p as usize])),
                            Err(e) => log(format!("could not read the selection: {e}")),
                        });
                    }
                },
                hook::Ev::Files(x, y, wheel, paths) => {
                    if hook::pin(wheel) {
                        show_wheel(&w, h, (x, y), wheel, paths);
                    }
                }
                hook::Ev::Page(p) => drop(w.emit("wheel-page", p)),
                hook::Ev::Cancel => {
                    WHEEL_BUSY.store(false, Relaxed);
                    close(&app);
                }
                hook::Ev::Release => {
                    let (app, n) = (app.clone(), WHEEL_COUNT.load(Relaxed));
                    std::thread::spawn(move || {
                        // The drop itself arrives a moment after the button goes up.
                        std::thread::sleep(Duration::from_millis(700));
                        if !WHEEL_BUSY.load(Relaxed) && WHEEL_COUNT.load(Relaxed) == n {
                            close(&app);
                        }
                    });
                }
            }
        }
    });
}

// ---- App shell --------------------------------------------------------------------------------------------

fn register_shortcuts(app: &AppHandle, s: &Settings) -> Result<(), String> {
    let g = app.global_shortcut();
    let _ = g.unregister_all();
    let keys = s.panel_shortcut.as_str();
    if keys.is_empty() {
        return Ok(());
    }
    g.on_shortcut(keys, |app, _, ev| {
        if ev.state() == ShortcutState::Pressed {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = windows::toggle_panel(app).await {
                    log(e);
                }
            });
        }
    })
    .map_err(|e| {
        log(format!("shortcut {keys}: {e}"));
        format!("{keys} can't be used. Another app may already have it.")
    })
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[&item("open", "Open DropArc")?, &item("panel", "Quick panel")?, &item("shelf", "Floating files")?, &PredefinedMenuItem::separator(app)?, &item("quit", "Quit")?],
    )?;
    let mut t = TrayIconBuilder::new()
        .tooltip("DropArc")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| {
            let (app, id) = (app.clone(), ev.id.as_ref().to_string());
            tauri::async_runtime::spawn(async move {
                let r = match id.as_str() {
                    "open" => Ok(windows::show_main(&app)),
                    "panel" => windows::toggle_panel(app).await,
                    "shelf" => windows::show_float(app).await,
                    _ => Ok(app.exit(0)),
                };
                if let Err(e) = r {
                    log(e);
                }
            });
        })
        .on_tray_icon_event(|t, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                windows::show_main(t.app_handle());
            }
        });
    if let Some(i) = app.default_window_icon() {
        t = t.icon(i.clone());
    }
    t.build(app)?;
    Ok(())
}

pub fn run() {
    log(format!("DropArc {} starting", env!("CARGO_PKG_VERSION")));
    let hidden = std::env::args().any(|a| a == "--hidden");
    tauri::Builder::default()
        // Otherwise the window library listens to the keyboard while one of our windows is in front, and the hook hears nothing.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_single_instance::init(|app, _, _| windows::show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_drag::init())
        .setup(move |app| {
            settings::apply();
            std::thread::spawn(|| {
                engine::engines::refresh();
                let _ = std::fs::remove_dir_all(std::env::temp_dir().join("droparc-preview"));
            });
            if let Err(e) = tray(app) {
                log(format!("tray: {e}"));
            }
            let h = app.handle().clone();
            let _ = register_shortcuts(&h, &settings::get());
            // Store builds can't pass --hidden at login, so they start in the tray once set up.
            if !(hidden || packaged() && settings::get().welcomed) {
                windows::show_main(&h);
            }
            start_wheel(h.clone());
            tauri::async_runtime::spawn(async move {
                // Made ahead of time, so the first tool opens at once too.
                tokio_sleep(1500).await;
                let _ = windows::tool_window(&h);
            });
            Ok(())
        })
        .on_window_event(|w, e| match (w.label(), e) {
            // Closing the main window leaves DropArc in the tray.
            ("main", tauri::WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = w.hide();
            }
            // Kept hidden, so the next tool opens at once.
            ("tool", tauri::WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = w.hide();
            }
            ("panel", tauri::WindowEvent::Focused(false)) if !PANEL_HOLD.load(Relaxed) => drop(w.hide()),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            inspect, helpers, install_helper, preview_image, pdf_pages, pdf_page, media_info, metadata,
            jobs::run_op, jobs::cancel_op, jobs::undo_op, jobs::save_drawing,
            copy_text, copy_files, clipboard_items, clipboard_clear, open_terminal, reveal, share_files, system_action, system_state,
            get_settings, save_settings, get_history, clear_history, open_practice, is_packaged, open_link, open_main, panel_hold, read_log,
            wheel_entered, wheel_busy, wheel_hide, wheel_note,
            windows::open_tool, windows::tool_job, windows::show_float, windows::float_add, windows::float_size, windows::float_get, windows::float_remove,
            windows::toggle_panel,
        ])
        .build(tauri::generate_context!())
        .expect("DropArc could not start")
        .run(|_, ev| {
            // Keep running in the tray when every window is closed.
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = ev {
                api.prevent_exit();
            }
        });
}
