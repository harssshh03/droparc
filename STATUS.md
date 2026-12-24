# DropArc (formerly Fluxo) — STATUS.md

> **Honesty notice:** Prepared in a Linux container without `rustc`/`cargo`, Windows 10/11, or macOS. Only the icon renders generated from your `sling-icon.svg` were visually inspected here. Everything requiring Rust compilation or native OS execution is marked **written, untested**.

## Feature Matrix

| Area | Feature | Status | Notes |
| --- | --- | --- | --- |
| **Icons** | `sling-icon.svg` → app, taskbar, tray, Store, web | **tested** | Generated at 4× supersampled antialiased resolution and visually inspected (`logo.png`, `Wide310x150Logo.png`). |
| **Tests** | DOCX unit test fix (`every_image_target_produces_a_decodable_file`) | **written, untested** | Validates `DOCX` as a Word ZIP archive (`[Content_Types].xml` + `word/document.xml`). |
| **Security** | Markdown & HTML local-image path traversal fix | **written, untested** | Shared `util::safe_local_path` + `markdown_blocks_image_path_traversal` test. |
| **Step 1** | Windows touchpad wheel fix + stage logging + Test Wheel button | **written, untested** | Ignores only `SLING_EXTRA_INFO` nudge, Win11 Explorer XAML classes, `8px` threshold, staggered nudge, `180ms` leave debounce. |
| **Step 2** | Warm frosted coral-to-violet theme (`#FF6B4A → #E14F8A → #7C3AED`) | **written, untested** | Applied to desktop & website; `brand.ts` centralizes name; `identity.json` unchanged. |
| **Step 3** | Pure-Rust conversions (Images + PDF/DOCX, PDF, Docs + PNG/JPG, Sheets, Subtitles, Archives) | **written, untested** | Single `REGISTRY` source of truth + `shared_targets()`. |
| **Step 3** | **HEIC / AVIF read & write** (`crates/engine/src/oscodec.rs`) | **written, untested** | Wired to macOS `sips` (ImageIO) & Windows WinRT `Windows.Graphics.Imaging` (zero GPL). Automatically hidden in `targets()` if codec unavailable. |
| **Step 3** | **SVG input** (`crates/engine/src/svg.rs`) | **written, untested (feature-gated)** | Pure-Rust `resvg` (MPL-2.0) behind `svg-resvg` feature so existing `Cargo.lock` stays intact. Enable locally with `cargo add resvg --optional`. |
| **Step 3** | **PAGES, RTFD, PPT, PPTX** (`engines.rs` + `lib.rs`) | **written, untested** | Wired through `engines::run_libreoffice_convert()` (never uses shell string). Automatically hidden in `targets()` unless user-installed LibreOffice (MPL-2.0, never bundled) is detected. |
| **Step 4** | **Crop, Add BG, Redact, Annotate, Compress, Metadata, Edit** (`ToolPanel.tsx` + `imgtools.rs`) | **written, untested** | Live previews, 8 draggable Crop handles, live Add BG preview, drag-to-draw Redact (permanent pixel destruction + metadata wipe), HTML5 Annotate canvas (Undo/Redo), Compress (never saves larger), Metadata strip, live Edit filters. |
| **Step 5** | **PDF Tools** (`pdftools.rs` + `ToolPanel.tsx` + `Overlay.tsx`) | **written, untested** | Preview, crop (`A4`, `Letter`, `1:1`, `16:9`, `4:3`), rotate, delete/reorder, split, merge, true pixel-destroying redaction. |
| **Step 5** | **PDF vector text-preserving rotate** (`crates/engine/src/pdfvector.rs`) | **written, untested (feature-gated)** | `lopdf` (MIT) behind `vector-pdf` feature so existing `Cargo.lock` stays intact. Enable locally with `cargo add lopdf --optional`. |
| **Step 6** | **Float Shelf outbound drag** (`shelfDrag.ts` + `Shelf.tsx`) | **written, untested** | Dynamically uses `@crabnebula/tauri-plugin-drag` (MIT/Apache-2.0) if installed; cleanly falls back to OS clipboard copy (`CF_HDROP` / `NSPasteboard`) so nothing is broken. |
| **Step 6** | **macOS drag overlay** (`overlay_macos.rs`) | **not done (macOS required)** | Compilation-safe AppKit `NSPanel`/`NSEvent` scaffold; requires macOS runner to link `objc2` and test Accessibility + Finder drag. |
| **Step 7** | **Website (`apps/web`)** | **written, untested** | Coral-to-violet theme + `sling-icon.svg`; does not claim macOS support is tested. |

## Dependency Licenses (Permissive Only — Zero GPL/AGPL)
- Active crates: `image` (MIT/Apache-2.0), `csv` (MIT/Unlicense), `flate2` (MIT/Apache-2.0), `pulldown-cmark` (MIT), `calamine` (MIT), `krilla` (Apache-2.0/MIT), `fontdb` (MIT), `scraper` (ISC), `ego-tree` (ISC), `encoding_rs` (Apache-2.0/MIT), `rustybuzz` (MIT), `ttf-parser` (MIT/Apache-2.0), `tar` (MIT/Apache-2.0), `zip` (MIT), `hayro` (Apache-2.0/MIT), `pdf-extract` (MIT), `rust_xlsxwriter` (MIT/Apache-2.0), `roxmltree` (MIT/Apache-2.0), `tauri` (MIT/Apache-2.0), `serde`/`serde_json` (MIT/Apache-2.0), `windows-sys` (MIT/Apache-2.0).
- Optional feature crates (not yet added to `Cargo.lock`): `resvg` (MPL-2.0), `lopdf` (MIT), `tauri-plugin-drag` (MIT/Apache-2.0).
- Optional external tool: LibreOffice (MPL-2.0, **never bundled**).
