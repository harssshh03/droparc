//! macOS native drag-overlay shim (AppKit / CoreGraphics).
//! Status: Written as a clean compilation-safe scaffold; NOT YET RUN OR TESTED on macOS.
//!
//! Architecture when built on macOS with `objc2` / `objc2-app-kit`:
//! 1. Explain Accessibility permission in onboarding before calling `AXIsProcessTrustedWithOptions`.
//! 2. Create a borderless `NSPanel` with `NSWindowStyleMaskNonactivatingPanel` and
//!    `NSFloatingWindowLevel` (`NSWindowCollectionBehaviorCanJoinAllSpaces | FullScreenAuxiliary`).
//! 3. Install `NSEvent.addGlobalMonitorForEventsMatchingMask` for
//!    `NSEventMaskLeftMouseDragged | NSEventMaskFlagsChanged | NSEventMaskLeftMouseUp`
//!    to detect Finder drags + Shift (Convert) or Ctrl (Actions) mid-drag.
//! 4. On drop, read `public.file-url` / `NSFilenamesPboardType` and return `NSDragOperationCopy`
//!    so Finder never moves or creates an alias for the original file.
//! 5. Clamp frame to `[NSScreen mainScreen].visibleFrame` under cursor.

use std::sync::mpsc::Sender;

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

#[allow(dead_code)]
pub enum Ev {
    Show(i32, i32, Mode),
    Cancel,
    Release,
}

pub fn accessibility_trusted() -> bool {
    // Wire AXIsProcessTrusted() via ApplicationServices framework on macOS runner.
    false
}

pub fn request_accessibility() {
    // Open x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn();
}

pub fn start(_tx: Sender<Ev>) {
    crate::logfile::log("macOS overlay shim initialized (AppKit global monitor pending macOS build & test)");
}
