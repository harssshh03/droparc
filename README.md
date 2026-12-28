# DropArc

Click a file. Tap a key. Pick. Everything runs on your PC; nothing is uploaded.

For Windows 10 and 11. macOS comes later.

## Start

Install DropArc, open it, press **Start**. Then, in File Explorer or on the desktop, click a file (or select several) and tap a key:

| Tap | Wheel |
|---|---|
| **Shift** | Convert: change the format |
| **Ctrl** | Tools: crop, compress, sign and more |
| **Alt** | Files: share, float, copy, move, zip |

The wheel opens at the pointer. Click a slice. Tap another key to switch wheels; tap the same key again, press Esc or click anywhere else to close it.

It also works in one move: start dragging a file, tap a key, and drop the file on a slice.

A key counts only when it is tapped on its own, so Ctrl+C, Shift+click and Ctrl+scroll work as always.

The new file appears next to the original, and a small note at the bottom of the screen shows it, with Undo.

One more shortcut works anywhere: **Ctrl+Shift+Space** opens the quick panel. All keys can be changed in Settings.

DropArc stays in the tray, next to the clock. Right-click its icon to quit. Video, audio and PowerPoint need a free helper program; DropArc offers to install it the first time you need it.

## What it does

**Convert**

| From | To |
|---|---|
| PNG, JPG, WEBP, HEIC*, AVIF*, SVG, BMP, TIFF, GIF, ICO | PNG, JPG, WEBP, PDF, GIF, BMP, TIFF, ICO, DOCX |
| MP4, MOV, MKV, AVI, WEBM, M4V, WMV** | MP4, MOV, GIF, MP3, M4A, WAV |
| M4A, MP3, WAV, AIFF, FLAC, OGG, OPUS, AAC, WMA** | MP3, M4A, WAV, AIFF, FLAC |
| PDF | DOCX, PPTX, JPG, PNG, TXT, MD, EPUB |
| DOCX, RTF, MD, TXT, HTML, EPUB | PDF, DOCX, TXT, MD, HTML, EPUB, PNG, JPG |
| XLSX, XLSM, XLS, ODS, CSV, TSV | PDF, XLSX, ODS, CSV, TSV |
| PPT, PPTX*** | PDF, PNG, JPG |
| SRT, VTT | SRT, VTT, TXT |
| ZIP, TAR, GZ | ZIP, TAR, GZ |

\* needs Microsoft's free codec from the Store. \** needs ffmpeg. \*** needs LibreOffice.

**Pictures**: compress (also to an exact size), crop, resize, rotate, light and colour, annotate, remove or add a background, redact, share safely (removes location and camera details), collage, many to one PDF, copy text, read QR codes.

**Video and audio**: compress to a size, trim, split, join, speed, crop, video to GIF, save frames, remove the sound, save the sound.

**PDF**: merge, split, reorder, rotate and remove pages, crop, sign and fill, redact, compress, add or remove a password, page numbers, make a scan searchable, copy all text.

**Files**: float (a paperclip holds the files on top of everything until you drag them where they belong), share, copy, copy path, move, copy to, zip, open a terminal. Anything DropArc makes or moves can be undone.

**Quick panel**: clipboard history, screenshot, screen recording, colour picker, floating files, show desktop, emoji, keep awake, dark mode, focus, task view, mute, lock, music.

New files are saved next to the original (or in a folder you choose) and never replace anything.

## Limits worth knowing

- PDF to Word and other text formats keeps the text, not the exact layout. PDF to PowerPoint puts each page on a slide as a picture. There is no PDF to Excel.
- Remove background works on plain backdrops, not busy photos.
- Redacting a PDF turns its pages into pictures, so nothing hidden can be copied out.

## If the wheel doesn't open

Open DropArc > Settings > Help > **Show log**. It should say the mouse and keyboard hooks are installed. Drags that start in an app running as administrator can't be seen by DropArc; that is a Windows rule.

## For developers

You need Node LTS, pnpm, Rust (rustup) and Visual Studio Build Tools with "Desktop development with C++".

```
pnpm install
pnpm dev:desktop       run the app
pnpm build:desktop     build the installer (target/release/bundle/nsis)
pnpm test:engine       conversion and tool tests
pnpm test:desktop      app backend tests
```

- `crates/engine`: conversions and tools, no interface
- `apps/desktop`: the app (Tauri 2, React). See its README.
- `apps/web`: website
- `brand`: the logo as a vector and as a 4096 px picture
