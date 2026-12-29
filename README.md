<div align="center">

<img src="brand/logo.svg" width="72" alt="">

# DropArc

**Click a file. Tap a key. Pick.**

Convert, crop, compress, sign and share files, right where they are.<br>
Free for Windows 10 and 11. Nothing is uploaded.

[Website](https://droparc.vercel.app) · [Microsoft Store](https://apps.microsoft.com/detail/9P1T49TV1MCH)

<a href="film/droparc-intro.mp4"><img src="film/droparc-intro.webp" width="860" alt="The DropArc film: the logo stays in the middle while the world around it changes, from a wax seal to a vault door, and then shows what the app does"></a>

<sub>Click the film to watch it with sound.</sub>

</div>

## How it works

Click a file in File Explorer or on the desktop, then tap a key. A wheel opens at the pointer.

| Tap | Wheel |
|---|---|
| **Shift** | **Convert** to another format |
| **Ctrl** | **Tools** such as crop, compress and sign |
| **Alt** | **Files**: share, float, copy, move, zip |

Click a slice, and the new file appears next to the original, with Undo. Originals are never replaced.

You can also tap the key while you drag a file, and drop it on a slice. A key only counts when it is tapped on its own, so Ctrl+C and Shift+click work as always. All keys can be changed in Settings.

## What it does

- **Pictures**: compress (also to an exact size), crop, resize, rotate, annotate, remove or add a background, redact, remove location details, collage, copy text, read QR codes
- **PDF**: sign and fill, merge, split, reorder, crop, compress, redact, add or remove a password, page numbers, make a scan searchable
- **Video and audio**: compress, trim, split, join, change the speed, make a GIF, save or remove the sound
- **Float**: a paperclip holds files on top of everything until you drop them where they belong
- **Quick panel**: Ctrl+Shift+Space for clipboard history, screenshots, screen recording, a colour picker and more

<details>
<summary><b>All formats</b></summary>
<br>

| From | To |
|---|---|
| PNG, JPG, WEBP, HEIC¹, AVIF¹, SVG, BMP, TIFF, GIF, ICO | PNG, JPG, WEBP, PDF, GIF, BMP, TIFF, ICO, DOCX |
| PDF | DOCX, PPTX, JPG, PNG, TXT, MD, EPUB |
| DOCX, RTF, MD, TXT, HTML, EPUB | PDF, DOCX, TXT, MD, HTML, EPUB, PNG, JPG |
| XLSX, XLSM, XLS, ODS, CSV, TSV | PDF, XLSX, ODS, CSV, TSV |
| PPT, PPTX² | PDF, PNG, JPG |
| MP4, MOV, MKV, AVI, WEBM, M4V, WMV³ | MP4, MOV, GIF, MP3, M4A, WAV |
| M4A, MP3, WAV, AIFF, FLAC, OGG, OPUS, AAC, WMA³ | MP3, M4A, WAV, AIFF, FLAC |
| SRT, VTT | SRT, VTT, TXT |
| ZIP, TAR, GZ | ZIP, TAR, GZ |

¹ Needs Microsoft's free codec. ² Needs LibreOffice. ³ Needs ffmpeg.<br>
All are free, and DropArc offers to install them the first time you need them.

</details>

<details>
<summary><b>Good to know</b></summary>
<br>

- PDF to Word keeps the text, not the exact layout. PDF to PowerPoint puts each page on a slide as a picture. There is no PDF to Excel.
- Remove background works on plain backdrops, not busy photos.
- Redacting a PDF turns its pages into pictures, so nothing hidden can be copied out.
- DropArc stays in the tray, next to the clock. Right-click its icon to quit.
- The wheel doesn't open? Settings > Help > **Show log** should say that the mouse and keyboard hooks are installed. Windows hides drags that start in an app running as administrator.
- The app sends nothing. The website counts visits without cookies: [Privacy](https://droparc.vercel.app/privacy).
- macOS comes later.

</details>

## Build it

You need Node LTS, pnpm, Rust (rustup) and Visual Studio Build Tools with "Desktop development with C++".

```
pnpm install
pnpm dev:desktop       run the app
pnpm build:desktop     build the installer (target/release/bundle/nsis)
pnpm test:engine       conversion and tool tests
pnpm test:desktop      app backend tests
```

| Folder | What is in it |
|---|---|
| [`crates/engine`](crates/engine) | Conversions and tools, no interface |
| [`apps/desktop`](apps/desktop) | The app: Tauri 2 and React |
| [`apps/web`](apps/web) | The website |
| [`brand`](brand), [`film`](film) | The logo and the film |

[STATUS.md](STATUS.md) says what has been tested, and [TEST.md](TEST.md) how.

## License

[MIT](LICENSE). The bundled fonts and [`vendor/wry`](vendor/wry) keep their own licenses.
