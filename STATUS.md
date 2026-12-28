# Status: version 0.3.0

28 December 2026. Windows only; macOS comes later.

## Tested

| Part | How |
|---|---|
| Conversions: pictures, PDF, documents, spreadsheets, subtitles, archives | Automatic tests |
| Picture tools, PDF tools, reading text and QR codes, file actions | Automatic tests |
| Every window | Opened in the real app |
| Drawing, stickers, crop, redact, page sorting, signing, trim handles | Pointer tests in a browser with a stand-in backend |
| Undo, history, settings carried over from 0.2 | Real app |

## Not tested yet

| Part | Why |
|---|---|
| Video and audio on real files | ffmpeg wasn't installed. Only the calculations behind it are tested. |
| PowerPoint to PDF or pictures | LibreOffice wasn't installed |
| Dragging from File Explorer onto the wheel | Needs a real mouse |
| Dragging out of the shelf, the share window, picking a colour | Need a person at the PC |
| Installing the helpers from the app | Changes the PC |
| Store package (MSIX) | Not built |

`TEST.md` has the steps for these.

## Known limits

- PDF to Word keeps text, not layout. PDF to PowerPoint makes picture slides. There is no PDF to Excel.
- Remove background needs a plain backdrop.
- Redacted PDFs become pictures.
- HEIC and AVIF need Microsoft's codec.
- Text added by "Make searchable" covers Western European letters only.

## To do

- The website (`apps/web`) can't be built: `package.json` and several components are missing.
- `desktop-go` is an older prototype that doesn't match this version.
- The Store listing is still registered as Fluxo (`msix/identity.json`, manifest names). Change it in Partner Center first.
