# Test checklist

## Automatic

```
pnpm test:engine
pnpm test:desktop
```

## By hand, before a release

These need a real mouse, a real desktop or a helper program.

**Wheel**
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

**Stickers**
- [ ] Ctrl+Shift+S: add, move, turn, resize. Done: clicks reach the app underneath.
- [ ] Restart DropArc: the stickers are still there.

**Quick panel**
- [ ] Ctrl+Shift+Space from another app. Try each key.
- [ ] Clipboard history stays empty after copying from a password manager.

**Float**
- [ ] Drop files on Float, add more, drag them out to a folder and into an email. The paperclip moves it.

**Setup**
- [ ] First start on a clean Windows account. Drop a video: the note offers ffmpeg, installs it, then converts.
