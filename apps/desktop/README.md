# DropArc desktop

Tauri 2 (Rust) with a React interface. Run and build commands are in the main README.

## Interface (`src`)

One page, several windows. `main.tsx` picks the view from the address (`#wheel`, `#tool` and so on) and loads only that view's code.

| Folder | What is in it |
|---|---|
| `windows/` | Main window, settings, wheel with its notes, floating files, quick panel |
| `studio/` | The tool panel: `images`, `pdfs` and `media` tools, plus the shared drawing sheet, crop boxes and drag-to-sort list |
| `lib/tools.ts` | The list of tools. The wheel, home page and tool panel all read it. |
| `lib/Disc.tsx`, `lib/Demo.tsx` | The drawing of the wheel, and the short film on the home page that uses it |
| `lib/ipc.ts` | Every call to the backend goes through here |

## Backend (`src-tauri/src`)

| File | Job |
|---|---|
| `lib.rs` | Start-up, tray, shortcuts, the wheel's life cycle |
| `hook.rs` | Notices the three wheel keys, tapped on their own or during a drag, and takes the small screen picture that makes the wheel look like glass. It does no slow work. |
| `selection.rs` | Asks File Explorer which files are selected. |
| `jobs.rs` | Runs every tool: progress, cancel, history, undo |
| `windows.rs` | Creates windows when they are first needed |
| `clip.rs`, `share.rs`, `system.rs` | Clipboard, share window, system actions |
| `settings.rs`, `logfile.rs` | Settings, history and log in `%LOCALAPPDATA%\DropArc` |

## Adding a tool

1. Write the function in `crates/engine` and a test for it.
2. Add an `Op` in `jobs.rs`.
3. Add an entry in `lib/tools.ts`. If it needs options, add a panel in `studio/`.

## Things that are easy to get wrong

- Create windows from `async` commands only. A normal command deadlocks on Windows.
- The wheel is parked off screen, not hidden. A hidden window can't receive a drag quickly enough.
- Browser drag and drop is off, because Windows file drops replace it. Use pointer events, as in `studio/Sort.tsx`.
- The wheel's window doubles as the note at the bottom of the screen. Jobs run there, so they go on while a new wheel opens.
- The tool panel is hidden instead of closed, so the next tool opens at once.
- See-through areas of a window still catch the mouse. Keep a window as small as what it shows.
- The interface can only show files the backend allows one by one (`windows::allow`).
