# DropArc — Pure Go + Wails v3

100% pure-Go rewrite of **DropArc** (`desktop-go/`): **zero Rust**, **zero CGo on Windows**, **zero GitHub Actions required**, and **zero user-installed tools** (no Poppler, no LibreOffice).

The original Rust implementation in `crates/engine/` and `apps/desktop/src-tauri/` is kept **untouched** as the behavior reference.

## Quick Start on Windows (PowerShell)

Run from the repo root (`D:\projects\droparc`):

```powershell
# 1. Switch to your migration branch
git checkout -b go-migration

# 2. Fetch Go modules (pinned versions, permissive licenses only)
cd desktop-go
go mod tidy

# 3. Vet & run unit tests (skip -race if your PATH has 32-bit GCC)
go vet -unsafeptr=false ./...
go test -v ./internal/engine/...

# 4. Build the existing React frontend into desktop-go/frontend/dist
cd ..\apps\desktop
pnpm install
pnpm build
New-Item -ItemType Directory -Force -Path ..\..\desktop-go\frontend\dist | Out-Null
Copy-Item -Recurse -Force dist\* ..\..\desktop-go\frontend\dist\

# 5. Build standalone Windows .exe locally (zero CGo, zero Rust)
cd ..\..\desktop-go
$env:CGO_ENABLED="0"
$env:GOOS="windows"
$env:GOARCH="amd64"
go build -ldflags="-H=windowsgui -s -w" -o build\DropArc.exe .

# 6. Run DropArc
.\build\DropArc.exe
```

## Notes

- **No overwrite guarantee:** `ReserveOutput` / `WriteAtomicNoOverwrite` always writes beside the input as `name.ext`, `name (1).ext`, ...
- **Panic recovery & concurrency:** `RunSafe` caps concurrent workers (`3`) and converts panics into returned errors.
- **Redaction safety:** `PdfRedact` rasterizes pages via PDFium WebAssembly (`wazero`), paints opaque black over redacted regions, and writes a fresh **image-only PDF** containing zero surviving text objects. Tested by `TestPdfRedactionRemovesExtractableText`.
- **Frontend reuse:** `apps/desktop/src/ipc.ts` bridges all 50 commands and 5 events between Wails v3 and the Tauri v2 reference.
- See `PARITY_CHECKLIST.md` for every command, event, license, and remaining gap.
