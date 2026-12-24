# Phase 2 Prototype Results — Go + Wails v3 Migration

> **Honesty notice:** This Linux container has **neither `go` nor `rustc`/`cargo`**, and no Windows or macOS runtime. All Phase 2 files below are **written and structurally reviewed**, **not compiled or executed** here.

## Corrected Command Count (Verified from `apps/desktop/src-tauri/src/lib.rs`)
- Exact count: **50** `#[tauri::command]` functions (matching **50** entries in `tauri::generate_handler![...]`).

## Pinned Versions
- **Go:** `1.26.12` (`desktop-go/go.mod`)
- **Wails v3:** `github.com/wailsapp/wails/v3 v3.2.0` (GA Dec 24, 2026)

## Prebuilt Helper (`droparc-engine`) Strategy
1. **`crates/engine/src/bin/droparc-engine.rs`** added — newline-delimited JSON protocol over stdin/stdout with `--version`, `ping`, `targets`, `convert`, `pdf_info`, `pdf_split`, `pdf_redact`, `img_crop`, `img_redact`, progress events, and `catch_unwind` recovery (zero new crates, zero network/shell).
2. **`.github/workflows/build-engine.yml`** builds prebuilt binaries in CI for `windows-amd64`, `darwin-arm64`, and `darwin-amd64`.
3. **`desktop-go/scripts/fetch-engine.ps1`** downloads the prebuilt binary into `desktop-go/bin/` so you never compile Rust locally.
4. **`desktop-go/internal/bridge/engine.go`** manages the bundled subprocess with `context.Context` cancellation, per-request timeout, progress callback, panic recovery, and `Close()` kill on app shutdown.

## File Drag-and-Drop in Wails v3
- **Inbound (Explorer/Finder → Overlay / Shelf):** Wails v3 provides native OS file drops via `EnableFileDrop: true` on window options + `events.Common.WindowFilesDropped` (emitting `files-dropped` with full OS paths).
- **Outbound (Float Shelf → Explorer/Finder/other apps):** Wails v3 has no built-in native outbound `DoDragDrop` / `NSDraggingSession` API — handled by thin native Go shims (`dragout_windows.go` OLE `CF_HDROP` and `dragout_darwin.go` AppKit `NSDraggingSession`), with clipboard copy fallback.

## Redaction Test
- **`desktop-go/internal/engine/redact_verify_test.go`** verifies solid-box redaction via `droparc-engine` permanently overwrites pixels to `(0, 0, 0)`, preserves outside pixels, and leaves the original file intact.

## Platform Status
| Target | Prototype Written | Compiled / Tested Here? |
| --- | --- | --- |
| **Windows 10/11** | `overlay_windows.go` (zero-CGo `golang.org/x/sys/windows` hooks, `slingExtraInfo` nudge tag, zero hot-path disk I/O), `fetch-engine.ps1` | **No** (no `go` / Windows here) |
| **macOS** | `apps/desktop/macos/test-mac-overlay.swift` (AppKit `NSPanel` + `NSEvent` + `AXIsProcessTrusted`) | **No** (no macOS here) |
| **Helper CLI** | `crates/engine/src/bin/droparc-engine.rs` + `.github/workflows/build-engine.yml` | **No** (no `cargo` here) |

## Next Step (After You Approve Phase 2 Results)
Run CI workflow `build-engine.yml` on GitHub, download the helper via `fetch-engine.ps1`, run `go test -race ./...` inside `desktop-go/`, and confirm before I begin **Phase 3** full migration.
