//! Watches the mouse and keyboard (never blocks input) for the three wheel keys. Tapping one on its own
//! opens its wheel (convert, tools or files) for the files selected in File Explorer or on the desktop;
//! tapping one while dragging a file opens it for that file. Tapping another key switches.
//! The hook callbacks do no disk work and never wait for another program, so the mouse stays smooth.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU16, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{mpsc::Sender, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOUSEEVENTF_MOVE, MOUSEINPUT, VK_CONTROL, VK_ESCAPE, VK_LBUTTON, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RBUTTON, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::logfile::log;

/// Marks the input we make ourselves, so only that is ignored. Touchpad drags also look "injected".
const OURS: usize = 0x534C_494E;
/// A key held longer than this was not a tap. Generous, because people hold a key while they wait for the wheel.
const TAP_MS: u32 = 3000;

pub enum Ev {
    /// Open at a point, with this wheel (0 convert, 1 tools, 2 files)
    Show(i32, i32, u8),
    /// A wheel key was tapped on its own, with nothing being dragged
    Tap(u8),
    /// Open at a point for these selected files
    Files(i32, i32, u8, Vec<String>),
    /// Alt went down, which would open the menu of the window in front
    Alt,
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
/// The wheel key that is down and may become a tap: its number plus one, and since when
static TAP: AtomicU8 = AtomicU8::new(0);
static TAP_AT: AtomicU32 = AtomicU32::new(0);
/// The wheel is open for selected files and waits for a click: its number plus one
static PINNED: AtomicU8 = AtomicU8::new(0);
static WHEEL: AtomicIsize = AtomicIsize::new(0);
/// The Explorer window the wheel was last opened for
static FRONT: AtomicIsize = AtomicIsize::new(0);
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

fn root_at(pt: POINT) -> *mut c_void {
    unsafe {
        let h = WindowFromPoint(pt);
        if h.is_null() { h } else { GetAncestor(h, GA_ROOT) }
    }
}

fn class_of(h: *mut c_void) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), 64) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// The File Explorer window or desktop the user is in, unless they are typing a name there.
pub fn files_window() -> Option<*mut c_void> {
    unsafe {
        let mut h = GetForegroundWindow();
        // A click on the wheel can bring it to the front. The user is still busy with the same files.
        if !h.is_null() && h as isize == WHEEL.load(Relaxed) {
            h = FRONT.load(Relaxed) as _;
        }
        if h.is_null() || !matches!(class_of(h).as_str(), "CabinetWClass" | "ExploreWClass" | "Progman" | "WorkerW") {
            return None;
        }
        let mut g: GUITHREADINFO = std::mem::zeroed();
        g.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        let typing = GetGUIThreadInfo(GetWindowThreadProcessId(h, std::ptr::null_mut()), &mut g) != 0 && class_of(g.hwndFocus) == "Edit";
        (!typing).then_some(h)
    }
}

pub fn pointer() -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut pt) };
    (pt.x, pt.y)
}

/// Keeps the wheel open until a click or another key. False when a drag has just opened it.
pub fn pin(wheel: u8) -> bool {
    let free = !OPEN.load(Relaxed);
    if free {
        PINNED.store(wheel + 1, Relaxed);
    }
    free
}

pub fn unpin() {
    PINNED.store(0, Relaxed);
}

pub fn pinned() -> Option<u8> {
    PINNED.load(Relaxed).checked_sub(1)
}

/// Remembers whose files the wheel is for.
pub fn set_front(h: isize) {
    FRONT.store(h, Relaxed);
}

/// Gives the keyboard back to Explorer when the wheel took it.
pub fn give_back() {
    unsafe {
        let front = FRONT.load(Relaxed) as *mut c_void;
        if GetForegroundWindow() as isize == WHEEL.load(Relaxed) && !front.is_null() && IsWindow(front) != 0 {
            SetForegroundWindow(front);
        }
    }
}

/// Whether Windows says this key was already down. A hook is asked before that changes, so for a new press it is not.
fn was_down(vk: u32) -> bool {
    cfg!(test) || unsafe { GetAsyncKeyState(vk as i32) } < 0
}

/// Another modifier or a mouse button is down, so this key belongs to a shortcut or a selection.
fn others_down(wheel: u8) -> bool {
    let own = KEYS[wheel as usize].load(Relaxed);
    !cfg!(test) && [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON].iter().any(|k| *k != own && unsafe { GetAsyncKeyState(*k as i32) } < 0)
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

pub fn send(ev: Ev) {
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
        if info.dwExtraInfo != OURS {
            let pt = info.pt;
            if !matches!(wparam as u32, WM_MOUSEMOVE | WM_LBUTTONUP) {
                // Shift+click, Ctrl+click and Ctrl+scroll are not taps.
                TAP.store(0, Relaxed);
            }
            if matches!(wparam as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) && pinned().is_some() && root_at(pt) as isize != WHEEL.load(Relaxed) {
                unpin();
                send(Ev::Cancel);
            }
            match wparam as u32 {
                WM_LBUTTONDOWN => {
                    OPEN.store(false, Relaxed);
                    DRAGGING.store(false, Relaxed);
                    ARMED.store(0, Relaxed);
                    START_X.store(pt.x, Relaxed);
                    START_Y.store(pt.y, Relaxed);
                    LAST_X.store(pt.x, Relaxed);
                    LAST_Y.store(pt.y, Relaxed);
                    PRESSED.store(is_file_manager_class(&class_of(root_at(pt))), Relaxed);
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
                    let dragged = DRAGGING.swap(false, Relaxed);
                    let armed = ARMED.swap(0, Relaxed);
                    if OPEN.swap(false, Relaxed) {
                        send(Ev::Release);
                    } else if armed > 0 && !dragged {
                        // Clicked the file and tapped the key in one quick go
                        send(Ev::Tap(armed - 1));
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
        let info = &*(lparam as *const KBDLLHOOKSTRUCT);
        if info.dwExtraInfo == OURS {
            return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
        }
        let vk = info.vkCode;
        let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if let Some(wheel) = wheel_of(vk) {
            let bit = 1 << wheel;
            // Windows hides key releases on its own secure screens, so what we remember is checked.
            let repeat = down && HELD.load(Relaxed) & bit != 0 && was_down(vk);
            if down { HELD.fetch_or(bit, Relaxed) } else { HELD.fetch_and(!bit, Relaxed) };
            if down && !repeat && PRESSED.load(Relaxed) {
                if OPEN.load(Relaxed) {
                    send(Ev::Page(wheel));
                } else if DRAGGING.load(Relaxed) {
                    open(LAST_X.load(Relaxed), LAST_Y.load(Relaxed), wheel);
                } else {
                    ARMED.store(wheel + 1, Relaxed);
                }
            } else if down && !repeat {
                // Two keys at once are a shortcut, so neither is a tap.
                let alone = TAP.load(Relaxed) == 0 && !others_down(wheel);
                TAP.store(if alone { wheel + 1 } else { 0 }, Relaxed);
                TAP_AT.store(info.time, Relaxed);
                if alone && matches!(vk as u16, VK_LMENU | VK_RMENU | VK_MENU) {
                    send(Ev::Alt);
                }
            } else if !down && TAP.swap(0, Relaxed) == wheel + 1 {
                let held = info.time.wrapping_sub(TAP_AT.load(Relaxed));
                // Programs press and release Alt in an instant to bring a window forward. No finger is that fast.
                let faked = info.flags & LLKHF_INJECTED != 0 && held < 10;
                if held < TAP_MS && !faked {
                    send(Ev::Tap(wheel));
                }
            }
        } else if down {
            TAP.store(0, Relaxed);
            // Any other key means the user went on with something else.
            if PINNED.swap(0, Relaxed) > 0 || vk == VK_ESCAPE as u32 && OPEN.swap(false, Relaxed) {
                send(Ev::Cancel);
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
    WHEEL.store(hwnd as isize, Relaxed);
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
        let (x, y) = pointer();
        let (r, s) = monitor(POINT { x, y });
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
                    dwExtraInfo: OURS,
                },
            },
        };
        let inputs = [mk(1), mk(-1)];
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

/// Presses a key that means nothing while Alt is down. Without it, letting go of Alt opens the window's menu.
pub fn quiet_alt() {
    unsafe {
        let mk = |up: u32| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0xE8, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: OURS } } };
        let inputs = [mk(0), mk(KEYEVENTF_KEYUP)];
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: u32 = 0x43;

    /// Feeds the hooks made-up input. Nothing reaches Windows.
    fn key(vk: u32, down: bool, time: u32) {
        press(vk, down, time, 0)
    }
    fn press(vk: u32, down: bool, time: u32, flags: u32) {
        let k = KBDLLHOOKSTRUCT { vkCode: vk, scanCode: 0, flags, time, dwExtraInfo: 0 };
        unsafe { key_proc(0, if down { WM_KEYDOWN } else { WM_KEYUP } as WPARAM, &k as *const _ as LPARAM) };
    }
    fn mouse(msg: u32) {
        let m = MSLLHOOKSTRUCT { pt: POINT { x: -30000, y: -30000 }, mouseData: 0, flags: 0, time: 0, dwExtraInfo: 0 };
        unsafe { mouse_proc(0, msg as WPARAM, &m as *const _ as LPARAM) };
    }

    #[test]
    fn only_a_key_tapped_on_its_own_opens_a_wheel() {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = TX.set(Mutex::new(tx));
        let got = || rx.try_iter().map(|e| match e { Ev::Tap(w) => format!("tap{w}"), Ev::Cancel => "cancel".into(), Ev::Alt => "alt".into(), _ => "other".into() }).collect::<Vec<_>>().join(" ");
        let (shift, ctrl, alt) = (VK_LSHIFT as u32, VK_LCONTROL as u32, VK_LMENU as u32);
        let tap = |vk| (key(vk, true, 0), key(vk, false, 90));

        tap(shift);
        assert_eq!(got(), "tap0");
        tap(ctrl);
        assert_eq!(got(), "tap1");
        tap(alt);
        assert_eq!(got(), "alt tap2");

        // Ctrl+C, in both orders of letting go
        (key(ctrl, true, 0), key(C, true, 40), key(C, false, 80), key(ctrl, false, 120));
        (key(ctrl, true, 0), key(C, true, 40), key(ctrl, false, 80), key(C, false, 120));
        // Ctrl+Shift, then the key that is still down
        (key(ctrl, true, 0), key(shift, true, 40), key(shift, false, 80), key(ctrl, false, 120));
        // Shift+click and Ctrl+scroll
        (key(shift, true, 0), mouse(WM_LBUTTONDOWN), mouse(WM_LBUTTONUP), key(shift, false, 200));
        (key(ctrl, true, 0), mouse(WM_MOUSEWHEEL), key(ctrl, false, 200));
        // Alt faked by a program
        (press(alt, true, 0, LLKHF_INJECTED), press(alt, false, 0, LLKHF_INJECTED));
        assert_eq!(got(), "alt");
        // Forgotten
        (key(shift, true, 0), key(shift, true, 500), key(shift, true, 3900), key(shift, false, 4000));
        assert_eq!(got(), "");
        // Held for a moment, with key repeat
        (key(ctrl, true, 0), key(ctrl, true, 500), key(ctrl, true, 1400), key(ctrl, false, 1500));
        assert_eq!(got(), "tap1");

        // While the wheel waits: a wheel key switches it, any other key or a click elsewhere closes it.
        assert!(pin(0));
        tap(ctrl);
        assert_eq!((got().as_str(), pinned()), ("tap1", Some(0)));
        (key(C, true, 0), key(C, false, 50));
        assert_eq!((got().as_str(), pinned()), ("cancel", None));
        assert!(pin(2));
        WHEEL.store(1, Relaxed);
        (mouse(WM_LBUTTONDOWN), mouse(WM_LBUTTONUP));
        assert_eq!((got().as_str(), pinned()), ("cancel", None));
        tap(shift);
        assert_eq!(got(), "tap0");
    }
}
