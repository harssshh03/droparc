# Laptop Test Checklist (`TEST.md`)

Run from the unzipped project root (`fluxo/`).

## 1. Engine Tests (must pass first)
```powershell
pnpm test:engine
```
Checks:
- `every_image_target_produces_a_decodable_file` validates `DOCX` as a Word ZIP (`[Content_Types].xml` + `word/document.xml`).
- `markdown_blocks_image_path_traversal` rejects `../secret.png`, `..%2Fsecret.png`, `/etc/passwd`.
- `image_to_docx_and_doc_to_images`, `shared_targets_intersection_works`, and `imgtools_crop_bg_compress_redact_metadata_edit` all pass.

## 2. Launch Desktop App (Windows 10/11)
```powershell
pnpm install
pnpm dev:desktop
```
Check:
- Window, taskbar, and system tray show your **coral/cream/plum `sling-icon.svg`**.
- Theme is warm frosted coral-to-violet (zero blue/dark flat styling).

## 3. Wheel & Touchpad Drag Test
1. Click **Test Wheel** → centered frosted wheel opens with sample PDF formats, hover raises & fills with coral-to-violet, click shows `Test OK`, `Esc` cancels.
2. In File Explorer, drag a **PDF** with your laptop touchpad, tap **Shift**, drop on **JPG** → `<name>.jpg` appears beside the PDF (original untouched).
3. Click **Troubleshooting log** (`%LOCALAPPDATA%\DropArc\droparc.log`) and verify `[stage]` lines appear for `mouse down`, `drag detected`, `modifier detected`, `overlay position`, `files received`, and `drop picked`.

## 4. Image Tools, PDF Tools & Float Shelf
- Drag an image, tap **Shift**, click **Tools** (or press `Tab`): test **Crop** (drag corner/edge handles), **Add BG** (live preview + `Save with Background`), **Redact** (drag boxes + `Apply`), **Annotate** (pen/highlighter/box/arrow/text + Undo/Redo), **Compress**, **Metadata**, **Edit** (live transform/filter preview).
- Drag a PDF, tap **Shift**, click **PDF Tools**: test page preview, **Crop PDF (A4)**, **Rotate 90°**, **Split All**, **Delete Page**.
- Drag any file, tap **Ctrl**: test **Share**, **Float**, **Copy**, **Move**, **Copy Path**, **Terminal**.

## 5. Send Back Any Errors
Paste any compiler/runtime error from `pnpm test:engine` or `pnpm dev:desktop`, plus the last 30 lines of **Troubleshooting log**, and I will fix all of them and resend the complete zip.
