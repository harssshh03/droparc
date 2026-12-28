import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { RefreshCw } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { pickFolder } from "../lib/actions";
import { invoke, type Helper, type Settings, type WheelKey } from "../lib/ipc";
import { Choice, Keys, Slider, Switch } from "../lib/ui";
import { errText, keyName, keysOf } from "../lib/util";

export type Save = (patch: Partial<Settings>) => Promise<void>;

export default function SettingsPage({ settings: s, save }: { settings: Settings; save: Save }) {
  const [error, setError] = useState("");
  const [log, setLog] = useState("");
  const set = (p: Partial<Settings>) => save(p).then(() => setError(""), (e) => setError(errText(e)));
  return (
    <>
      {error && (
        <p role="alert" className="card mb-2 border-bad/40 p-3 text-bad">
          {error}
        </p>
      )}
      <Group title="Keys">
        {WHEELS.map(([id, label]) => (
          <Row key={id} label={label}>
            <Choice label={`${label} key`} value={s[id]} onChange={(k) => set(swap(s, id, k))} options={(["shift", "ctrl", "alt"] as const).map((k) => [k, keyName(k)])} />
          </Row>
        ))}
        <Row label="Quick panel">
          <ShortcutInput label="Quick panel shortcut" value={s.panel_shortcut} onChange={(panel_shortcut) => set({ panel_shortcut })} />
        </Row>
        <Row label="Screen stickers">
          <ShortcutInput label="Screen stickers shortcut" value={s.sticker_shortcut} onChange={(sticker_shortcut) => set({ sticker_shortcut })} />
        </Row>
      </Group>
      <Group title="Files">
        <Row label="Save to" hint={s.output_folder ?? "Next to the original file"}>
          {s.output_folder && (
            <button className="btn sm" onClick={() => set({ output_folder: null })}>
              Reset
            </button>
          )}
          <button className="btn sm" onClick={() => pickFolder().then((f) => void (f && set({ output_folder: f })))}>
            Choose
          </button>
        </Row>
        <div className="grid grid-cols-2 gap-6 py-3">
          <Later value={s.quality} onSave={(quality) => set({ quality })}>
            {(v, on) => <Slider label="Picture quality" value={v} min={40} max={100} onChange={on} show={`${v}%`} />}
          </Later>
          <Later value={s.pdf_dpi} onSave={(pdf_dpi) => set({ pdf_dpi })}>
            {(v, on) => <Slider label="PDF sharpness" value={v} min={72} max={300} step={12} onChange={on} show={`${v} dpi`} />}
          </Later>
        </div>
      </Group>
      <Group title="App">
        <Row label="Start with Windows">
          <Startup />
        </Row>
        <Row label="Sounds">
          <Switch label="Sounds" on={s.sound} onChange={(sound) => set({ sound })} />
        </Row>
        <Row label="Clipboard history" hint="Text only, forgotten when DropArc closes">
          <Switch label="Clipboard history" on={s.clipboard_history} onChange={(clipboard_history) => set({ clipboard_history })} />
        </Row>
      </Group>
      <Group title="Free helpers">
        <Helpers />
        <Row label="HEIC photos" hint="Microsoft's free add-on for iPhone photos">
          <button className="btn sm" onClick={() => invoke("open_link", { id: "heic" })}>
            Open in Store
          </button>
        </Row>
      </Group>
      <Group title="Help">
        <Row label="Something not working?">
          <button className="btn sm" onClick={() => (log ? setLog("") : void invoke<string>("read_log").then(setLog))}>
            {log ? "Hide log" : "Show log"}
          </button>
        </Row>
        {log && <pre className="card max-h-64 overflow-auto p-3 text-[12px] whitespace-pre-wrap select-text">{log}</pre>}
        <Row label="Support DropArc">
          <button className="btn sm" onClick={() => invoke("open_link", { id: "support" })}>
            Buy me a coffee
          </button>
        </Row>
      </Group>
    </>
  );
}

const Group = ({ title, children }: { title: string; children: ReactNode }) => (
  <section className="mb-5">
    <h2 className="mb-1.5 px-1 !text-[13px] text-mute">{title}</h2>
    <div className="card px-3.5">{children}</div>
  </section>
);

const Row = ({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) => (
  <div className="flex min-h-12 items-center gap-3 border-b border-line py-2 last:border-0">
    <div className="min-w-0 flex-1">
      <div className="font-medium">{label}</div>
      {hint && <div className="truncate text-[13px] text-mute">{hint}</div>}
    </div>
    {children}
  </div>
);

const WHEELS = [
  ["convert_key", "Convert"],
  ["tools_key", "Tools"],
  ["files_key", "Files"],
] as const;
type WheelId = (typeof WHEELS)[number][0];

/** Every wheel has its own key, so taking another wheel's key hands over the old one. */
function swap(s: Settings, id: WheelId, key: WheelKey): Partial<Settings> {
  const other = WHEELS.find(([o]) => o !== id && s[o] === key)?.[0];
  return { [id]: key, ...(other && { [other]: s[id] }) };
}

/** Keeps a slider smooth and saves once it settles. */
function Later({ value, onSave, children }: { value: number; onSave: (v: number) => void; children: (v: number, on: (v: number) => void) => ReactNode }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  useEffect(() => {
    if (v === value) return;
    const t = setTimeout(() => onSave(v), 350);
    return () => clearTimeout(t);
  }, [v]);
  return children(v, setV);
}

/** Click, press the keys, done. */
function ShortcutInput({ value, onChange, label }: { value: string; onChange: (v: string) => void; label: string }) {
  const [rec, setRec] = useState(false);
  return (
    <button
      className="btn sm"
      aria-label={`${label}: ${value || "off"}. Click to change`}
      aria-pressed={rec}
      onClick={() => setRec(true)}
      onBlur={() => setRec(false)}
      onKeyDown={(e) => {
        if (!rec) return;
        e.preventDefault();
        if (e.key === "Escape") return setRec(false);
        if (e.key === "Backspace" || e.key === "Delete") return setRec(false), onChange("");
        if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
        if (!e.ctrlKey && !e.altKey) return;
        const key = e.code.replace(/^(Key|Digit)/, "");
        onChange([e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", key].filter(Boolean).join("+"));
        setRec(false);
      }}
    >
      {rec ? "Press Ctrl or Alt with a key" : value ? <Keys keys={keysOf(value)} /> : "Off"}
    </button>
  );
}

function Startup() {
  const [on, setOn] = useState<boolean | null>(null);
  const [store, setStore] = useState(false);
  useEffect(() => {
    void invoke<boolean>("is_packaged").then((p) => (p ? setStore(true) : isEnabled().then(setOn, () => setOn(false))));
  }, []);
  if (store)
    return (
      <button className="btn sm" onClick={() => invoke("open_link", { id: "startup" })}>
        Open Windows settings
      </button>
    );
  return <Switch label="Start with Windows" on={!!on} disabled={on === null} onChange={(v) => (v ? enable() : disable()).then(() => setOn(v), () => {})} />;
}

/** The optional programs, each with a one-click install. */
function Helpers() {
  const [list, setList] = useState<Helper[]>([]);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const load = (refresh: boolean) => invoke<Helper[]>("helpers", { refresh }).then(setList);
  useEffect(() => void load(false), []);
  const install = async (id: string) => {
    setBusy(id);
    setError("");
    try {
      await invoke("install_helper", { id });
    } catch (e) {
      setError(errText(e));
    }
    await load(true);
    setBusy("");
  };
  return (
    <>
      {list.map((h) => (
        <Row key={h.id} label={h.unlocks} hint={`${h.name}, free and open source`}>
          {h.installed ? (
            <span className="text-[13px] font-medium text-good">Installed</span>
          ) : (
            <>
              <button className="btn plain icon" title="Check again" aria-label={`Check for ${h.name} again`} disabled={!!busy} onClick={() => load(true)}>
                <RefreshCw size={15} />
              </button>
              <button className="btn sm" disabled={!!busy} onClick={() => install(h.id)}>
                {busy === h.id ? "Installing" : "Install"}
              </button>
            </>
          )}
        </Row>
      ))}
      {busy && <p className="py-2 text-[13px] text-mute">Windows may ask you to allow it. This can take a few minutes.</p>}
      {error && <p className="py-2 text-[13px] text-bad">{error}</p>}
    </>
  );
}
