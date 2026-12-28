//! Quick panel actions that work without a file.
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

/// Presses the keys together, then lets go in reverse order.
fn press(keys: &[u16]) {
    let ev = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } },
    };
    let all: Vec<INPUT> = keys.iter().map(|k| ev(*k, false)).chain(keys.iter().rev().map(|k| ev(*k, true))).collect();
    unsafe { SendInput(all.len() as u32, all.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
}

static AWAKE: Mutex<Option<std::sync::mpsc::Sender<()>>> = Mutex::new(None);

pub fn is_awake() -> bool {
    AWAKE.lock().map(|g| g.is_some()).unwrap_or(false)
}

fn toggle_awake() {
    let Ok(mut g) = AWAKE.lock() else { return };
    if g.take().is_some() {
        return; // dropping the sender ends the thread, and with it the request
    }
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED);
        let _ = rx.recv();
        SetThreadExecutionState(ES_CONTINUOUS);
    });
    *g = Some(tx);
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn is_dark() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w(THEME).as_ptr(), w("AppsUseLightTheme").as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut v as *mut u32 as _, &mut n) };
    v == 0
}

fn toggle_dark() -> Result<(), String> {
    let v = is_dark() as u32;
    for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        if unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, w(THEME).as_ptr(), w(name).as_ptr(), REG_DWORD, &v as *const u32 as _, 4) } != 0 {
            return Err("Windows did not allow the change".into());
        }
    }
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, w("ImmersiveColorSet").as_ptr() as isize, SMTO_ABORTIFHUNG, 200, std::ptr::null_mut()) };
    Ok(())
}

pub fn run(id: &str) -> Result<(), String> {
    match id {
        "screenshot" => press(&[VK_LWIN, VK_SHIFT, b'S' as u16]),
        "record" => press(&[VK_LWIN, VK_SHIFT, b'R' as u16]),
        "focus" => press(&[VK_LWIN, VK_HOME]),
        "taskview" => press(&[VK_LWIN, VK_TAB]),
        "desktop" => press(&[VK_LWIN, b'D' as u16]),
        "emoji" => press(&[VK_LWIN, VK_OEM_PERIOD]),
        "mute" => press(&[VK_VOLUME_MUTE]),
        "play" => press(&[VK_MEDIA_PLAY_PAUSE]),
        "next" => press(&[VK_MEDIA_NEXT_TRACK]),
        "prev" => press(&[VK_MEDIA_PREV_TRACK]),
        "awake" => toggle_awake(),
        "dark" => return toggle_dark(),
        "lock" => {
            unsafe { LockWorkStation() };
        }
        _ => return Err(format!("Unknown action: {id}")),
    }
    Ok(())
}

pub fn open_terminal(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let dir = if path.is_dir() { path } else { path.parent().ok_or("No folder")? };
    if Command::new("wt.exe").arg("-d").arg(dir).spawn().is_ok() {
        return Ok(());
    }
    Command::new("powershell.exe").current_dir(dir).creation_flags(0x10).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Shows the file selected in File Explorer.
pub fn reveal(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // Explorer has its own quoting rules, so the argument is written out as is.
    Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Installs a helper with winget in its own console, so its questions and progress are visible.
pub fn install(winget_id: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let st = Command::new("winget.exe")
        .args(["install", "--id", winget_id, "-e", "--source", "winget"])
        .creation_flags(0x10) // CREATE_NEW_CONSOLE
        .status()
        .map_err(|_| "winget isn't available. Get \"App Installer\" from the Microsoft Store.".to_string())?;
    droparc_engine::engines::refresh();
    if st.success() { Ok(()) } else { Err("The install didn't finish".into()) }
}
