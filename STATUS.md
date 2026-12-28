# Status: version 0.4.2

28 December 2026. Windows only; macOS comes later.

## Tested

| Part | How |
|---|---|
| Conversions: pictures, PDF, documents, spreadsheets, subtitles, archives | Automatic tests |
| Picture tools, PDF tools, reading text and QR codes, file actions | Automatic tests |
| Main window, wheel notes, tool panels, floating files, quick panel | Opened and used in the real app |
| Drawing, crop, redact, page sorting, signing, trim handles, the three wheels | Pointer tests in a browser with a stand-in backend |
| The website, with the intro film and its sound | Built, then opened in a browser at desktop and phone size |
| A real mouse drag onto the wheel | Once, from a small test window. The new file appeared next to the original. |

## Not tested yet

| Part | Why |
|---|---|
| Dragging from File Explorer itself | Needs a person at the PC |
| Video and audio on real files | ffmpeg wasn't installed. Only the calculations behind it are tested. |
| PowerPoint to PDF or pictures | LibreOffice wasn't installed |
| Dragging floating files out, the share window, picking a colour | Need a person at the PC |
| Installing the helpers from the app | Changes the PC |
| Running the Store package (MSIX) | Built, not installed |

`TEST.md` has the steps for these.

## Known limits

- PDF to Word keeps text, not layout. PDF to PowerPoint makes picture slides. There is no PDF to Excel.
- Remove background needs a plain backdrop.
- Redacted PDFs become pictures.
- HEIC and AVIF need Microsoft's codec.
- Text added by "Make searchable" covers Western European letters only.

## To do

- The Store listing is still registered as Fluxo (`msix/identity.json` and the names in the manifest). Reserve "DropArc" in Partner Center, then change them.
- `desktop-go` is an older prototype that doesn't match this version.
- `vendor/wry` is a copy of a library with one fix: a dropped file is reported as copied, never as moved. Remove it once wry does this itself.
