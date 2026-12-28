import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AppWindow, Camera, ClipboardList, Coffee, FolderOpen, Lock, Moon, Paperclip, Pause, Pipette, Search, SkipBack, SkipForward, Smile, Sticker, Target, Trash2, Video, VolumeX,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { invoke, useEvent } from "../lib/ipc";
import { errText, useSettings } from "../lib/util";

type State = { awake: boolean; dark: boolean; clipboard: boolean };
type Act = { key: string; id: string; label: string; icon: LucideIcon; on?: boolean };

declare global {
  interface Window {
    EyeDropper?: new () => { open(): Promise<{ sRGBHex: string }> };
  }
}

/** Things to do from anywhere, without a file. Every tile has a one-key shortcut. */
export default function Panel() {
  const { settings, save } = useSettings();
  const [state, setState] = useState<State>({ awake: false, dark: false, clipboard: false });
  const [clips, setClips] = useState<string[] | null>(null);
  const [query, setQuery] = useState("");
  const [note, setNote] = useState("");
  const [color, setColor] = useState("");
  const search = useRef<HTMLInputElement>(null);

  const refresh = () => {
    void invoke<State>("system_state").then(setState);
    setClips(null);
    setQuery("");
    setNote("");
  };
  useEffect(refresh, []);
  useEvent("panel-open", refresh);
  useEffect(() => {
    if (clips) search.current?.focus();
  }, [clips]);

  const acts: Act[] = [
    { key: "1", id: "clipboard", label: "Clipboard", icon: ClipboardList },
    { key: "2", id: "screenshot", label: "Screenshot", icon: Camera },
    { key: "3", id: "record", label: "Record screen", icon: Video },
    { key: "4", id: "color", label: "Pick a colour", icon: Pipette },
    { key: "5", id: "stickers", label: "Stickers", icon: Sticker },
    { key: "6", id: "float", label: "Floating files", icon: Paperclip },
    { key: "7", id: "play", label: "Play or pause", icon: Pause },
    { key: "8", id: "emoji", label: "Emoji", icon: Smile },
    { key: "A", id: "awake", label: state.awake ? "Staying awake" : "Keep awake", icon: Coffee, on: state.awake },
    { key: "D", id: "dark", label: "Dark mode", icon: Moon, on: state.dark },
    { key: "F", id: "focus", label: "Focus", icon: Target },
    { key: "T", id: "taskview", label: "Task view", icon: AppWindow },
    { key: "M", id: "mute", label: "Mute", icon: VolumeX },
    { key: "L", id: "lock", label: "Lock", icon: Lock },
    { key: "O", id: "open", label: "Open DropArc", icon: FolderOpen },
  ];
  const music: Act[] = [
    { key: "J", id: "prev", label: "Previous track", icon: SkipBack },
    { key: "N", id: "next", label: "Next track", icon: SkipForward },
  ];

  const hide = () => getCurrentWindow().hide();
  const run = async (id: string) => {
    try {
      switch (id) {
        case "clipboard":
          return setClips(await invoke<string[]>("clipboard_items"));
        case "color": {
          if (!window.EyeDropper) throw new Error("The colour picker isn't available on this PC");
          await invoke("panel_hold", { on: true });
          const c = (await new window.EyeDropper().open().catch(() => null))?.sRGBHex;
          await invoke("panel_hold", { on: false });
          if (!c) return;
          await invoke("copy_text", { text: c.toUpperCase() });
          setColor(c);
          return setNote(`${c.toUpperCase()} copied`);
        }
        case "stickers":
          await hide();
          return await invoke("stickers_mode", { edit: true });
        case "float":
          if (!(await invoke<string[]>("float_get")).length) return setNote("Nothing is floating. Drop a file on Float in the file wheel.");
          await hide();
          return await invoke("show_float");
        case "open":
          await hide();
          return await invoke("open_main");
        default:
          await invoke("system_action", { id });
      }
    } catch (e) {
      setNote(errText(e));
    }
  };

  const shown = clips?.filter((c) => c.toLowerCase().includes(query.toLowerCase())) ?? [];
  const copy = async (text?: string) => {
    if (!text) return;
    await invoke("copy_text", { text });
    await hide();
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") return clips ? setClips(null) : void hide();
    if (clips || e.ctrlKey || e.altKey || e.metaKey) return;
    const a = [...acts, ...music].find((x) => x.key === e.key.toUpperCase());
    if (a) {
      e.preventDefault();
      void run(a.id);
    }
  };
  const keyRef = useRef(onKey);
  keyRef.current = onKey;
  useEffect(() => {
    const f = (e: KeyboardEvent) => keyRef.current(e);
    addEventListener("keydown", f);
    return () => removeEventListener("keydown", f);
  }, []);

  return (
    <div className="flex h-full flex-col p-3">
        {clips ? (
          <>
            <div className="mb-2 flex gap-2">
              <label className="relative flex-1">
                <Search size={16} className="absolute top-2.5 left-3 text-mute" />
                <input ref={search} className="field pl-9" placeholder="Search what you copied" value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === "Enter" && copy(shown[0])} />
              </label>
              {!!clips.length && (
                <button className="btn" onClick={() => (void invoke("clipboard_clear"), setClips([]))}>
                  <Trash2 size={15} /> Clear
                </button>
              )}
            </div>
            <div className="flex-1 space-y-1 overflow-y-auto">
              {shown.map((c, i) => (
                <button key={i} className="block w-full rounded-[10px] px-3 py-2 text-left text-[13px] hover:bg-soft focus-visible:bg-soft" onClick={() => copy(c)}>
                  <span className="line-clamp-2 break-words whitespace-pre-wrap">{c}</span>
                </button>
              ))}
              {!shown.length && (
                <div className="grid h-full place-items-center text-center text-[13px] text-mute">
                  {state.clipboard ? (
                    clips.length ? "Nothing matches" : "Text you copy will show up here"
                  ) : (
                    <div className="max-w-72 space-y-3">
                      <p>Clipboard history is off. When on, copied text is kept in memory only, and is gone when DropArc closes.</p>
                      <button className="btn main" onClick={() => settings && save({ clipboard_history: true }).then(() => setState((s) => ({ ...s, clipboard: true })), (e) => setNote(errText(e)))}>
                        Turn on
                      </button>
                    </div>
                  )}
                </div>
              )}
            </div>
          </>
        ) : (
          <div className="grid flex-1 grid-cols-5 grid-rows-3 gap-1.5">
            {acts.map((a) => (
              <button key={a.id} onClick={() => run(a.id)} aria-pressed={a.on} className={`relative flex flex-col items-center justify-center gap-2 rounded-xl text-[12.5px] font-medium hover:bg-white/90 ${a.on ? "bg-acc-soft text-acc" : ""}`}>
                <a.icon size={24} strokeWidth={1.7} />
                {a.label}
                <span className="absolute top-1.5 right-2 text-[11px] text-mute">{a.key}</span>
              </button>
            ))}
          </div>
        )}
        <footer className="mt-2 flex h-9 items-center gap-1 border-t border-line pt-2 text-[13px] text-mute">
          {color && <span className="ml-1 size-4 rounded-full border border-line" style={{ background: color }} />}
          <span role="status" className="flex-1 truncate px-1">
            {note || (clips ? "Enter copies the first one, Esc goes back" : "Press the key shown on a tile")}
          </span>
          {!clips &&
            music.map((m) => (
              <button key={m.id} className="btn plain icon" title={`${m.label} (${m.key})`} aria-label={m.label} onClick={() => run(m.id)}>
                <m.icon size={16} />
              </button>
            ))}
        </footer>
    </div>
  );
}
