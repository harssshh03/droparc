# DropArc Pure-Go + Wails v3 Parity Checklist

Generated from `apps/desktop/src-tauri/src/lib.rs` (50 `#[tauri::command]` functions, 5 events).
Rust code in `crates/engine/` and `apps/desktop/src-tauri/` is kept **untouched** as the behavior reference.

> **Verification note:** This Linux container has no `go`, `rustc`, Windows, or macOS toolchain. All newly added Go files below are **written, not compiled or executed** here. Run `go test ./...` locally on Windows to verify.

## Libraries (All Permissive, Zero CGo on Windows)

| Purpose | Module | Version | License | CGo on Windows |
| --- | --- | --- | --- | --- |
| Desktop shell / tray / multi-window | `github.com/wailsapp/wails/v3` | `v3.2.0` | MIT | No |
| PDF render, preview, text extract | `github.com/klippa-app/go-pdfium` (WebAssembly / `wazero`) | `v1.22.0` | MIT / Apache-2.0 | No |
| PDF merge, split, rotate, reorder, crop | `github.com/pdfcpu/pdfcpu` | `v0.14.0` | Apache-2.0 | No |
| WebP encode/decode | `github.com/gen2brain/webp` | `v0.5.5` | MIT | No |
| XLSX / XLSM read & write | `github.com/xuri/excelize/v2` | `v2.11.1` | BSD-3-Clause | No |
| BMP / TIFF / GIF / WebP decode | `golang.org/x/image` | `v0.27.0` | BSD-3-Clause | No |
| Win32 hooks / syscalls | `golang.org/x/sys` | `v0.33.0` | BSD-3-Clause | No |

*Note:* `github.com/gen2brain/webp` was archived read-only on Nov 26, 2026; it remains MIT-licensed and usable.

## Commands (50 / 50 Mapped in `internal/app/services.go`)

| # | Tauri Command | Go Method (`app.Service`) | Status |
| --- | --- | --- | --- |
| 1 | `registry_info` | `RegistryInfo` | Written (untested) |
| 2 | `detect_engines` | `DetectEngines` | Written (untested) |
| 3 | `targets_for` | `TargetsFor` | Written (untested) |
| 4 | `targets_for_many` | `TargetsForMany` | Written (untested) |
| 5 | `convert_file` | `ConvertFile` | Written (untested) |
| 6 | `undo_outputs` | `UndoOutputs` | Written (untested) |
| 7 | `tool_crop` | `ToolCrop` | Written (untested) |
| 8 | `tool_add_bg` | `ToolAddBg` | Written (untested) |
| 9 | `tool_compress` | `ToolCompress` | Written (untested) |
| 10 | `tool_read_metadata` | `ToolReadMetadata` | Written (untested) |
| 11 | `tool_strip_metadata` | `ToolStripMetadata` | Written (untested) |
| 12 | `tool_redact` | `ToolRedact` | Written (untested) |
| 13 | `tool_edit` | `ToolEdit` | Written (untested) |
| 14 | `tool_save_annotated` | `ToolSaveAnnotated` | Written (untested) |
| 15 | `get_pending_tool` | `GetPendingTool` | Written (untested) |
| 16 | `open_tool_window` | `OpenToolWindow` | Written (untested) |
| 17 | `pick_file` | `PickFile` | Written (untested) |
| 18 | `read_image_data_url` | `ReadImageDataURL` | Written (untested) |
| 19 | `pdf_info` | `PdfInfo` | Written (untested) |
| 20 | `pdf_preview` | `PdfPreview` | Written (untested) |
| 21 | `pdf_rotate` | `PdfRotate` | Written (untested) |
| 22 | `pdf_crop` | `PdfCrop` | Written (untested) |
| 23 | `pdf_reorder` | `PdfReorder` | Written (untested) |
| 24 | `pdf_split` | `PdfSplit` | Written (untested) |
| 25 | `pdf_merge` | `PdfMerge` | Written (untested) |
| 26 | `pdf_redact` | `PdfRedact` (rasterize → black fill → image-only PDF) | Written (untested) |
| 27 | `open_terminal` | `OpenTerminal` | Written (untested) |
| 28 | `action_copy_path` | `ActionCopyPath` | Written (untested) |
| 29 | `action_copy_files` | `ActionCopyFiles` | Written (untested) |
| 30 | `action_share` | `ActionShare` | Written (untested) |
| 31 | `action_move_files` | `ActionMoveFiles` | Written (untested) |
| 32 | `shelf_add` | `ShelfAdd` | Written (untested) |
| 33 | `shelf_get` | `ShelfGet` | Written (untested) |
| 34 | `shelf_remove` | `ShelfRemove` | Written (untested) |
| 35 | `shelf_clear` | `ShelfClear` | Written (untested) |
| 36 | `show_shelf` | `ShowShelf` | Written (untested) |
| 37 | `get_settings` | `GetSettings` | Written (untested) |
| 38 | `save_settings` | `SaveSettings` | Written (untested) |
| 39 | `macos_accessibility_ok` | `MacosAccessibilityOk` | Stub on macOS |
| 40 | `open_accessibility_settings` | `OpenAccessibilitySettings` | Written (untested) |
| 41 | `is_packaged` | `IsPackaged` | Written (untested) |
| 42 | `open_startup_settings` | `OpenStartupSettings` | Written (untested) |
| 43 | `hide_main` | `HideMain` | Written (untested) |
| 44 | `overlay_entered` | `OverlayEntered` | Written (untested) |
| 45 | `overlay_busy` | `OverlayBusy` | Written (untested) |
| 46 | `overlay_log` | `OverlayLog` | Written (untested) |
| 47 | `read_log_tail` | `ReadLogTail` | Written (untested) |
| 48 | `show_test_wheel` | `ShowTestWheel` | Written (untested) |
| 49 | `log_location` | `LogLocation` | Written (untested) |
| 50 | `hide_overlay` | `HideOverlay` | Written (untested) |

## Events (5 / 5 Mapped)

`overlay-reset`, `overlay-test`, `overlay-toggle-mode`, `tool-load`, `shelf-update`.

## Known Gaps vs. Rust Reference (Honest)

1. **DOCX/RTF/EPUB layout conversion** is not yet ported into `internal/engine/doc.go` (`TXT ↔ MD ↔ HTML` is implemented). Complex Office layout conversion remains in `crates/engine/src/` as reference.
2. **macOS global drag hooks (`CGEventTap`)** are currently a no-op stub in `internal/platform/overlay_darwin.go` so Windows/cross-platform pure-Go builds stay clean.
3. **Outbound OS drag-out** from Float Shelf is not built into Wails v3; inbound drops use `events.Common.WindowFilesDropped`.
4. **Windows `overlay_windows.go`** already compiled earlier on your Windows laptop after the `int32(-32000)` fix; the new files (`pdf.go`, `doc.go`, `imgtools_extra.go`, `services.go`, `main.go`, `actions_windows.go`, `engine_test.go`) have **not** been compiled yet.
