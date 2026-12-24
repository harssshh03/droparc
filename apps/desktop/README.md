# DropArc desktop (Tauri 2)

## Run on Windows
1. Install Node LTS, pnpm, Rust (rustup) and Visual Studio Build Tools ("Desktop development with C++"). WebView2 ships with Windows 11.
2. From the repo root: `pnpm install`
3. `pnpm dev:desktop` (dev) or `pnpm build:desktop` (NSIS installer in `target/release/bundle/nsis`).
4. Engine tests (any OS): `pnpm test:engine`

## What works now
- Drop files on the window (Tauri drag-drop gives real paths).
- The wheel is generated from the Rust registry (`crates/engine`), so only valid targets appear.
- Local conversions: PNG/JPG/WEBP/BMP/TIFF/GIF/ICO and images to PDF, SRT<->VTT, SRT/VTT to TXT, CSV<->TSV, MD to HTML.
- Output goes beside the original, never overwrites (`name (1).ext`), failures leave no file.
- Copy path(s) and Terminal here (Windows Terminal, falls back to a console window).

## Shift + drag overlay (Windows)
Hold Shift, start dragging a file in Explorer or on the Desktop: a wheel appears under the cursor. Move onto a slice and drop to convert. Drop in the middle or outside the ring to cancel.
- `src-tauri/src/overlay.rs`: low-level mouse hook (reads input only) + non-activating always-on-top window helpers.
- `src/Overlay.tsx`: the wheel; hit-testing uses the drag position Tauri reports.
- Only drags that start in Explorer/Desktop trigger it. Shift+rubber-band selection on empty space also shows it (just move away to dismiss).

## Not built yet
- Ctrl wheel (file actions) in the overlay, screen-edge clamping, configurable modifier UI.
- PDF as an input (PDF to PNG/JPG/TXT needs pdfium).
- Move, Float shelf, Copy-as-file, Share, LAN sharing.
- DOCX/PDF/PPTX/XLSX conversions (need LibreOffice, Pandoc, pdfium: license review first).
- Tray, autostart, settings, onboarding, updater.

## Untested on Windows
`open_terminal` (the `cfg(windows)` branch) and the Tauri window/drag-drop behaviour have not been run on Windows yet.
