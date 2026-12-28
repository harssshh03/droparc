import { APP_NAME, APP_TAGLINE, SUPPORT_URL } from "./brand";
import { useEffect, useState } from "react";
import { ipcInvoke as invoke, ipcIsAutostartEnabled as isEnabled, ipcSetAutostart } from "./ipc";
const enable = () => ipcSetAutostart(true);
const disable = () => ipcSetAutostart(false);

type RegistryEntry = {
  id: string;
  label: string;
  inputs: string[];
  outputs: string[];
  lossy: boolean;
  note: string;
};

type EngineStatus = {
  id: string;
  name: string;
  installed: boolean;
  path: string | null;
  install_hint: string;
  unlocks: string[];
};

type HistoryItem = {
  input: string;
  action: string;
  output: string;
  timestamp: number;
};

type Settings = {
  convert_key: string;
  actions_key: string;
  output_folder: string | null;
  quality: number;
  pdf_dpi: number;
  theme: string;
  sound: boolean;
  terminal_app: string;
  history: HistoryItem[];
};

const SETUP_KEY = "sling.setup.done";
const seen = () => {
  try {
    return localStorage.getItem(SETUP_KEY) === "1";
  } catch {
    return false;
  }
};

function Setup({ onDone }: { onDone: () => void }) {
  const [step, setStep] = useState(0);
  const [auto, setAuto] = useState(true);
  const [store, setStore] = useState(false);
  const [practiced, setPracticed] = useState(false);

  useEffect(() => {
    invoke<boolean>("is_packaged").then(setStore).catch(() => {});
    isEnabled().then(setAuto).catch(() => {});
  }, []);

  const finish = async () => {
    try {
      if (!store) {
        if (auto) await enable();
        else await disable();
      }
    } catch { /* browser preview */ }
    try {
      localStorage.setItem(SETUP_KEY, "1");
    } catch { /* ignore */ }
    try {
      await invoke("hide_main");
    } catch { /* browser preview */ }
    onDone();
  };

  return (
    <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center gap-5 p-6 text-center">
      {step === 0 && (
        <>
          <img src="/logo.png" alt="DropArc logo" className="mx-auto h-14 w-14 rounded-2xl" />
          <h1 className="text-2xl font-semibold">Welcome to {APP_NAME}</h1>
          <p className="text-sm mute">
            Local file conversion, image tools, and quick file actions right from your cursor. Offline, no account, no uploads.
          </p>
          <button onClick={() => setStep(1)} className="btn btn-primary mx-auto px-6 py-2.5">Continue</button>
        </>
      )}
      {step === 1 && (
        <>
          <h1 className="text-xl font-semibold">Try a 5-second practice drag</h1>
          <div className="card space-y-4 p-5">
            <div className="flex items-center justify-center gap-6">
              <div
                draggable
                onDragStart={(e) => e.dataTransfer.setData("text/plain", "sample.pdf")}
                className="cursor-grab rounded-xl border border-[var(--line-strong)] bg-[var(--surface-2)] px-4 py-3 text-xs font-semibold"
              >
                sample.pdf
              </div>
              <div
                onDragOver={(e) => e.preventDefault()}
                onDrop={() => setPracticed(true)}
                className={`rounded-full border-2 border-dashed px-6 py-3 text-xs font-semibold transition-colors ${
                  practiced
                    ? "border-[var(--acc)] bg-[var(--acc-soft)] text-[var(--acc)]"
                    : "border-[var(--line-strong)] mute"
                }`}
              >
                {practiced ? "Dropped → PNG" : "Drop here"}
              </div>
            </div>
            <p className="text-xs mute">
              In Explorer or Finder, drag any file and tap <span className="keycap">Shift</span> for Convert or <span className="keycap">Ctrl</span> for Actions.
            </p>
          </div>
          <button onClick={() => setStep(2)} className="btn btn-primary mx-auto px-6 py-2.5">Continue</button>
        </>
      )}
      {step === 2 && (
        <>
          <h1 className="text-xl font-semibold">Finish setup</h1>
          <p className="text-sm mute">
            DropArc stays in the system tray (Windows) or menu bar (macOS) when you close this window.
          </p>
          {store ? (
            <p className="text-xs mute">Manage launch at login in Windows Settings → Apps → Startup.</p>
          ) : (
            <label className="card mx-auto flex w-full max-w-xs cursor-pointer items-center justify-between px-4 py-3 text-sm">
              Start DropArc at login
              <input type="checkbox" checked={auto} onChange={(e) => setAuto(e.target.checked)} className="h-4 w-4 accent-[var(--acc)]" />
            </label>
          )}
          <button onClick={() => void finish()} className="btn btn-primary mx-auto px-6 py-2.5">Done</button>
        </>
      )}
      <div className="flex justify-center gap-1.5" aria-hidden>
        {[0, 1, 2].map((i) => (
          <span key={i} className={`h-1.5 w-1.5 rounded-full ${i === step ? "bg-[var(--acc)]" : "bg-[var(--line)]"}`} />
        ))}
      </div>
    </main>
  );
}

export default function App() {
  const [setup, setSetup] = useState(() => !seen());
  const [tab, setTab] = useState<"home" | "settings" | "formats" | "history">("home");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [registry, setRegistry] = useState<RegistryEntry[]>([]);
  const [engines, setEngines] = useState<EngineStatus[]>([]);
  const [logPath, setLogPath] = useState("");
  const [auto, setAuto] = useState(true);
  const [store, setStore] = useState(false);

  useEffect(() => {
    invoke<boolean>("is_packaged").then(setStore).catch(() => {});
    isEnabled().then(setAuto).catch(() => {});
    invoke<Settings>("get_settings").then((s) => {
      setSettings(s);
      document.documentElement.dataset.theme = s.theme;
    }).catch(() => {});
    invoke<RegistryEntry[]>("registry_info").then(setRegistry).catch(() => {});
    invoke<EngineStatus[]>("detect_engines").then(setEngines).catch(() => {});
  }, []);

  if (setup) return <Setup onDone={() => setSetup(false)} />;

  const updateSettings = async (patch: Partial<Settings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    setSettings(next);
    document.documentElement.dataset.theme = next.theme;
    try {
      await invoke("save_settings", { settings: next });
    } catch { /* ignore in browser preview */ }
  };

  return (
    <div className="flex min-h-screen flex-col bg-[var(--bg)] p-5">
      <header className="mb-4 flex items-center justify-between">
        <div className="flex items-center gap-2.5">
          <img src="/logo.png" alt="DropArc" className="h-8 w-8 rounded-lg" />
          <div>
            <h1 className="text-sm font-semibold leading-tight">{APP_NAME}</h1>
            <p className="text-[11px] mute">Local & offline</p>
          </div>
        </div>
        <button onClick={() => void invoke("show_shelf").catch((e) => setLogPath(`Error opening Float Shelf: ${String(e)}`))} className="btn btn-secondary py-1.5 text-xs">
          Float Shelf
        </button>
      </header>

      <nav className="mb-4 flex gap-1 rounded-xl border border-[var(--line)] bg-[var(--card)] p-1">
        {(["home", "settings", "formats", "history"] as const).map((t) => (
          <button
            key={t}
            onClick={() => setTab(t)}
            className={`flex-1 rounded-lg py-1.5 text-xs font-medium capitalize transition-colors ${
              tab === t ? "bg-[var(--acc)] text-white" : "text-[var(--mute)] hover:text-[var(--ink)]"
            }`}
          >
            {t}
          </button>
        ))}
      </nav>

      <main className="flex-1 space-y-3 overflow-y-auto">
        {tab === "home" && (
          <div className="card space-y-4 p-5 text-sm">
            <h2 className="text-base font-semibold">{APP_NAME} is running</h2>
            <p className="text-xs mute">It lives in your tray / menu bar. Close this window anytime.</p>
            <ol className="space-y-2 text-xs">
              <li>1. Drag files in File Explorer or Finder.</li>
              <li>2. Tap <span className="keycap">{settings?.convert_key ?? "shift"}</span> for Convert formats.</li>
              <li>3. Tap <span className="keycap">{settings?.actions_key ?? "ctrl"}</span> for Editing (Crop, BG, PDF Tools) & File Actions (Share, Float, Copy, Move, Path, Terminal).</li>
            </ol>
            <div className="flex flex-wrap gap-2 pt-2 text-xs">
              <button onClick={() => void invoke("show_test_wheel").catch((e) => setLogPath(`Error opening Test Wheel: ${String(e)}`))} className="btn btn-primary py-1.5 text-xs">Test Wheel</button>
              <button
                onClick={async () => {
                  try {
                    const p = await invoke<string | null>("pick_file", { filter: "image" });
                    if (p) await invoke("open_tool_window", { tool: "crop", path: p });
                  } catch (e) {
                    setLogPath(`Error opening Crop / BG: ${String(e)}`);
                  }
                }}
                className="btn btn-secondary py-1.5 text-xs"
              >
                Crop / BG
              </button>
              <button
                onClick={async () => {
                  try {
                    const p = await invoke<string | null>("pick_file", { filter: "pdf" });
                    if (p) await invoke("open_tool_window", { tool: "pdf", path: p });
                  } catch (e) {
                    setLogPath(`Error opening PDF Tools: ${String(e)}`);
                  }
                }}
                className="btn btn-secondary py-1.5 text-xs"
              >
                PDF Tools
              </button>
              <button onClick={() => void invoke("show_shelf").catch((e) => setLogPath(`Error opening Float Shelf: ${String(e)}`))} className="btn btn-secondary py-1.5 text-xs">Float Shelf</button>
              <button onClick={() => setSetup(true)} className="btn btn-secondary py-1.5 text-xs">Setup guide</button>
              <button onClick={() => void Promise.all([invoke<string>("log_location"), invoke<string>("read_log_tail")]).then(([p, t]) => setLogPath(`${p}\n\n${t}`))} className="btn btn-secondary py-1.5 text-xs">Troubleshooting log</button>
            </div>
            {SUPPORT_URL && (
              <a href={SUPPORT_URL} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1.5 text-xs font-medium text-[#2563eb] hover:underline">
                Support {APP_NAME} on Buy Me a Coffee
              </a>
            )}
            {logPath && <pre className="max-h-48 overflow-auto whitespace-pre-wrap select-text break-all rounded-lg bg-[var(--surface-2)] p-2.5 text-[10px] mute">{logPath}</pre>}
          </div>
        )}

        {tab === "settings" && settings && (
          <div className="card space-y-4 p-5 text-xs">
            <div className="grid grid-cols-2 gap-3">
              <label>
                Convert key
                <select value={settings.convert_key} onChange={(e) => void updateSettings({ convert_key: e.target.value })} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2 py-1.5">
                  <option value="shift">Shift</option>
                  <option value="ctrl">Ctrl</option>
                  <option value="alt">Alt / Option</option>
                </select>
              </label>
              <label>
                Actions key
                <select value={settings.actions_key} onChange={(e) => void updateSettings({ actions_key: e.target.value })} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2 py-1.5">
                  <option value="ctrl">Ctrl</option>
                  <option value="shift">Shift</option>
                  <option value="alt">Alt / Option</option>
                </select>
              </label>
            </div>
            <label className="block">
              Appearance
              <select value={settings.theme} onChange={(e) => void updateSettings({ theme: e.target.value })} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2 py-1.5">
                <option value="system">System</option>
                <option value="light">Light</option>
                <option value="dark">Dark</option>
              </select>
            </label>
            <label className="block">
              Default image quality: {settings.quality}%
              <input type="range" min={30} max={95} value={settings.quality} onChange={(e) => void updateSettings({ quality: +e.target.value })} className="mt-1 w-full accent-[var(--acc)]" />
            </label>
            <label className="block">
              PDF render DPI
              <select value={settings.pdf_dpi} onChange={(e) => void updateSettings({ pdf_dpi: +e.target.value })} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2 py-1.5">
                <option value={144}>144 DPI (Fast)</option>
                <option value={216}>216 DPI (Balanced)</option>
                <option value={300}>300 DPI (Print quality)</option>
              </select>
            </label>
            {store ? (
              <button onClick={() => void invoke("open_startup_settings").catch((e) => setLogPath(`Error opening startup settings: ${String(e)}`))} className="btn btn-secondary w-full text-xs">Change startup in Windows Settings</button>
            ) : (
              <label className="flex cursor-pointer items-center justify-between pt-1">
                Start DropArc at login
                <input
                  type="checkbox"
                  checked={auto}
                  onChange={async (e) => {
                    const v = e.target.checked;
                    setAuto(v);
                    try { if (v) await enable(); else await disable(); } catch { /* ignore */ }
                  }}
                  className="h-4 w-4 accent-[var(--acc)]"
                />
              </label>
            )}
            <div className="space-y-2 border-t border-[var(--line)] pt-3">
              <p className="font-semibold">Optional External Engines</p>
              {engines.map((en) => (
                <div key={en.id} className="rounded-lg border border-[var(--line)] bg-[var(--surface-2)] p-2.5">
                  <div className="flex items-center justify-between font-medium">
                    <span>{en.name}</span>
                    <span className={en.installed ? "text-[var(--acc)]" : "mute"}>{en.installed ? "Detected" : "Not installed"}</span>
                  </div>
                  <p className="mt-1 text-[11px] mute">{en.path ?? en.install_hint}</p>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "formats" && (
          <div className="space-y-2">
            {registry.map((r) => (
              <div key={r.id} className="card p-3 text-xs">
                <div className="flex items-center justify-between">
                  <span className="font-semibold">{r.label}</span>
                  {r.lossy && <span className="mute text-[10px]">lossy possible</span>}
                </div>
                <p className="mt-1 text-[11px] mute">In: {r.inputs.map((x) => x.toUpperCase()).join(", ")}</p>
                <p className="text-[11px] mute">Out: {r.outputs.join(", ")}</p>
                <p className="mt-1 text-[11px] mute">{r.note}</p>
              </div>
            ))}
          </div>
        )}

        {tab === "history" && (
          <div className="card p-4 text-xs">
            {!settings?.history.length ? (
              <p className="py-6 text-center mute">No recent conversions yet.</p>
            ) : (
              <div className="space-y-2">
                {settings.history.map((h, i) => (
                  <div key={`${h.timestamp}-${i}`} className="flex items-center justify-between gap-2 rounded-lg bg-[var(--surface-2)] px-3 py-2">
                    <span className="truncate font-medium">{h.input.split(/[\\/]/).pop()}</span>
                    <span className="shrink-0 text-[var(--acc)]">{h.action}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </main>
    </div>
  );
}
