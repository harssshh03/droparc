import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Check, FolderOpen, TriangleAlert, Undo2, X } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type MouseEvent } from "react";
import { fileAction } from "../lib/actions";
import { Disc, hit, type DiscSlice } from "../lib/Disc";
import { cleanup, inspect, invoke, openTool, runOp, undo, useEvent, type Done, type Info, type Op, type Toast } from "../lib/ipc";
import { FILE_ACTIONS, instantOp, toolsFor } from "../lib/tools";
import { Bar, summary } from "../lib/ui";
import { baseName, errText, fmtSize, sound, uid, useSettings } from "../lib/util";

type Slice = DiscSlice & { title: string; needs?: boolean; op?: (paths: string[], info: Info) => Op | null; run?: (paths: string[]) => Promise<Done | string | null | void> };
type Wheel = { name: string; slices: Slice[] };
type Note = { id: string; is: "busy" | "done" | "error"; title: string; detail?: string; value?: number; done?: Done; stop?: () => void; install?: { id: string; then: () => void } };
type Job = { op: Op; title: string };
/** Sent by the main window. A tool without an `op` opens its panel. */
type Run = { op?: Op; tool?: string; paths: string[]; title: string; missing: string | null };

const HELPERS: Record<string, string> = { ffmpeg: "ffmpeg", libreoffice: "LibreOffice" };

/** The three wheels, in the order of their keys. */
function wheelsFor(info: Info): Wheel[] {
  return [
    {
      name: "Convert",
      slices: info.targets.slice(0, 8).map((t) => ({ id: t, label: t, title: `Converting to ${t}`, needs: true, op: (paths) => ({ op: "convert", paths, target: t }) })),
    },
    {
      name: "Tools",
      slices: toolsFor(info.kind, info.count)
        .filter((t) => t.wheel)
        .slice(0, 8)
        .map((t) => ({ id: t.id, label: t.short ?? t.label, icon: t.icon, title: t.label, needs: info.missing === "ffmpeg", op: (paths, i) => instantOp(t, i.kind, paths), run: (paths) => openTool(t.id, paths) })),
    },
    {
      name: "File",
      slices: FILE_ACTIONS.map((a) => ({ id: a.id, label: a.label, icon: a.icon, title: a.label, run: (paths) => fileAction(a.id, paths) })),
    },
  ];
}
/** The wheel that was asked for, or the next one that has something for this file. */
const pick = (info: Info, wanted: number) => {
  const w = wheelsFor(info);
  return w[wanted]?.slices.length ? w[wanted] : w[1].slices.length && wanted !== 2 ? w[1] : w[2];
};

export default function WheelWindow() {
  useSettings();
  const [open, setOpen] = useState<{ wheel: number; glass: string; paths: string[]; n: number } | null>(null);
  const [info, setInfo] = useState<Info | null>(null);
  const [over, setOver] = useState(-1);
  const [notes, setNotes] = useState<Note[]>([]);
  const uses = useRef(0);
  const looked = useRef<Promise<Info> | null>(null);

  const cur = open && info ? pick(info, open.wheel) : null;
  // Drag events come from outside React, so they read the latest state here.
  const live = useRef({ open, cur });
  live.current = { open, cur };

  // ---- Notes at the bottom of the screen: what is running, and what came out ----

  const hovered = useRef(false);
  const patch = (id: string, p: Partial<Note>) => setNotes((l) => l.map((n) => (n.id === id ? { ...n, ...p } : n)));
  const drop = (id: string) => setNotes((l) => l.filter((n) => n.id !== id));
  const dropIn = (id: string, ms: number) =>
    void setTimeout(() => (hovered.current ? dropIn(id, 1200) : drop(id)), ms);
  const say = (n: Omit<Note, "id">, ms = 0) => {
    const id = uid();
    setNotes((l) => [...l.slice(-3), { ...n, id }]);
    if (ms) dropIn(id, ms);
    return id;
  };
  const finish = (id: string, d: Done) => {
    const failed = !d.outputs.length && d.failed.length > 0;
    patch(id, { is: failed ? "error" : "done", ...summary(d), done: d, stop: undefined });
    void sound(failed ? "error" : "ready");
    dropIn(id, failed ? 9000 : 6000);
  };
  const fail = (id: string, e: unknown) => {
    if (/cancel/i.test(errText(e))) return drop(id);
    patch(id, { is: "error", title: errText(e), stop: undefined });
    void sound("error");
    dropIn(id, 9000);
  };
  const start = ({ op, title }: Job) => {
    const id = uid();
    const j = runOp(op, (value) => patch(id, { value }));
    setNotes((l) => [...l.slice(-3), { id, is: "busy", title, value: 0, stop: j.cancel }]);
    j.done.then((d) => finish(id, d), (e) => fail(id, e));
  };
  /** Runs it, or offers the free program it needs first. */
  const need = (missing: string | null | undefined, then: () => void) => {
    if (!missing) return then();
    void sound("error");
    say({ is: "error", title: `This needs ${HELPERS[missing] ?? missing}, a free program`, install: { id: missing, then } });
  };
  const install = async (n: Note) => {
    const { id, then } = n.install!;
    patch(n.id, { is: "busy", title: `Installing ${HELPERS[id] ?? id}. This can take a few minutes`, install: undefined, value: 0 });
    try {
      await invoke("install_helper", { id });
      drop(n.id);
      then();
    } catch (e) {
      fail(n.id, e);
    }
  };
  useEvent<Toast>("toast", (t) => {
    if (t.done) finish(say({ is: "busy", title: "" }), t.done);
    else if (t.error) say({ is: "error", title: t.error }, 9000);
    else if (t.text) say({ is: "done", title: t.text }, 2500);
  });
  useEvent<Run>("run", ({ op, tool, paths, title, missing }) => need(missing, () => (op ? start({ op, title }) : void openTool(tool!, paths))));

  // The window is the wheel, or the notes, or parked out of sight.
  const box = useRef<HTMLDivElement>(null);
  const [settled, setSettled] = useState(false);
  useLayoutEffect(() => {
    if (open) return setSettled(false);
    if (!notes.length) return void invoke("wheel_hide");
    const o = new ResizeObserver(() => box.current && void invoke("wheel_note", { height: box.current.offsetHeight }).then(() => setSettled(true)));
    o.observe(box.current!);
    return () => o.disconnect();
  }, [open, notes.length]);

  // ---- The wheel ----

  useEvent<{ wheel: number; glass: string; paths: string[] }>("wheel-open", (p) => {
    looked.current = null;
    setInfo(null);
    setOver(-1);
    const next = { ...p, n: uses.current++ };
    // At once, not after drawing: the file can arrive before the next frame.
    live.current = { open: next, cur: null };
    setOpen(next);
    if (p.paths.length) void look(p.paths).catch(() => {});
    void sound("open");
  });
  useEvent<number>("wheel-page", (wheel) => {
    if (!live.current.open || live.current.open.wheel === wheel) return;
    setOpen((o) => o && { ...o, wheel });
    setOver(-1);
    void sound("select");
  });
  useEvent("wheel-closed", () => setOpen(null));

  const look = (paths: string[]) => (looked.current ??= inspect(paths).then((i) => (setInfo(i), i)));
  const land = async (paths: string[], x: number, y: number) => {
    void invoke("wheel_busy");
    const wanted = live.current.open?.wheel ?? 0;
    const size = innerWidth;
    try {
      const i = await look(paths);
      const w = pick(i, wanted);
      const s = w.slices[hit(x, y, w.slices.length, size)];
      setOpen(null);
      if (!s) return;
      need(s.needs ? i.missing : null, () => {
        const op = s.op?.(paths, i);
        if (op) return start({ op, title: s.title });
        // Zip, copy and move give something to show. Panels and dialogs show themselves.
        s.run!(paths).then(
          (r) => {
            if (typeof r === "string") say({ is: "done", title: r }, 2500);
            else if (r) finish(say({ is: "busy", title: s.title }), r);
          },
          (e) => say({ is: "error", title: errText(e) }, 9000),
        );
      });
    } catch (e) {
      setOpen(null);
      say({ is: "error", title: errText(e) }, 9000);
    }
  };
  const act = useRef({ look, land });
  act.current = { look, land };

  useEffect(
    () =>
      cleanup(
        getCurrentWebview().onDragDropEvent(({ payload: p }) => {
          if (!live.current.open) return;
          if (p.type === "leave") return setOver(-1);
          const [x, y] = [p.position.x / devicePixelRatio, p.position.y / devicePixelRatio];
          if (p.type === "enter") {
            void invoke("wheel_entered");
            if (p.paths.length) void act.current.look(p.paths).catch(() => {});
          }
          if (p.type === "drop") return p.paths.length ? void act.current.land(p.paths, x, y) : setOpen(null);
          setOver(hit(x, y, live.current.cur?.slices.length ?? 0, innerWidth));
        }),
      ),
    [],
  );

  if (open) {
    const s = cur?.slices[over];
    const about = info && (info.count > 1 ? `${info.count} files` : info.bytes ? fmtSize(info.bytes) : "Folder");
    const at = (e: MouseEvent) => hit(e.clientX, e.clientY, cur?.slices.length ?? 0, innerWidth);
    // Selected files wait for a click. During a drag Windows sends no pointer events, only the drop.
    const mouse = open.paths.length > 0 && {
      onMouseMove: (e: MouseEvent) => setOver(at(e)),
      onMouseLeave: () => setOver(-1),
      onClick: (e: MouseEvent) => void land(open.paths, e.clientX, e.clientY),
    };
    return (
      <div className={over >= 0 ? "cursor-pointer" : ""} {...mouse}>
        <Disc key={open.n} className="bloom" slices={cur?.slices ?? []} over={over} glass={open.glass} name={cur?.name} pill={s ? s.label : about} />
      </div>
    );
  }
  if (!notes.length) return null;
  return (
    <div ref={box} className={`flex w-[380px] flex-col gap-2 p-3 ${settled ? "" : "opacity-0"}`} onMouseEnter={() => (hovered.current = true)} onMouseLeave={() => (hovered.current = false)}>
      {notes.map((n) => (
        <div key={n.id} role="status" className={`float relative flex min-h-13 items-center gap-2.5 overflow-hidden py-2 pr-2 pl-3.5 ${settled ? "rise" : ""}`}>
          {n.is === "done" && <Check size={18} strokeWidth={2.4} className="shrink-0 text-good" />}
          {n.is === "error" && <TriangleAlert size={18} className="shrink-0 text-bad" />}
          <div className="min-w-0 flex-1">
            <div className={`text-[13.5px] font-medium ${n.is === "error" ? "line-clamp-3" : "truncate"}`} title={n.title}>
              {n.title}
            </div>
            {n.detail && <div className="truncate text-[12.5px] text-mute">{n.detail}</div>}
            {!!n.done?.outputs.length && !!n.done.failed.length && <div className="truncate text-[12.5px] text-bad">Not done: {n.done.failed.map(([p]) => baseName(p)).join(", ")}</div>}
          </div>
          {n.install && (
            <button className="btn main sm" onClick={() => install(n)}>
              Install
            </button>
          )}
          {n.done?.outputs[0] && (
            <button className="btn plain icon" title="Show in folder" aria-label="Show in folder" onClick={() => (void invoke("reveal", { path: n.done!.outputs[0] }), drop(n.id))}>
              <FolderOpen size={16} />
            </button>
          )}
          {!!n.done?.undo && (
            <button className="btn plain icon" title="Undo" aria-label="Undo" onClick={() => undo(n.done!.undo).then(() => (patch(n.id, { title: "Undone", detail: undefined, done: undefined }), dropIn(n.id, 1200)), (e) => fail(n.id, e))}>
              <Undo2 size={16} />
            </button>
          )}
          <button className="btn plain icon" aria-label={n.stop ? "Cancel" : "Close"} title={n.stop ? "Cancel" : "Close"} onClick={() => (n.stop ? n.stop() : drop(n.id))}>
            <X size={16} />
          </button>
          {n.is === "busy" && (
            <span className="absolute inset-x-0 bottom-0">
              <Bar value={n.value ?? 0} />
            </span>
          )}
        </div>
      ))}
    </div>
  );
}
