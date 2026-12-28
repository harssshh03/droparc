//! Watches the mouse and keyboard (read only, never blocks input) for a file being dragged out of
//! File Explorer or the desktop. Tapping a key during the drag opens its wheel (convert, tools or
//! files); tapping another key switches. The hook callbacks do no disk or window work, so the mouse stays smooth.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU8, Ordering::Relaxed};
use std::sync::{mpsc::Sender, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, VK_CONTROL, VK_ESCAPE, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::logfile::log;

/// Marks our own tiny mouse nudge, so only that is ignored. Touchpad drags also look "injected".
const OUR_NUDGE: usize = 0x534C_494E;

pub enum Ev {
    /// Open at a point, with this wheel (0 convert, 1 tools, 2 files)
    Show(i32, i32, u8),
    Page(u8),
    Cancel,
    Release,
}

static TX: OnceLock<Mutex<Sender<Ev>>> = OnceLock::new();
/// Left button is down after a press on a file window
static PRESSED: AtomicBool = AtomicBool::new(false);
static DRAGGING: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
/// A key was tapped before the drag passed its threshold: the wheel number plus one
static ARMED: AtomicU8 = AtomicU8::new(0);
/// Filters out key repeat while a key is held
static HELD: AtomicU8 = AtomicU8::new(0);
static START_X: AtomicI32 = AtomicI32::new(0);
static START_Y: AtomicI32 = AtomicI32::new(0);
static LAST_X: AtomicI32 = AtomicI32::new(0);
static LAST_Y: AtomicI32 = AtomicI32::new(0);
static KEYS: [AtomicU16; 3] = [AtomicU16::new(VK_SHIFT), AtomicU16::new(VK_CONTROL), AtomicU16::new(VK_MENU)];

pub fn set_keys(names: [&str; 3]) {
    for (k, n) in KEYS.iter().zip(names) {
        k.store(match n { "ctrl" => VK_CONTROL, "alt" => VK_MENU, _ => VK_SHIFT }, Relaxed);
    }
}

/// Which wheel this key opens, if any
fn wheel_of(vk: u32) -> Option<u8> {
    let plain = match vk as u16 {
        VK_LSHIFT | VK_RSHIFT => VK_SHIFT,
        VK_LCONTROL | VK_RCONTROL => VK_CONTROL,
        VK_LMENU | VK_RMENU => VK_MENU,
        k => k,
    };
    KEYS.iter().position(|k| k.load(Relaxed) == plain).map(|i| i as u8)
}

fn root_class_at(pt: POINT) -> String {
    unsafe {
        let h = WindowFromPoint(pt);
        if h as usize == 0 {
            return String::new();
        }
        let root = GetAncestor(h, GA_ROOT);
        let mut buf = [0u16; 64];
        let n = GetClassNameW(root, buf.as_mut_ptr(), 64).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

fn is_file_manager_class(class: &str) -> bool {
    matches!(
        class,
        "CabinetWClass"
            | "ExploreWClass"
            | "Progman"
            | "WorkerW"
            | "Microsoft.UI.Content.PopupWindowSiteBridge"
            | "XamlExplorerHostIslandWindow"
    )
}

fn send(ev: Ev) {
    if let Some(tx) = TX.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(ev);
        }
    }
}

fn open(x: i32, y: i32, wheel: u8) {
    if !OPEN.swap(true, Relaxed) {
        send(Ev::Show(x, y, wheel));
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        if info.dwExtraInfo != OUR_NUDGE {
            let pt = info.pt;
            match wparam as u32 {
                WM_LBUTTONDOWN => {
                    OPEN.store(false, Relaxed);
                    DRAGGING.store(false, Relaxed);
                    ARMED.store(0, Relaxed);
                    START_X.store(pt.x, Relaxed);
                    START_Y.store(pt.y, Relaxed);
                    LAST_X.store(pt.x, Relaxed);
                    LAST_Y.store(pt.y, Relaxed);
                    PRESSED.store(is_file_manager_class(&root_class_at(pt)), Relaxed);
                }
                WM_MOUSEMOVE if PRESSED.load(Relaxed) => {
                    LAST_X.store(pt.x, Relaxed);
                    LAST_Y.store(pt.y, Relaxed);
                    if !DRAGGING.load(Relaxed) {
                        let (dx, dy) = (pt.x - START_X.load(Relaxed), pt.y - START_Y.load(Relaxed));
                        if dx * dx + dy * dy > 64 {
                            DRAGGING.store(true, Relaxed);
                        }
                    }
                    // Only a tap after the button went down counts. A key held before that means
                    // selecting files, which must stay as it is.
                    let armed = ARMED.load(Relaxed);
                    if DRAGGING.load(Relaxed) && !OPEN.load(Relaxed) && armed > 0 {
                        open(pt.x, pt.y, armed - 1);
                    }
                }
                WM_LBUTTONUP => {
                    PRESSED.store(false, Relaxed);
                    DRAGGING.store(false, Relaxed);
                    ARMED.store(0, Relaxed);
                    if OPEN.swap(false, Relaxed) {
                        send(Ev::Release);
                    }
                }
                _ => {}
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn key_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let vk = (*(lparam as *const KBDLLHOOKSTRUCT)).vkCode;
        let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if let Some(wheel) = wheel_of(vk) {
            let bit = 1 << wheel;
            let repeat = down && HELD.load(Relaxed) & bit != 0;
            if down { HELD.fetch_or(bit, Relaxed) } else { HELD.fetch_and(!bit, Relaxed) };
            if down && !repeat && PRESSED.load(Relaxed) {
                if OPEN.load(Relaxed) {
                    send(Ev::Page(wheel));
                } else if DRAGGING.load(Relaxed) {
                    open(LAST_X.load(Relaxed), LAST_Y.load(Relaxed), wheel);
                } else {
                    ARMED.store(wheel + 1, Relaxed);
                }
            }
        } else if down && vk == VK_ESCAPE as u32 && OPEN.swap(false, Relaxed) {
            send(Ev::Cancel);
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn start(tx: Sender<Ev>) {
    let _ = TX.set(Mutex::new(tx));
    std::thread::spawn(|| unsafe {
        let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), std::ptr::null_mut(), 0);
        log(format!("hooks installed: mouse={} keyboard={}", !m.is_null(), !k.is_null()));
        if m as usize == 0 && k as usize == 0 {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

pub fn prepare(hwnd: *mut c_void) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize);
    }
}

/// Work area and scale of the monitor at a point
unsafe fn monitor(pt: POINT) -> (RECT, f32) {
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(mon, &mut mi) == 0 {
        mi.rcWork = RECT { left: 0, top: 0, right: 1280, bottom: 720 };
    }
    let (mut dx, mut dy) = (96, 96);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    (mi.rcWork, dx as f32 / 96.0)
}

unsafe fn put(hwnd: *mut c_void, x: i32, y: i32, w: i32, h: i32) {
    // Twice: arriving on a monitor with another scale makes Windows resize the window.
    for _ in 0..2 {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

/// Where a wheel of this size goes for a pointer position: around it, but never off the screen.
pub fn place(cx: i32, cy: i32, logical: f32) -> (i32, i32, i32) {
    unsafe {
        let (r, scale) = monitor(POINT { x: cx, y: cy });
        let size = (logical * scale).round() as i32;
        ((cx - size / 2).clamp(r.left, (r.right - size).max(r.left)), (cy - size / 2).clamp(r.top, (r.bottom - size).max(r.top)), size)
    }
}

pub fn show(hwnd: *mut c_void, (x, y, size): (i32, i32, i32)) {
    unsafe { put(hwnd, x, y, size, size) }
}

/// Shows the window as a note at the bottom of the screen the pointer is on.
pub fn note(hwnd: *mut c_void, w: f32, h: f32) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let (r, s) = monitor(pt);
        let (w, h) = ((w * s).round() as i32, (h * s).round() as i32);
        put(hwnd, (r.left + r.right - w) / 2, r.bottom - h - (16.0 * s) as i32, w, h);
    }
}

pub const GLASS: i32 = 40;

/// A tiny picture (GLASS x GLASS, RGBA) of what is behind the wheel. Blurred, it makes the glass.
pub fn behind((x, y, size): (i32, i32, i32)) -> Vec<u8> {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: GLASS, biHeight: -GLASS, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let mut out = Vec::new();
        if !bmp.is_null() && !bits.is_null() {
            let old = SelectObject(mem, bmp);
            SetStretchBltMode(mem, HALFTONE);
            StretchBlt(mem, 0, 0, GLASS, GLASS, screen, x, y, size, size, SRCCOPY);
            GdiFlush();
            out = std::slice::from_raw_parts(bits as *const u8, (GLASS * GLASS * 4) as usize).chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            SelectObject(mem, old);
        }
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        out
    }
}

pub fn park(hwnd: *mut c_void) {
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

pub fn nudge() {
    unsafe {
        let mk = |dx: i32| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: OUR_NUDGE,
                },
            },
        };
        let inputs = [mk(1), mk(-1)];
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}
