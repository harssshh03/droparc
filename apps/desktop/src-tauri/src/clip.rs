//! Clipboard: copying files and text, plus an optional history kept only in memory.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;

const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
const MAX_ITEMS: usize = 100;
const MAX_CHARS: usize = 100_000;

struct Open;

impl Open {
    fn new() -> Result<Open, String> {
        // Another app may hold the clipboard for a moment.
        for _ in 0..20 {
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Ok(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        Err("The clipboard is busy. Try again.".into())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    let _c = Open::new()?;
    unsafe {
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        let p = if h.is_null() { std::ptr::null_mut() } else { GlobalLock(h) };
        if p.is_null() {
            return Err("Not enough memory".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
        GlobalUnlock(h);
        // On success Windows owns the memory.
        if SetClipboardData(format, h as _).is_null() {
            return Err("Could not copy".into());
        }
    }
    Ok(())
}

fn wide(s: &str) -> impl Iterator<Item = u8> + '_ {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)
}

pub fn set_text(s: &str) -> Result<(), String> {
    put(CF_UNICODETEXT, &wide(s).collect::<Vec<_>>())
}

pub fn set_files(paths: &[String]) -> Result<(), String> {
    // DROPFILES header: offset of the list, point, non-client flag, wide flag
    let mut b: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    for p in paths {
        b.extend(wide(p));
    }
    b.extend([0, 0]);
    put(CF_HDROP, &b)
}

fn read_text() -> Option<String> {
    let _c = Open::new().ok()?;
    unsafe {
        // Password managers mark what they copy; respect that.
        for name in ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"] {
            let w: Vec<u16> = name.encode_utf16().chain([0]).collect();
            if IsClipboardFormatAvailable(RegisterClipboardFormatW(w.as_ptr())) != 0 {
                return None;
            }
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        if h.is_null() {
            return None;
        }
        let p = GlobalLock(h) as *const u16;
        if p.is_null() {
            return None;
        }
        let max = GlobalSize(h) / 2;
        let s = std::slice::from_raw_parts(p, max);
        let end = s.iter().position(|c| *c == 0).unwrap_or(max);
        let t = String::from_utf16_lossy(&s[..end]);
        GlobalUnlock(h);
        Some(t)
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static ITEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn history() -> Vec<String> {
    ITEMS.lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn clear() {
    if let Ok(mut g) = ITEMS.lock() {
        g.clear();
    }
}

/// Starts or stops remembering copied text. Nothing is written to disk.
pub fn set_history(on: bool) {
    let was = ON.swap(on, Relaxed);
    if !on {
        clear();
        return;
    }
    if was {
        return;
    }
    std::thread::spawn(|| {
        let mut seen = unsafe { GetClipboardSequenceNumber() };
        while ON.load(Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let now = unsafe { GetClipboardSequenceNumber() };
            if now == seen {
                continue;
            }
            seen = now;
            let Some(t) = read_text().filter(|t| !t.trim().is_empty() && t.len() <= MAX_CHARS) else { continue };
            if let Ok(mut g) = ITEMS.lock() {
                g.retain(|x| *x != t);
                g.insert(0, t);
                g.truncate(MAX_ITEMS);
            }
        }
    });
}
