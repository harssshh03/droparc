//! Windows only. Watches mouse and keyboard globally (read-only, never blocks input) and detects
//! Explorer / Desktop drags (including Precision Touchpad tap-and-drag events that may carry LLMHF_INJECTED)
//! with configurable Convert (default: Shift) and Actions (default: Ctrl) keys, plus Esc cancellation.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, Ordering::SeqCst};
use std::sync::{mpsc::Sender, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT,
    VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU,
    VK_RSHIFT, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::logfile::log;

/// Unique marker placed on our own synthetic SendInput nudge so we ignore ONLY our own events
/// (instead of dropping legitimate Precision Touchpad / tap-and-drag events that set LLMHF_INJECTED).
const SLING_EXTRA_INFO: usize = 0x534C_494E;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Convert,
    Actions,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Convert => "convert",
            Mode::Actions => "actions",
        }
    }
}

pub enum Ev {
    Show(i32, i32, Mode),
    ToggleMode,
    Cancel,
    Release,
}

static TX: OnceLock<Mutex<Sender<Ev>>> = OnceLock::new();
static DOWN: AtomicBool = AtomicBool::new(false);
static SRC_OK: AtomicBool = AtomicBool::new(false);
static DRAGGED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static SHIFT_HELD: AtomicBool = AtomicBool::new(false);
/// 0 = none, 1 = Convert, 2 = Actions
static ARMED: AtomicU16 = AtomicU16::new(0);
static SX: AtomicI32 = AtomicI32::new(0);
static SY: AtomicI32 = AtomicI32::new(0);
static LX: AtomicI32 = AtomicI32::new(0);
static LY: AtomicI32 = AtomicI32::new(0);

pub static CONVERT_VK: AtomicU16 = AtomicU16::new(VK_SHIFT);
pub static ACTIONS_VK: AtomicU16 = AtomicU16::new(VK_CONTROL);

pub fn vk_from_name(name: &str, fallback: u16) -> u16 {
    match name.to_lowercase().as_str() {
        "shift" => VK_SHIFT,
        "ctrl" | "control" => VK_CONTROL,
        "alt" | "option" => VK_MENU,
        _ => fallback,
    }
}

fn vk_matches(target: u16, vk: u32) -> bool {
    let t = target as u32;
    if t == VK_SHIFT as u32 {
        matches!(vk, x if x == VK_SHIFT as u32 || x == VK_LSHIFT as u32 || x == VK_RSHIFT as u32)
    } else if t == VK_CONTROL as u32 {
        matches!(vk, x if x == VK_CONTROL as u32 || x == VK_LCONTROL as u32 || x == VK_RCONTROL as u32)
    } else if t == VK_MENU as u32 {
        matches!(vk, x if x == VK_MENU as u32 || x == VK_LMENU as u32 || x == VK_RMENU as u32)
    } else {
        vk == t
    }
}

fn key_down(target: u16) -> bool {
    unsafe {
        if target == VK_SHIFT {
            [VK_SHIFT, VK_LSHIFT, VK_RSHIFT].iter().any(|k| (GetAsyncKeyState(*k as i32) as u16) & 0x8000 != 0)
        } else if target == VK_CONTROL {
            [VK_CONTROL, VK_LCONTROL, VK_RCONTROL].iter().any(|k| (GetAsyncKeyState(*k as i32) as u16) & 0x8000 != 0)
        } else if target == VK_MENU {
            [VK_MENU, VK_LMENU, VK_RMENU].iter().any(|k| (GetAsyncKeyState(*k as i32) as u16) & 0x8000 != 0)
        } else {
            (GetAsyncKeyState(target as i32) as u16) & 0x8000 != 0
        }
    }
}

fn mode_down() -> Option<Mode> {
    if key_down(CONVERT_VK.load(SeqCst)) {
        Some(Mode::Convert)
    } else if key_down(ACTIONS_VK.load(SeqCst)) {
        Some(Mode::Actions)
    } else {
        None
    }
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

fn activate(x: i32, y: i32, mode: Mode, source: &str) {
    if !ACTIVE.swap(true, SeqCst) {
        log(&format!("[stage] overlay triggered ({source}) mode={} at ({x},{y})", mode.as_str()));
        send(Ev::Show(x, y, mode));
    }
}

fn reset_press() {
    DRAGGED.store(false, SeqCst);
    ARMED.store(0, SeqCst);
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        // Ignore ONLY our own synthetic nudge (SLING_EXTRA_INFO), NOT touchpad/driver-synthesized drags.
        if info.dwExtraInfo != SLING_EXTRA_INFO {
            let pt = info.pt;
            let injected = (info.flags & LLMHF_INJECTED) != 0;
            match wparam as u32 {
                WM_LBUTTONDOWN => {
                    let cls = root_class_at(pt);
                    let ok = is_file_manager_class(&cls);
                    DOWN.store(true, SeqCst);
                    ACTIVE.store(false, SeqCst);
                    reset_press();
                    SX.store(pt.x, SeqCst);
                    SY.store(pt.y, SeqCst);
                    LX.store(pt.x, SeqCst);
                    LY.store(pt.y, SeqCst);
                    SRC_OK.store(ok, SeqCst);
                    if ok { log(&format!("[stage] drag start in '{cls}' injected={injected}")); }
                }
                WM_MOUSEMOVE => {
                    LX.store(pt.x, SeqCst);
                    LY.store(pt.y, SeqCst);
                    if DOWN.load(SeqCst) && SRC_OK.load(SeqCst) {
                        if !DRAGGED.load(SeqCst) {
                            let (dx, dy) = ((pt.x - SX.load(SeqCst)) as f64, (pt.y - SY.load(SeqCst)) as f64);
                            let dist = dx.hypot(dy);
                            if dist > 8.0 {
                                DRAGGED.store(true, SeqCst);
                                // drag threshold crossed (no disk I/O in hot hook path)
                            }
                        }
                        if DRAGGED.load(SeqCst) && !ACTIVE.load(SeqCst) {
                            let mode = match ARMED.load(SeqCst) {
                                1 => Some(Mode::Convert),
                                2 => Some(Mode::Actions),
                                _ => mode_down(),
                            };
                            if let Some(m) = mode {
                                activate(pt.x, pt.y, m, "mouse_move");
                            }
                        }
                    }
                }
                WM_LBUTTONUP => {
                    let was_active = ACTIVE.swap(false, SeqCst);
                    DOWN.store(false, SeqCst);
                    SHIFT_HELD.store(false, SeqCst);
                    reset_press();
                    if was_active {
                        log(&format!("[stage] mouse up (release) at ({},{})", pt.x, pt.y));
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
        let msg = wparam as u32;
        if msg == WM_KEYUP || msg == WM_SYSKEYUP {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            if vk_matches(CONVERT_VK.load(SeqCst), info.vkCode) {
                SHIFT_HELD.store(false, SeqCst);
            }
        } else if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let injected = (info.flags & 0x10) != 0;
            if !injected {
                if info.vkCode == VK_ESCAPE as u32 && ACTIVE.swap(false, SeqCst) {
                    log("[stage] Esc pressed -> cancel overlay");
                    send(Ev::Cancel);
                } else {
                    let mode = if vk_matches(CONVERT_VK.load(SeqCst), info.vkCode) {
                        Some((1u16, Mode::Convert))
                    } else if vk_matches(ACTIONS_VK.load(SeqCst), info.vkCode) {
                        Some((2u16, Mode::Actions))
                    } else {
                        None
                    };
                    if let Some((code_val, m)) = mode {
                        let down = DOWN.load(SeqCst);
                        let src_ok = SRC_OK.load(SeqCst);
                        let dragged = DRAGGED.load(SeqCst);
                        let active = ACTIVE.load(SeqCst);
                        if down {
                            log(&format!(
                                "[stage] modifier detected mode={} down={down} src_ok={src_ok} dragged={dragged} active={active}",
                                m.as_str()
                            ));
                        }
                        if down && src_ok {
                            ARMED.store(code_val, SeqCst);
                            let was_held = if m == Mode::Convert { SHIFT_HELD.swap(true, SeqCst) } else { false };
                            if active && m == Mode::Convert && !was_held {
                                log("[stage] second Shift tap mid-drag -> toggle Convert/Tools");
                                send(Ev::ToggleMode);
                            } else if !active && dragged {
                                activate(LX.load(SeqCst), LY.load(SeqCst), m, "key_proc");
                            }
                        }
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn start(tx: Sender<Ev>) {
    let _ = TX.set(Mutex::new(tx));
    std::thread::spawn(|| unsafe {
        let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), std::ptr::null_mut(), 0);
        log(&format!("hooks installed: mouse={} keyboard={}", m as usize != 0, k as usize != 0));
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

pub fn show_at(hwnd: *mut c_void, cx: i32, cy: i32, size: i32) {
    unsafe {
        let (mut x, mut y) = (cx - size / 2, cy - size / 2);
        let mon = MonitorFromPoint(POINT { x: cx, y: cy }, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            let r = mi.rcWork;
            x = x.clamp(r.left, (r.right - size).max(r.left));
            y = y.clamp(r.top, (r.bottom - size).max(r.top));
            log(&format!(
                "[stage] overlay position: cursor=({cx},{cy}) win=({x},{y}) size={size} work=({},{},{},{})",
                r.left, r.top, r.right, r.bottom
            ));
        } else {
            log(&format!("[stage] overlay position: cursor=({cx},{cy}) win=({x},{y}) size={size} (no monitor info)"));
        }
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, size, size, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

pub fn show_centered(hwnd: *mut c_void, size: i32) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            let r = mi.rcWork;
            let cx = (r.left + r.right) / 2;
            let cy = (r.top + r.bottom) / 2;
            show_at(hwnd, cx, cy, size);
        } else {
            show_at(hwnd, 600, 400, size);
        }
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
                    dwExtraInfo: SLING_EXTRA_INFO,
                },
            },
        };
        let inputs = [mk(1), mk(-1)];
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}
