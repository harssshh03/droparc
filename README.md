# DropArc
Free, offline Windows file converter plus its marketing site.

- `crates/engine` – Rust conversion engine (no network, no shell). Tests: `pnpm test:engine`
- `apps/desktop` – Tauri 2 Windows app (tray, Shift overlay, first-run setup)
- `apps/web` – Next.js marketing site

## Run the desktop app (Windows)
```
pnpm install
pnpm dev:desktop
```
Build the installer: `pnpm build:desktop` (NSIS `.exe` in `target/release/bundle/nsis`).

## How it works
Drag a file in File Explorer or on the Desktop, then **tap Shift** (or hold it). A wheel appears under the cursor; drop the file on a format. The result is saved next to the original and never overwrites anything.
Closing the window keeps DropArc in the system tray so Shift keeps working. Quit from the tray icon.

## What converts (engine)
| Input | Output |
|---|---|
| PNG JPG WEBP BMP TIFF GIF ICO | PNG JPG WEBP BMP TIFF GIF ICO PDF |
| PDF | TXT MD DOCX EPUB PNG JPG (one image per page; text needs a non-scanned PDF) |
| DOCX RTF MD TXT HTML EPUB | PDF DOCX TXT MD HTML EPUB |
| XLSX XLSM XLS ODS CSV TSV | PDF XLSX ODS CSV TSV (one file per sheet for CSV/TSV) |
| SRT VTT | SRT VTT TXT |
| ZIP TAR GZ(.tar.gz) | ZIP TAR GZ |

Not in the engine yet: PPTX/PPT, PAGES, HEIC, AVIF, SVG input, PDF to DOCX with layout (text only).

## If Shift does nothing
Open the app, click **Troubleshooting log**, and read `%LOCALAPPDATA%\DropArc\fluxo.log`. It should contain
`hooks installed: mouse=true keyboard=true` and, after you drag + tap Shift, `overlay shown at X,Y`.
