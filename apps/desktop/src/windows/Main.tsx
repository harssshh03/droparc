import { emitTo } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderOpen, X } from "lucide-react";
import { useEffect, useState } from "react";
import { fileAction, pickFiles } from "../lib/actions";
import { Demo } from "../lib/Demo";
import { inspect, invoke, openTool, toast, useFileDrop, type HistoryItem, type Info, type Op, type Settings } from "../lib/ipc";
import { StickerTray } from "../lib/StickerTray";
import { FILE_ACTIONS, instantOp, toolsFor } from "../lib/tools";
import { Keys, Logo, TitleBar } from "../lib/ui";
import { Thumb } from "../lib/Thumb";
import { baseName, errText, fmtSize, keyName, keysOf, uid, useSettings } from "../lib/util";
import SettingsPage from "./Settings";

const TABS = [
  ["home", "Home"],
  ["stickers", "Stickers"],
  ["history", "History"],
  ["settings", "Settings"],
] as const;

export default function Main() {
  const { settings, save } = useSettings();
  const [tab, setTab] = useState<string>("home");
  const [paths, setPaths] = useState<string[]>([]);
  const [over, setOver] = useState(false);
  const load = (p: string[]) => {
    if (!p.length) return;
    setPaths(p);
    setTab("home");
  };
  useFileDrop(load, setOver);
  if (!settings) return null;
  const first = !settings.welcomed;
  const start = () => save({ welcomed: true }).catch(() => {});
  return (
    <div className={`flex h-full flex-col ${over ? "shadow-[inset_0_0_0_3px_var(--acc)]" : ""}`}>
      <TitleBar
        onClose={() => (first && void start(), void getCurrentWindow().hide())}
        left={<Logo size={26} />}
        title={
          first ? (
            "DropArc"
          ) : (
            <nav className="flex gap-0.5">
              {TABS.map(([id, label]) => (
                <button key={id} className="btn plain sm !px-2.5" aria-current={tab === id ? "page" : undefined} onClick={() => (setTab(id), id === "home" && setPaths([]))}>
                  {label}
                </button>
              ))}
            </nav>
          )
        }
      />
      <main className="flex min-h-0 flex-1 flex-col overflow-y-auto px-5 pb-5">
        {tab === "home" && (paths.length ? <Files paths={paths} onClose={() => setPaths([])} /> : <Home settings={settings} first={first} onStart={start} onFiles={load} />)}
        {tab === "stickers" && <StickersPage shortcut={settings.sticker_shortcut} />}
        {tab === "history" && <History />}
        {tab === "settings" && <SettingsPage settings={settings} save={save} />}
      </main>
    </div>
  );
}

/** The whole guide: one moving picture and three keys. */
function Home({ settings, first, onStart, onFiles }: { settings: Settings; first: boolean; onStart: () => void; onFiles: (p: string[]) => void }) {
  const [wheel, setWheel] = useState(0);
  const rows = [
    [settings.convert_key, "Convert", "Change the format"],
    [settings.tools_key, "Tools", "Crop, compress, sign"],
    [settings.files_key, "Files", "Share, float, zip"],
  ];
  return (
    <>
      <Demo wheel={wheel} keyLabel={keyName(rows[wheel][0])} onNext={() => setWheel((w) => (w + 1) % 3)} />
      <h1 className="mt-3 mb-3 text-center">Drag a file. Tap a key. Drop.</h1>
      <div className="space-y-1">
        {rows.map(([key, name, what], i) => (
          <button key={name} aria-pressed={wheel === i} onClick={() => setWheel(i)} className={`flex h-11 w-full items-center rounded-xl px-3 text-left ${wheel === i ? "bg-white/90 shadow-[0_1px_3px_rgb(30_10_20/0.12)]" : "hover:bg-soft"}`}>
            <span className="w-16">
              <Keys keys={[keyName(key)]} />
            </span>
            <span className="w-24 font-semibold">{name}</span>
            <span className="text-mute">{what}</span>
          </button>
        ))}
      </div>
      <div className="mt-auto flex justify-center gap-2 pt-4">
        {first ? (
          <button className="btn main !h-10 w-44" onClick={onStart}>
            Start
          </button>
        ) : (
          <>
            <button className="btn" onClick={() => invoke("open_practice")}>
              Try with a sample file
            </button>
            <button className="btn" onClick={() => pickFiles().then(onFiles)}>
              Choose files
            </button>
          </>
        )}
      </div>
    </>
  );
}

/** Everything the three wheels offer, for a file that was dropped on this window. */
function Files({ paths, onClose }: { paths: string[]; onClose: () => void }) {
  const [info, setInfo] = useState<Info | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    setInfo(null);
    setError("");
    inspect(paths).then((i) => live && setInfo(i), (e) => live && setError(errText(e)));
    return () => void (live = false);
  }, [paths]);
  // The wheel's window runs it, and shows it in the note at the bottom of the screen.
  const run = (title: string, job: { op: Op } | { tool: string }, needs = true) => void emitTo("wheel", "run", { ...job, paths, title, missing: needs ? info?.missing : null });
  const act = (id: string) => fileAction(id, paths).then((r) => (r ? toast(typeof r === "string" ? { text: r } : { done: r }) : undefined), (e) => toast({ error: errText(e) }));
  const tile = "flex h-[68px] flex-col items-center justify-center gap-1.5 rounded-xl text-[12px] font-medium hover:bg-white/90";
  return (
    <div className="space-y-4">
      <div className="card flex items-center gap-3 p-2.5">
        <Thumb path={paths[0]} className="size-12" />
        <div className="min-w-0 flex-1">
          <div className="truncate font-medium" title={paths.join("\n")}>
            {paths.length === 1 ? baseName(paths[0]) : `${paths.length} files`}
          </div>
          <div className="text-[13px] text-mute">{info?.bytes ? fmtSize(info.bytes) : ""}</div>
        </div>
        <button className="btn plain icon" aria-label="Put this file away" onClick={onClose}>
          <X size={16} />
        </button>
      </div>
      {error && <p className="text-bad">{error}</p>}
      {info && (
        <>
          {!!info.targets.length && (
            <section>
              <h2 className="mb-2">Convert to</h2>
              <div className="flex flex-wrap gap-1.5">
                {info.targets.map((t) => (
                  <button key={t} className="btn sm min-w-15" onClick={() => run(`Converting to ${t}`, { op: { op: "convert", paths, target: t } })}>
                    {t}
                  </button>
                ))}
              </div>
            </section>
          )}
          {!!toolsFor(info.kind, info.count).length && (
            <section>
              <h2 className="mb-1">Tools</h2>
              <div className="-mx-1.5 grid grid-cols-4">
                {toolsFor(info.kind, info.count).map((t) => (
                  <button
                    key={t.id}
                    className={tile}
                    title={t.hint}
                    onClick={() => {
                      const op = instantOp(t, info.kind, paths);
                      if (op) run(t.label, { op }, info.missing === "ffmpeg");
                      else if (info.missing === "ffmpeg") run(t.label, { tool: t.id });
                      else void openTool(t.id, paths);
                    }}
                  >
                    <t.icon size={21} strokeWidth={1.7} className="text-acc" />
                    {t.tile ?? t.short ?? t.label}
                  </button>
                ))}
              </div>
            </section>
          )}
          <section>
            <h2 className="mb-1">File</h2>
            <div className="-mx-1.5 grid grid-cols-4">
              {FILE_ACTIONS.map((a) => (
                <button key={a.id} className={tile} onClick={() => void act(a.id)}>
                  <a.icon size={21} strokeWidth={1.7} className="text-acc" />
                  {a.label}
                </button>
              ))}
            </div>
          </section>
        </>
      )}
    </div>
  );
}

function StickersPage({ shortcut }: { shortcut: string }) {
  const [color, setColor] = useState<string | null>(null);
  const [error, setError] = useState("");
  const add = async (art: string) => {
    try {
      const list = await invoke<object[]>("stickers_get");
      await invoke("stickers_save", { list: [...list, { id: uid(), art, color, x: 0.5, y: 0.35, size: 160, angle: Math.round(Math.random() * 16 - 8) }] });
      await invoke("stickers_mode", { edit: true });
    } catch (e) {
      setError(errText(e));
    }
  };
  return (
    <>
      <p className="mb-4 text-center text-mute">Click one to stick it on your screen.</p>
      <StickerTray color={color} onColor={setColor} onPick={add} columns={5} />
      {error && <p className="mt-3 text-bad">{error}</p>}
      <div className="mt-auto flex items-center justify-between pt-5">
        <button className="btn" onClick={() => invoke("stickers_mode", { edit: true })}>
          Edit my screen {shortcut && <Keys keys={keysOf(shortcut)} />}
        </button>
        <button className="btn" onClick={() => pickFiles("image").then((p) => void (p[0] && openTool("draw", p)))}>
          On a picture
        </button>
      </div>
    </>
  );
}

function History() {
  const [list, setList] = useState<HistoryItem[] | null>(null);
  const [error, setError] = useState("");
  useEffect(() => void invoke<HistoryItem[]>("get_history").then(setList), []);
  if (!list) return null;
  if (!list.length) return <p className="grid flex-1 place-items-center text-mute">Files you make will be listed here.</p>;
  return (
    <>
      {error && <p className="mb-3 text-bad">{error}</p>}
      <ul>
        {list.map((h, i) => (
          <li key={i} className="flex h-14 items-center gap-3 border-b border-line last:border-0">
            <div className="min-w-0 flex-1">
              <div className="truncate font-medium" title={h.output}>
                {baseName(h.output)}
              </div>
              <div className="truncate text-[12.5px] text-mute">{new Date(h.timestamp * (h.timestamp > 1e12 ? 1 : 1000)).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}</div>
            </div>
            <button className="btn plain icon" aria-label={`Show ${baseName(h.output)} in its folder`} title="Show in folder" onClick={() => invoke("reveal", { path: h.output }).then(() => setError(""), (e) => setError(errText(e)))}>
              <FolderOpen size={16} />
            </button>
          </li>
        ))}
      </ul>
      <button className="btn plain sm mx-auto mt-3 shrink-0" onClick={() => (void invoke("clear_history"), setList([]))}>
        Clear list
      </button>
    </>
  );
}
