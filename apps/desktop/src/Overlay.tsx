import { useEffect, useRef, useState } from "react";
import { ipcInvoke as invoke, ipcListen as listen } from "./ipc";
import { play } from "cuelume";

type Phase = "idle" | "busy" | "done" | "error";
type WheelMode = "convert" | "tools" | "actions";

type TargetsSummary = {
  targets: string[];
  lossy: string[];
  is_image: boolean;
  total_bytes: number;
  count: number;
};

const IMAGE_TOOLS = [
  { id: "crop", label: "Crop" },
  { id: "bg", label: "Add BG" },
  { id: "compress", label: "Compress" },
  { id: "metadata", label: "Metadata" },
  { id: "redact", label: "Redact" },
  { id: "annotate", label: "Annotate" },
  { id: "edit", label: "Edit" },
];

const FILE_ACTIONS = [
  { id: "share", label: "Share" },
  { id: "float", label: "Float" },
  { id: "copy", label: "Copy" },
  { id: "move", label: "Move" },
  { id: "copy_path", label: "Copy Path" },
  { id: "terminal", label: "Terminal" },
];

export const P = (r: number, a: number) => [200 + r * Math.cos(a), 200 + r * Math.sin(a)];

export function seg(i: number, n: number) {
  const gap = n > 7 ? 0.085 : 0.12;
  const a0 = (i / n) * 2 * Math.PI - Math.PI / 2 + gap;
  const a1 = ((i + 1) / n) * 2 * Math.PI - Math.PI / 2 - gap;
  const [r0, r1] = [84, 172];
  const [x0, y0] = P(r1, a0), [x1, y1] = P(r1, a1);
  const [x2, y2] = P(r0, a1), [x3, y3] = P(r0, a0);
  const [lx, ly] = P((r0 + r1) / 2, (a0 + a1) / 2);
  return {
    d: `M${x0} ${y0}A${r1} ${r1} 0 0 1 ${x1} ${y1}L${x2} ${y2}A${r0} ${r0} 0 0 0 ${x3} ${y3}Z`,
    lx,
    ly,
  };
}

function fmtSize(bytes: number): string {
  if (bytes <= 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function pick(x: number, y: number, n: number): number | null {
  const size = Math.min(window.innerWidth, window.innerHeight) * window.devicePixelRatio;
  const u = 400 / size;
  const dx = (x - size / 2) * u;
  const dy = (y - size / 2) * u;
  const r = Math.hypot(dx, dy);
  if (n === 0 || r < 70 || r > 198) return null;
  let a = Math.atan2(dx, -dy);
  if (a < 0) a += 2 * Math.PI;
  return Math.floor(a / ((2 * Math.PI) / n)) % n;
}

export default function Overlay() {
  const [mode, setMode] = useState<WheelMode>("convert");
  const [summary, setSummary] = useState<TargetsSummary>({
    targets: [],
    lossy: [],
    is_image: false,
    total_bytes: 0,
    count: 0,
  });
  const [hover, setHover] = useState<number | null>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [msg, setMsg] = useState("");
  const [known, setKnown] = useState(false);
  const [lastOutputs, setLastOutputs] = useState<string[]>([]);

  const paths = useRef<string[]>([]);
  const modeRef = useRef<WheelMode>("convert");
  const slicesRef = useRef<{ id: string; label: string }[]>([]);
  const hoverRef = useRef<number | null>(null);
  const phaseRef = useRef<Phase>("idle");
  const isImageRef = useRef(false);
  isImageRef.current = summary.is_image;
  const leaveTimer = useRef<number | null>(null);
  const testModeRef = useRef(false);
  const trace = (m: string) => void invoke("overlay_log", { msg: m }).catch(() => {});

  const setP = (p: Phase) => {
    phaseRef.current = p;
    setPhase(p);
  };
  const hide = () => void invoke("hide_overlay");

  const isPdfSelected = paths.current[0]?.toLowerCase().endsWith(".pdf") ?? false;
  const ctrlSlices = summary.is_image
    ? [{ id: "edit_tools", label: "Edit / Crop" }, ...FILE_ACTIONS]
    : isPdfSelected
      ? [{ id: "pdf_tools", label: "PDF Tools" }, ...FILE_ACTIONS]
      : FILE_ACTIONS;
  const slices =
    mode === "actions"
      ? ctrlSlices
      : mode === "tools"
        ? IMAGE_TOOLS
        : summary.targets.map((t) => ({ id: t, label: t }));
  slicesRef.current = slices;

  const toggleImageMode = () => {
    if (!summary.is_image || mode === "actions") return;
    const next: WheelMode = modeRef.current === "convert" ? "tools" : "convert";
    modeRef.current = next;
    setMode(next);
    hoverRef.current = null;
    setHover(null);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") hide();
      if (e.key === "ArrowRight" || e.key === "ArrowDown") {
        const n = slicesRef.current.length;
        if (n > 0) {
          const nxt = ((hoverRef.current ?? -1) + 1) % n;
          hoverRef.current = nxt;
          setHover(nxt);
        }
      } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
        const n = slicesRef.current.length;
        if (n > 0) {
          const nxt = ((hoverRef.current ?? 0) - 1 + n) % n;
          hoverRef.current = nxt;
          setHover(nxt);
        }
      } else if (e.key === "Tab") {
        e.preventDefault();
        toggleImageMode();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  useEffect(() => {
    let off: (() => void) | undefined;
    let offReset: (() => void) | undefined;
    let cancelled = false;

    const runAction = async (id: string) => {
      setP("busy");
      await invoke("overlay_busy", { busy: true });
      try {
        if (id === "edit_tools") {
          await invoke("open_tool_window", { tool: "crop", path: paths.current[0] });
          hide();
          return;
        } else if (id === "pdf_tools") {
          await invoke("open_tool_window", { tool: "pdf", path: paths.current[0] });
          hide();
          return;
        } else if (id === "share") {
          await invoke("action_share", { paths: paths.current });
          setMsg("Opened share");
        } else if (id === "float") {
          await invoke("shelf_add", { paths: paths.current });
          setMsg("Added to shelf");
        } else if (id === "copy") {
          await invoke("action_copy_files", { paths: paths.current });
          setMsg("Copied files");
        } else if (id === "copy_path") {
          await invoke("action_copy_path", { paths: paths.current });
          setMsg("Copied paths");
        } else if (id === "terminal") {
          await invoke("open_terminal", { path: paths.current[0] });
          setMsg("Opened terminal");
        } else if (id === "move") {
          const dest = window.prompt("Move selected files to folder path:");
          if (!dest) {
            hide();
            return;
          }
          await invoke("action_move_files", { paths: paths.current, destDir: dest });
          setMsg("Moved");
        }
        setP("done");
        play("ready", { emphasis: "subtle" });
        setTimeout(hide, 1000);
      } catch (e) {
        setP("error");
        setMsg(String(e));
        play("error", { emphasis: "subtle" });
        setTimeout(hide, 2600);
      }
    };

    const runTool = async (id: string) => {
      if (!paths.current[0]) return hide();
      try {
        await invoke("open_tool_window", { tool: id, path: paths.current[0] });
      } finally {
        hide();
      }
    };

    const runConvert = async (target: string) => {
      setP("busy");
      setMsg(`→ ${target}…`);
      await invoke("overlay_busy", { busy: true });
      const created: string[] = [];
      let ok = 0;
      let errMsg = "";
      for (const p of paths.current) {
        try {
          const outs = await invoke<string[]>("convert_file", { input: p, target });
          created.push(...outs);
          ok++;
        } catch (e) {
          errMsg = String(e);
        }
      }
      setLastOutputs(created);
      const failed = paths.current.length - ok;
      setP(failed ? "error" : "done");
      setMsg(failed ? errMsg : ok === 1 ? `Saved ${created[0]?.split(/[\\/]/).pop() ?? target}` : `Saved ${ok} files`);
      play(failed ? "error" : "ready", { emphasis: "subtle" });
      setTimeout(() => {
        if (phaseRef.current !== "idle") hide();
      }, failed ? 3200 : 2800);
    };

    let offTest: (() => void) | undefined;
    listen<string>("overlay-reset", (ev) => {
      if (leaveTimer.current) { window.clearTimeout(leaveTimer.current); leaveTimer.current = null; }
      testModeRef.current = false;
      const m: WheelMode = ev.payload === "actions" ? "actions" : "convert";
      modeRef.current = m;
      paths.current = [];
      hoverRef.current = null;
      setMode(m);
      setHover(null);
      setP("idle");
      setMsg("");
      setLastOutputs([]);
      setKnown(false);
      trace(`overlay-reset mode=${m}`);
    }).then((u) => {
      if (cancelled) u();
      else offReset = u;
    });
    let offToggle: (() => void) | undefined;
    listen("overlay-toggle-mode", () => {
      if (!isImageRef.current || modeRef.current === "actions" || phaseRef.current !== "idle") return;
      const next: WheelMode = modeRef.current === "convert" ? "tools" : "convert";
      modeRef.current = next;
      setMode(next);
      hoverRef.current = null;
      setHover(null);
      play("select", { emphasis: "subtle" });
      trace(`toggled wheel mode via Shift -> ${next}`);
    }).then((u) => {
      if (cancelled) u();
      else offToggle = u;
    });
    listen<string>("overlay-test", (ev) => {
      if (leaveTimer.current) { window.clearTimeout(leaveTimer.current); leaveTimer.current = null; }
      testModeRef.current = true;
      modeRef.current = "convert";
      paths.current = [ev.payload || "sample.pdf"];
      hoverRef.current = null;
      setMode("convert");
      setSummary({ targets: ["JPG", "PNG", "TXT", "MD", "DOCX", "EPUB"], lossy: ["JPG", "TXT", "MD", "DOCX"], is_image: false, total_bytes: 1_240_000, count: 1 });
      setHover(null);
      setP("idle");
      setMsg("");
      setLastOutputs([]);
      setKnown(true);
      trace("test wheel ready (no drag)");
    }).then((u) => {
      if (cancelled) u();
      else offTest = u;
    });

    let offWailsDrop: (() => void) | undefined;
    listen<string[]>("droparc-overlay-drop", async (ev) => {
      const dropped = Array.isArray(ev.payload) ? ev.payload : [];
      if (!dropped.length) return;
      paths.current = dropped;
      setKnown(true);
      trace(`wails drop received: count=${dropped.length} first=${dropped[0]}`);
      try {
        const sum = await invoke<TargetsSummary>("targets_for_many", { paths: dropped });
        setSummary(sum);
        if (modeRef.current === "convert" && sum.targets.length > 0) {
          void runConvert(sum.targets[0]);
        }
      } catch (err) {
        trace(`wails drop error: ${String(err)}`);
        setMsg(`Error: ${String(err)}`);
        setP("error");
      }
    }).then((u) => {
      if (cancelled) u();
      else offWailsDrop = u;
    });

    if ("__TAURI_INTERNALS__" in window) {
      import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent(async (e) => {
        const p = e.payload;
        if (p.type === "enter") {
          if (leaveTimer.current) { window.clearTimeout(leaveTimer.current); leaveTimer.current = null; }
          paths.current = p.paths;
          hoverRef.current = null;
          setHover(null);
          setP("idle");
          setMsg("");
          setLastOutputs([]);
          setKnown(true);
          void invoke("overlay_entered");
          trace(`files received: count=${p.paths.length} first=${p.paths[0] ?? ""}`);
          const sum = await invoke<TargetsSummary>("targets_for_many", { paths: p.paths });
          setSummary(sum);
          trace(`targets resolved: [${sum.targets.join(", ")}] bytes=${sum.total_bytes}`);
          play("open", { emphasis: "subtle" });
        } else if (p.type === "over") {
          if (leaveTimer.current) { window.clearTimeout(leaveTimer.current); leaveTimer.current = null; }
          const i = pick(p.position.x, p.position.y, slicesRef.current.length);
          if (i !== hoverRef.current) {
            hoverRef.current = i;
            setHover(i);
            if (i !== null) play("select", { emphasis: "subtle" });
          }
        } else if (p.type === "leave") {
          if (testModeRef.current) return;
          if (phaseRef.current !== "busy" && phaseRef.current !== "done") {
            if (leaveTimer.current) window.clearTimeout(leaveTimer.current);
            leaveTimer.current = window.setTimeout(() => {
              trace("leave debounce elapsed -> hiding overlay");
              hide();
            }, 180);
          }
        } else if (p.type === "drop") {
          if (leaveTimer.current) { window.clearTimeout(leaveTimer.current); leaveTimer.current = null; }
          const i = pick(p.position.x, p.position.y, slicesRef.current.length);
          const item = i === null ? null : slicesRef.current[i];
          trace(`drop picked=${item?.id ?? "none"} mode=${modeRef.current} count=${paths.current.length}`);
          if (!item) return hide();
          if (modeRef.current === "actions") void runAction(item.id);
          else if (modeRef.current === "tools") void runTool(item.id);
          else void runConvert(item.id);
        }
      })
          .then((u) => {
            if (cancelled) u();
            else off = u;
          })
      );
    }

    return () => {
      cancelled = true;
      off?.();
      offReset?.();
      offTest?.();
      offWailsDrop?.();
      offToggle?.();
    };
  }, []);

  if (!known && phase === "idle") {
    return (
      <div className="flex h-screen w-screen items-center justify-center">
        <svg viewBox="0 0 400 400" className="overlay-wrap h-full w-full">
          <circle cx="200" cy="200" r="190" className="disc" />
          <rect x="122" y="170" width="156" height="60" rx="30" className="pill" />
          <text x="200" y="201" textAnchor="middle" dominantBaseline="middle" style={{ fill: "var(--ink)", fontSize: 15, fontWeight: 700 }}>
            Drop file here
          </text>
        </svg>
      </div>
    );
  }

  const hoveredItem = hover !== null ? slices[hover] : null;
  const isLossy = mode === "convert" && hoveredItem ? summary.lossy.includes(hoveredItem.id) : false;
  const center =
    phase !== "idle"
      ? msg
      : hoveredItem
        ? hoveredItem.label
        : summary.total_bytes > 0
          ? fmtSize(summary.total_bytes)
          : slices.length
            ? mode.toUpperCase()
            : "No match";
  const small = center.length > 9;

  return (
    <div className="relative h-screen w-screen select-none">
      <svg viewBox="0 0 400 400" className="overlay-wrap h-full w-full">
        <circle cx="200" cy="200" r="196" className="disc" />
        {slices.map((it, i) => {
          const { d, lx, ly } = seg(i, slices.length);
          const on = hover === i;
          return (
            <g
              key={it.id}
              onMouseEnter={() => { if (testModeRef.current) setHover(i); }}
              onMouseLeave={() => { if (testModeRef.current) setHover(null); }}
              onClick={() => {
                if (testModeRef.current) {
                  setP("done");
                  setMsg(`Test OK: ${it.label}`);
                  trace(`test wheel clicked slice=${it.label}`);
                  setTimeout(hide, 1200);
                }
              }}
              style={{
                transformOrigin: "200px 200px",
                transform: on ? "scale(1.05)" : "scale(1)",
                transition: "transform 160ms cubic-bezier(0.22, 1, 0.36, 1)",
              }}
            >
              <path d={d} className="segb" />
              <path d={d} className={`seg ${on ? "on" : ""}`} />
              <text
                x={lx}
                y={ly + 1}
                textAnchor="middle"
                dominantBaseline="middle"
                className={`t ${mode !== "convert" ? "sm" : ""} ${on ? "on" : ""}`}
              >
                {it.label}
              </text>
            </g>
          );
        })}

        {/* Center pill */}
        <rect x="132" y="170" width="136" height="60" rx="30" className="pill" />
        <text
          x="200"
          y={isLossy ? 194 : 201}
          textAnchor="middle"
          dominantBaseline="middle"
          style={{ fill: phase === "error" ? "var(--danger)" : "var(--ink)", fontSize: small ? 12 : 18, fontWeight: 700 }}
        >
          {small ? center.slice(0, 22) : center}
        </text>
        {isLossy && phase === "idle" && (
          <text
            x="200"
            y="214"
            textAnchor="middle"
            dominantBaseline="middle"
            style={{ fill: "var(--mute)", fontSize: 10, fontWeight: 600 }}
          >
            lossy
          </text>
        )}

        {/* Subtle wheel hint */}
        {phase === "idle" && (
          <text x="200" y="384" textAnchor="middle" fill="#52524e" fontSize="11" fontWeight="600">
            {summary.is_image && mode !== "actions" ? "Shift: Tools · Esc: Cancel" : "Drop on a slice · Esc: Cancel"}
          </text>
        )}
        {/* Multi-file count badge */}
        {summary.count > 1 && (
          <g>
            <circle cx="262" cy="172" r="14" fill="#2563EB" />
            <text x="262" y="173" textAnchor="middle" dominantBaseline="middle" fill="#fff" fontSize="12" fontWeight="700">
              {summary.count}
            </text>
          </g>
        )}
      </svg>

      {/* Center toggle between Convert and Image Tools */}
      {summary.is_image && mode !== "actions" && phase === "idle" && (
        <button
          onClick={toggleImageMode}
          className="btn btn-secondary absolute bottom-2 left-1/2 -translate-x-1/2 rounded-full px-3 py-1 text-[11px]"
          title="Switch between Convert and Image Tools (Tab)"
        >
          {mode === "convert" ? "Tools" : "Convert"}
        </button>
      )}

      {/* Open PDF Tools panel when dragging a PDF */}
      {!summary.is_image && mode === "convert" && phase === "idle" && paths.current[0]?.toLowerCase().endsWith(".pdf") && (
        <button
          onClick={async () => {
            if (testModeRef.current) { hide(); return; }
            await invoke("open_tool_window", { tool: "pdf", path: paths.current[0] });
            hide();
          }}
          className="btn btn-secondary absolute bottom-2 left-1/2 -translate-x-1/2 rounded-full px-3 py-1 text-[11px]"
        >
          PDF Tools
        </button>
      )}

      {/* Undo button after completed conversion */}
      {phase === "done" && lastOutputs.length > 0 && (
        <button
          onClick={async () => {
            await invoke("undo_outputs", { paths: lastOutputs });
            setMsg("Undone");
            setLastOutputs([]);
            setTimeout(hide, 700);
          }}
          className="btn btn-primary absolute bottom-2 left-1/2 -translate-x-1/2 rounded-full px-3 py-1 text-[11px]"
        >
          Undo
        </button>
      )}
    </div>
  );
}
