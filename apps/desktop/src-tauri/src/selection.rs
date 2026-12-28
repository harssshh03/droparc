//! The files that are selected in a File Explorer window or on the desktop.
use std::path::Path;

use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW};

/// `window` is the Explorer window or the desktop. Waits for Explorer, so don't call it from a hook.
/// Needs a thread of its own, because it sets up COM.
pub fn files(window: *mut std::ffi::c_void) -> Result<Vec<String>> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let r = read(HWND(window));
        CoUninitialize();
        r
    }
}

unsafe fn read(window: HWND) -> Result<Vec<String>> {
    let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let mut class = [0u16; 32];
    let n = GetClassNameW(window, &mut class).max(0) as usize;
    if matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Progman" | "WorkerW") {
        let mut found = 0;
        let desktop = all.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut found, SWFO_NEEDDISPATCH)?;
        return selected(&browser(&desktop)?);
    }
    // Windows 11 has a window for every tab, with the one in use on top.
    let tab = FindWindowExW(Some(window), None, w!("ShellTabWindowClass"), PCWSTR::null()).unwrap_or(window);
    for i in 0..all.Count()? {
        // Windows can close while we look.
        let Ok(b) = all.Item(&VARIANT::from(i)).and_then(|d| browser(&d)) else { continue };
        if b.GetWindow().is_ok_and(|h| h == tab || h == window) {
            return selected(&b);
        }
    }
    Ok(Vec::new())
}

unsafe fn browser(d: &IDispatch) -> Result<IShellBrowser> {
    d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)
}

unsafe fn selected(b: &IShellBrowser) -> Result<Vec<String>> {
    let view: IFolderView = b.QueryActiveShellView()?.cast()?;
    // Explorer reports an empty selection as an error.
    let Ok(items) = view.Items::<IShellItemArray>(SVGIO_SELECTION) else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for i in 0..items.GetCount()? {
        // Things without a path, such as "Control Panel", are left out.
        let Ok(name) = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
        let path = name.to_string().unwrap_or_default();
        CoTaskMemFree(Some(name.0 as _));
        if usable(&path) {
            out.push(path);
        }
    }
    Ok(out)
}

/// Not a whole drive, and not something in the Recycle Bin
fn usable(path: &str) -> bool {
    Path::new(path).parent().is_some() && !path.to_lowercase().contains(":\\$recycle.bin\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drives_and_deleted_files_are_left_out() {
        assert!(usable("D:\\Photos\\a.png") && usable("D:\\a.png"));
        assert!(!usable("D:\\") && !usable("D:\\$Recycle.Bin\\S-1\\$R1.png") && !usable(""));
    }

    /// Reads what is selected right now: cargo test -p droparc-desktop --lib -- --ignored --nocapture
    #[test]
    #[ignore = "needs open Explorer windows"]
    fn show_the_selection_of_every_window() {
        for class in [w!("CabinetWClass"), w!("Progman")] {
            let mut h = HWND::default();
            while let Ok(next) = unsafe { FindWindowExW(None, Some(h), class, PCWSTR::null()) } {
                h = next;
                let (at, t) = (h.0 as isize, std::time::Instant::now());
                let r = std::thread::spawn(move || files(at as _)).join().unwrap();
                println!("window {at}: {r:?} in {:?}", t.elapsed());
            }
        }
    }
}
