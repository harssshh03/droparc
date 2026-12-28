# Test checklist

## Automatic

```
pnpm test:engine
pnpm test:desktop
```

## By hand, before a release

These need a real mouse, a real desktop or a helper program.

**Wheel**
- [ ] Click a file in Explorer, tap Shift: the wheel opens at the pointer. Click PDF. Same with Ctrl, Alt, several files, a second Explorer tab, and on the Desktop.
- [ ] Ctrl+C, Ctrl+click, Shift+click, Ctrl+scroll, renaming a file and Alt+Tab don't open a wheel. Alt doesn't open Explorer's own menu.
- [ ] With the wheel open: the same key, Esc and a click outside close it.
- [ ] Drag a file in Explorer with a mouse, tap Shift: the wheel opens at the pointer. Same with a touchpad, and from the Desktop.
- [ ] Drop on PDF: the new file appears next to the original, and the original is still there. Undo removes the new one.
- [ ] Ctrl opens Tools, Alt opens Files. Tapping another key switches. Drop in the middle: nothing happens.
- [ ] Ctrl or Shift held before the drag (selecting files) doesn't open a wheel.
- [ ] Near a screen edge, and on a second monitor with different scaling.
- [ ] Drop several files at once.

**Tools**
- [ ] One picture, one PDF, one video and one sound through each tool.
- [ ] Sign a PDF, then open it in another reader.
- [ ] Merge and reorder by dragging.

**Quick panel**
- [ ] Ctrl+Shift+Space from another app. Try each key.
- [ ] Clipboard history stays empty after copying from a password manager.

**Float**
- [ ] Drop files on Float, add more, drag them out to a folder and into an email. The paperclip moves it.

**Setup**
- [ ] First start on a clean Windows account. Drop a video: the note offers ffmpeg, installs it, then converts.
