import { ArrowUpRight, Check, Circle, Highlighter, ImagePlus, MousePointer2, Pencil, Redo2, Signature, Square, Sticker, Trash2, Type, Undo2, type LucideIcon } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { pickFiles } from "../lib/actions";
import { imageUrl } from "../lib/ipc";
import { ART, COLORS, stickerUrl } from "../lib/stickers";
import { StickerTray } from "../lib/StickerTray";
import { Labelled, Slider, Swatches } from "../lib/ui";
import { uid } from "../lib/util";

/** Everything on the sheet sits in a box that can be moved, resized and turned. Units are picture pixels. */
export type Item = { id: string; x: number; y: number; w: number; h: number; angle: number; color: string; line: number } & (
  | { is: "pen"; pts: [number, number][]; soft: boolean }
  | { is: "arrow"; flip: [boolean, boolean] }
  | { is: "box" | "oval" }
  | { is: "text"; text: string }
  | { is: "pic"; src: string; art?: string }
);
type Tool = "select" | "pen" | "marker" | "arrow" | "box" | "oval" | "text" | "sticker" | "sign";

const TOOLS: [Tool, string, LucideIcon][] = [
  ["select", "Move", MousePointer2],
  ["pen", "Pen", Pencil],
  ["marker", "Highlighter", Highlighter],
  ["arrow", "Arrow", ArrowUpRight],
  ["box", "Box", Square],
  ["oval", "Circle", Circle],
  ["text", "Text", Type],
  ["sticker", "Stickers", Sticker],
  ["sign", "Signature", Signature],
];
// A system font, so text looks the same on screen and in the saved picture.
const FONT = "'Segoe UI', sans-serif";
const LINE = 1.28;

function measure(text: string, size: number) {
  const c = document.createElement("canvas").getContext("2d")!;
  c.font = `600 ${size}px ${FONT}`;
  const lines = text.split("\n");
  return { w: Math.max(size * 0.5, ...lines.map((l) => c.measureText(l).width)), h: lines.length * size * LINE };
}

function Shape({ it }: { it: Item }) {
  const line = { fill: "none", stroke: it.color, strokeWidth: it.line, strokeLinecap: "round", strokeLinejoin: "round" } as const;
  switch (it.is) {
    case "pen": {
      const p = it.pts.map(([x, y]) => [x * it.w, y * it.h]);
      const d = p.length < 3 ? `M${p[0]}L${p[p.length - 1]}` : `M${p[0]}${p.slice(1, -1).map((a, i) => `Q${a} ${(a[0] + p[i + 2][0]) / 2},${(a[1] + p[i + 2][1]) / 2}`).join("")}L${p[p.length - 1]}`;
      return <path d={d} {...line} opacity={it.soft ? 0.4 : 1} />;
    }
    case "arrow": {
      const [x1, x2] = it.flip[0] ? [it.w, 0] : [0, it.w];
      const [y1, y2] = it.flip[1] ? [it.h, 0] : [0, it.h];
      const a = Math.atan2(y2 - y1, x2 - x1);
      const s = it.line * 4;
      const wing = (t: number) => `${x2 - s * Math.cos(a + t)},${y2 - s * Math.sin(a + t)}`;
      return <path d={`M${x1},${y1}L${x2},${y2}M${wing(0.55)}L${x2},${y2}L${wing(-0.55)}`} {...line} />;
    }
    case "box":
      return <rect width={it.w} height={it.h} rx={it.line} {...line} />;
    case "oval":
      return <ellipse cx={it.w / 2} cy={it.h / 2} rx={it.w / 2} ry={it.h / 2} {...line} />;
    case "text": {
      const lines = it.text.split("\n");
      const size = it.h / lines.length / LINE;
      return (
        <text fill={it.color} style={{ font: `600 ${size}px ${FONT}`, whiteSpace: "pre" }}>
          {lines.map((l, i) => (
            <tspan key={i} x={0} y={(i + 0.8) * size * LINE}>
              {l}
            </tspan>
          ))}
        </text>
      );
    }
    case "pic":
      return <image href={it.src} width={it.w} height={it.h} preserveAspectRatio="none" />;
  }
}

const turn = (it: Item) => `translate(${it.x} ${it.y}) rotate(${it.angle} ${it.w / 2} ${it.h / 2})`;

const toDataUrl = async (url: string) => {
  const b = await (await fetch(url)).blob();
  return new Promise<string>((ok, no) => {
    const r = new FileReader();
    r.onload = () => ok(r.result as string);
    r.onerror = () => no(new Error("Could not read the picture"));
    r.readAsDataURL(b);
  });
};
const loadImg = (src: string) =>
  new Promise<HTMLImageElement>((ok, no) => {
    const i = new Image();
    i.onload = () => ok(i);
    i.onerror = () => no(new Error("Could not draw the picture"));
    i.src = src;
  });

/** Draws the items to a PNG, over `base` when given, on a clear sheet otherwise. */
export async function render(items: Item[], w: number, h: number, base?: string, scale = 1): Promise<Blob> {
  const c = document.createElement("canvas");
  [c.width, c.height] = [Math.round(w * scale), Math.round(h * scale)];
  const g = c.getContext("2d")!;
  if (base) g.drawImage(await loadImg(await toDataUrl(base)), 0, 0, c.width, c.height);
  const holder = document.createElementNS("http://www.w3.org/2000/svg", "g");
  const root = createRoot(holder);
  // One at a time, so a big sticker can't delay the rest into being skipped.
  for (const it of items) {
    flushSync(() =>
      root.render(
        <g transform={turn(it)}>
          <Shape it={it} />
        </g>,
      ),
    );
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${c.width}" height="${c.height}">${holder.innerHTML}</svg>`;
    if (it.is === "pic") {
      g.save();
      g.scale(scale, scale);
      g.translate(it.x + it.w / 2, it.y + it.h / 2);
      g.rotate((it.angle * Math.PI) / 180);
      g.drawImage(await loadImg(it.src), -it.w / 2, -it.h / 2, it.w, it.h);
      g.restore();
    } else g.drawImage(await loadImg(`data:image/svg+xml,${encodeURIComponent(svg)}`), 0, 0);
  }
  root.unmount();
  return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error("The picture is too large to save"))), "image/png"));
}

/** Undo and redo for a list of items. */
export function useSheet() {
  const [h, setH] = useState<{ past: Item[][]; now: Item[]; next: Item[][] }>({ past: [], now: [], next: [] });
  return {
    items: h.now,
    /** `keep` adds an undo step; leave it out for the many small changes during a drag */
    set: (now: Item[], keep = true) => setH((s) => (keep ? { past: [...s.past, s.now].slice(-60), now, next: [] } : { ...s, now })),
    /** Adds an undo step back to an earlier state, after a drag */
    mark: (before: Item[]) => setH((s) => (s.now === before ? s : { past: [...s.past, before].slice(-60), now: s.now, next: [] })),
    undo: () => setH((s) => (s.past.length ? { past: s.past.slice(0, -1), now: s.past[s.past.length - 1], next: [s.now, ...s.next] } : s)),
    redo: () => setH((s) => (s.next.length ? { past: [...s.past, s.now], now: s.next[0], next: s.next.slice(1) } : s)),
    reset: (now: Item[]) => setH({ past: [], now, next: [] }),
    canUndo: h.past.length > 0,
    canRedo: h.next.length > 0,
  };
}
type Sheet = ReturnType<typeof useSheet>;

export function useDraw(start: Tool = "pen") {
  const [tool, setTool] = useState<Tool>(start);
  const [color, setColor] = useState("#ef4b5f");
  const [line, setLine] = useState(6);
  const [sel, setSel] = useState<string | null>(null);
  const [art, setArt] = useState<string | null>(null);
  const [artColor, setArtColor] = useState<string | null>(null);
  const [typing, setTyping] = useState<string | null>(null);
  return { tool, setTool, color, setColor, line, setLine, sel, setSel, art, setArt, artColor, setArtColor, typing, setTyping };
}
type DrawState = ReturnType<typeof useDraw>;

/** The sheet itself. Place it over a picture of w by h pixels. */
export function DrawSheet({ w, h, sheet, d }: { w: number; h: number; sheet: Sheet; d: DrawState }) {
  const svg = useRef<SVGSVGElement>(null);
  const [draft, setDraft] = useState<Item | null>(null);
  const unit = Math.max(w, h) / 1000;
  const { items } = sheet;
  const chosen = items.find((i) => i.id === d.sel);

  const point = (e: { clientX: number; clientY: number }): [number, number] => {
    const r = svg.current!.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * w, ((e.clientY - r.top) / r.height) * h];
  };
  const track = (e: React.PointerEvent, onMove: (p: [number, number], ev: PointerEvent) => void, onEnd: () => void) => {
    e.preventDefault();
    e.stopPropagation();
    const move = (m: PointerEvent) => onMove(point(m), m);
    const end = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", end);
      removeEventListener("pointercancel", end);
      onEnd();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", end);
    addEventListener("pointercancel", end);
  };
  const add = (it: Item) => {
    sheet.set([...items, it]);
    d.setSel(it.id);
  };
  const addPic = async (src: string, cx: number, cy: number, art?: string, size = 220 * unit) => {
    const i = await loadImg(src);
    const k = size / Math.max(i.naturalWidth, i.naturalHeight, 1);
    const [iw, ih] = [i.naturalWidth * k, i.naturalHeight * k];
    add({ id: uid(), is: "pic", src, art, x: cx - iw / 2, y: cy - ih / 2, w: iw, h: ih, angle: 0, color: d.color, line: 0 });
  };

  const down = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    if (d.typing) return d.setTyping(null);
    const [x, y] = point(e);
    const base = { id: uid(), angle: 0, color: d.color, line: d.line * unit };
    if (d.tool === "select" || d.tool === "sign") return d.setSel(null);
    if (d.tool === "sticker") {
      if (d.art) void addPic(stickerUrl(d.art, d.artColor), x, y, d.art);
      return;
    }
    if (d.tool === "text") {
      e.preventDefault();
      const size = Math.max(18, d.line * 5) * unit;
      add({ ...base, is: "text", text: "", x, y: y - size / 2, w: size, h: size * LINE });
      return d.setTyping(base.id);
    }
    d.setSel(null);
    const pts: [number, number][] = [[x, y]];
    let last: Item | null = null;
    track(
      e,
      (p, ev) => {
        if (d.tool === "pen" || d.tool === "marker") {
          pts.push(p);
          const [xs, ys] = [pts.map((q) => q[0]), pts.map((q) => q[1])];
          const [l, t] = [Math.min(...xs), Math.min(...ys)];
          const [bw, bh] = [Math.max(Math.max(...xs) - l, 0.01), Math.max(Math.max(...ys) - t, 0.01)];
          last = { ...base, is: "pen", soft: d.tool === "marker", line: base.line * (d.tool === "marker" ? 4 : 1), x: l, y: t, w: bw, h: bh, pts: pts.map((q) => [(q[0] - l) / bw, (q[1] - t) / bh]) };
        } else {
          let [dx, dy] = [p[0] - x, p[1] - y];
          if (ev.shiftKey && d.tool !== "arrow") dx = Math.sign(dx || 1) * Math.abs(dy);
          const box = { x: Math.min(x, x + dx), y: Math.min(y, y + dy), w: Math.abs(dx), h: Math.abs(dy) };
          last = d.tool === "arrow" ? { ...base, ...box, is: "arrow", flip: [dx < 0, dy < 0] } : { ...base, ...box, is: d.tool as "box" | "oval" };
        }
        setDraft(last);
      },
      () => {
        setDraft(null);
        if (last && Math.hypot(last.w, last.h) > 4 * unit) sheet.set([...items, last]);
      },
    );
  };

  const change = (it: Item) => sheet.set(items.map((i) => (i.id === it.id ? it : i)), false);
  const grab = (e: React.PointerEvent, it: Item) => {
    if (e.button !== 0 || (d.tool !== "select" && d.sel !== it.id)) return;
    d.setSel(it.id);
    const [x, y] = point(e);
    track(e, (p) => change({ ...it, x: it.x + p[0] - x, y: it.y + p[1] - y }), () => sheet.mark(items));
  };
  const scale = (e: React.PointerEvent, it: Item) => {
    const [cx, cy] = [it.x + it.w / 2, it.y + it.h / 2];
    const from = point(e);
    const d0 = Math.hypot(from[0] - cx, from[1] - cy);
    // Boxes and circles stretch freely; everything else keeps its shape.
    const free = it.is === "box" || it.is === "oval";
    const a = (-it.angle * Math.PI) / 180;
    track(
      e,
      (p) => {
        const [dx, dy] = [p[0] - cx, p[1] - cy];
        const k = Math.max(0.05, Math.hypot(dx, dy) / d0);
        const [nw, nh] = free ? [Math.max(4 * unit, 2 * Math.abs(dx * Math.cos(a) - dy * Math.sin(a))), Math.max(4 * unit, 2 * Math.abs(dx * Math.sin(a) + dy * Math.cos(a)))] : [it.w * k, it.h * k];
        change({ ...it, w: nw, h: nh, x: cx - nw / 2, y: cy - nh / 2 });
      },
      () => sheet.mark(items),
    );
  };
  const rotate = (e: React.PointerEvent, it: Item) => {
    const [cx, cy] = [it.x + it.w / 2, it.y + it.h / 2];
    track(
      e,
      (p, ev) => {
        const deg = (Math.atan2(p[1] - cy, p[0] - cx) * 180) / Math.PI + 90;
        change({ ...it, angle: ev.shiftKey ? Math.round(deg / 15) * 15 : Math.abs(deg) < 3 ? 0 : deg });
      },
      () => sheet.mark(items),
    );
  };

  const onKey = (e: KeyboardEvent) => {
    if ((e.target as Element).closest?.("input, textarea")) return;
    const k = e.key.toLowerCase();
    if (e.ctrlKey && k === "z") return e.preventDefault(), e.shiftKey ? sheet.redo() : sheet.undo();
    if (e.ctrlKey && k === "y") return e.preventDefault(), sheet.redo();
    if (!chosen) return;
    const s = (e.shiftKey ? 10 : 2) * unit;
    const by = { arrowleft: [-s, 0], arrowright: [s, 0], arrowup: [0, -s], arrowdown: [0, s] }[k];
    if (k === "delete" || k === "backspace") sheet.set(items.filter((i) => i !== chosen));
    else if (k === "escape") d.setSel(null);
    else if (by) sheet.set(items.map((i) => (i === chosen ? { ...i, x: i.x + by[0], y: i.y + by[1] } : i)));
  };
  const keyRef = useRef(onKey);
  keyRef.current = onKey;
  useEffect(() => {
    const f = (e: KeyboardEvent) => keyRef.current(e);
    addEventListener("keydown", f);
    return () => removeEventListener("keydown", f);
  }, []);

  const editing = items.find((i) => i.id === d.typing);
  const pad = 6 * unit;
  const px = svg.current ? svg.current.getBoundingClientRect().width / w : 1;

  return (
    <>
      <svg ref={svg} viewBox={`0 0 ${w} ${h}`} onPointerDown={down} className="absolute inset-0 size-full touch-none" style={{ cursor: d.tool === "select" ? "default" : d.tool === "text" ? "text" : "crosshair" }}>
        {[...items, ...(draft ? [draft] : [])].map((it) => (
          <g
            key={it.id}
            transform={turn(it)}
            opacity={it.id === d.typing ? 0 : 1}
            onPointerDown={(e) => grab(e, it)}
            onDoubleClick={() => it.is === "text" && (d.setSel(it.id), d.setTyping(it.id))}
            style={{ cursor: d.tool === "select" ? "move" : undefined }}
          >
            {d.tool === "select" && <rect x={-pad} y={-pad} width={it.w + 2 * pad} height={it.h + 2 * pad} fill="transparent" />}
            <Shape it={it} />
          </g>
        ))}
        {chosen && !d.typing && (
          <g transform={turn(chosen)}>
            <rect x={-pad} y={-pad} width={chosen.w + 2 * pad} height={chosen.h + 2 * pad} fill="none" stroke="#2563eb" strokeWidth={1.6 / px} strokeDasharray={`${6 / px} ${4 / px}`} pointerEvents="none" />
            <line x1={chosen.w / 2} x2={chosen.w / 2} y1={-pad} y2={-pad - 22 / px} stroke="#2563eb" strokeWidth={1.6 / px} />
            <circle cx={chosen.w / 2} cy={-pad - 22 / px} r={7 / px} fill="#fff" stroke="#2563eb" strokeWidth={2 / px} style={{ cursor: "grab" }} onPointerDown={(e) => rotate(e, chosen)} />
            <circle cx={chosen.w + pad} cy={chosen.h + pad} r={7 / px} fill="#fff" stroke="#2563eb" strokeWidth={2 / px} style={{ cursor: "nwse-resize" }} onPointerDown={(e) => scale(e, chosen)} />
          </g>
        )}
      </svg>
      {editing?.is === "text" && (
        <textarea
          autoFocus
          aria-label="Text"
          value={editing.text}
          onChange={(e) => {
            const size = editing.h / editing.text.split("\n").length / LINE;
            change({ ...editing, text: e.target.value, ...measure(e.target.value, size) });
          }}
          onKeyDown={(e) => e.key === "Escape" && e.currentTarget.blur()}
          onBlur={() => {
            d.setTyping(null);
            if (!editing.text.trim()) sheet.set(items.filter((i) => i.id !== editing.id), false);
          }}
          className="absolute resize-none overflow-hidden rounded-sm bg-white/70 whitespace-pre outline-2 outline-acc select-text"
          style={{
            left: `${(editing.x / w) * 100}%`,
            top: `${(editing.y / h) * 100}%`,
            width: editing.w * px + 24,
            height: editing.h * px + 4,
            font: `600 ${(editing.h / editing.text.split("\n").length / LINE) * px}px/${LINE} ${FONT}`,
            color: editing.color,
          }}
        />
      )}
    </>
  );
}

/** Buttons and options that go with the sheet. */
export function DrawTools({ d, sheet, w, h, only }: { d: DrawState; sheet: Sheet; w: number; h: number; only?: Tool[] }) {
  const unit = Math.max(w, h) / 1000;
  const chosen = sheet.items.find((i) => i.id === d.sel);
  const recolor = (color: string) => {
    d.setColor(color);
    if (chosen && chosen.is !== "pic") sheet.set(sheet.items.map((i) => (i === chosen ? { ...i, color } : i)));
  };
  const place = async (src: string, art?: string, size = 260 * unit) => {
    const i = await loadImg(src);
    const k = size / Math.max(i.naturalWidth, i.naturalHeight, 1);
    const [iw, ih] = [i.naturalWidth * k, i.naturalHeight * k];
    const id = uid();
    const off = (sheet.items.length % 5) * 24 * unit;
    sheet.set([...sheet.items, { id, is: "pic", src, art, x: (w - iw) / 2 + off, y: (h - ih) / 2 + off, w: iw, h: ih, angle: 0, color: d.color, line: 0 }]);
    d.setSel(id);
    d.setTool("select");
  };
  return (
    <>
      <div className="grid grid-cols-4 gap-1">
        {TOOLS.filter(([t]) => !only || only.includes(t)).map(([t, name, Icon]) => (
          <button key={t} className="btn plain !h-14 flex-col !gap-1 !px-0 !text-[11.5px]" aria-pressed={d.tool === t} onClick={() => (d.setTool(t), t !== "select" && d.setSel(null))}>
            <Icon size={18} strokeWidth={1.8} />
            {name}
          </button>
        ))}
      </div>
      {d.tool === "sticker" ? (
        <StickerTray
          columns={4}
          color={d.artColor}
          onColor={(c) => {
            d.setArtColor(c);
            if (chosen?.is === "pic" && chosen.art && chosen.art in ART) sheet.set(sheet.items.map((i) => (i === chosen ? { ...chosen, src: stickerUrl(chosen.art!, c) } : i)));
          }}
          onPick={(a) => place(stickerUrl(a, d.artColor), a)}
          extra={
            <button className="btn sm" onClick={() => pickFiles("image").then(async (p) => p[0] && place(await toDataUrl(await imageUrl(p[0], 1600))))}>
              <ImagePlus size={15} /> Yours
            </button>
          }
        />
      ) : d.tool === "sign" ? (
        <SignPad onUse={(src) => place(src, undefined, 300 * unit)} />
      ) : (
        <>
          <Labelled label="Colour">
            <Swatches value={chosen && chosen.is !== "pic" ? chosen.color : d.color} colors={COLORS} onChange={recolor} />
          </Labelled>
          <Slider label={d.tool === "text" ? "Text size" : "Thickness"} value={d.line} min={2} max={24} onChange={d.setLine} />
        </>
      )}
      <div className="flex gap-1.5">
        <button className="btn sm" title="Undo (Ctrl+Z)" aria-label="Undo" disabled={!sheet.canUndo} onClick={sheet.undo}>
          <Undo2 size={15} />
        </button>
        <button className="btn sm" title="Redo (Ctrl+Y)" aria-label="Redo" disabled={!sheet.canRedo} onClick={sheet.redo}>
          <Redo2 size={15} />
        </button>
        <button className="btn sm" title="Delete" disabled={!chosen} onClick={() => sheet.set(sheet.items.filter((i) => i !== chosen))}>
          <Trash2 size={15} /> Delete
        </button>
      </div>
    </>
  );
}

const SAVED = "droparc-signature";

/** Draw a signature once, use it again later. It stays on this PC. */
function SignPad({ onUse }: { onUse: (src: string) => void }): ReactNode {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [saved, setSaved] = useState(() => localStorage.getItem(SAVED));
  const [drawn, setDrawn] = useState(false);
  const box = useRef<[number, number, number, number]>([1e9, 1e9, 0, 0]);
  const clear = () => {
    const c = canvas.current!;
    c.getContext("2d")!.clearRect(0, 0, c.width, c.height);
    box.current = [1e9, 1e9, 0, 0];
    setDrawn(false);
  };
  const down = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const c = e.currentTarget;
    c.setPointerCapture(e.pointerId);
    const g = c.getContext("2d")!;
    const k = c.width / c.clientWidth;
    const at = (m: { offsetX: number; offsetY: number }): [number, number] => {
      const p: [number, number] = [m.offsetX * k, m.offsetY * k];
      const b = box.current;
      box.current = [Math.min(b[0], p[0]), Math.min(b[1], p[1]), Math.max(b[2], p[0]), Math.max(b[3], p[1])];
      return p;
    };
    Object.assign(g, { lineWidth: 7, lineCap: "round", lineJoin: "round", strokeStyle: "#1b2a5c" });
    let last = at(e.nativeEvent);
    const move = (m: PointerEvent) => {
      const p = at(m);
      g.beginPath();
      g.moveTo(...last);
      g.lineTo(...p);
      g.stroke();
      last = p;
      setDrawn(true);
    };
    const up = () => {
      c.removeEventListener("pointermove", move);
      c.removeEventListener("pointerup", up);
    };
    c.addEventListener("pointermove", move);
    c.addEventListener("pointerup", up);
  };
  const use = () => {
    const [l, t, r, b] = box.current.map((v, i) => Math.round(v + (i < 2 ? -8 : 8)));
    const out = document.createElement("canvas");
    [out.width, out.height] = [r - l, b - t];
    out.getContext("2d")!.drawImage(canvas.current!, -l, -t);
    const src = out.toDataURL("image/png");
    localStorage.setItem(SAVED, src);
    setSaved(src);
    onUse(src);
  };
  if (saved)
    return (
      <div className="space-y-2">
        <button className="block w-full rounded-xl border border-line bg-white p-3 hover:border-acc" onClick={() => onUse(saved)} aria-label="Place your signature">
          <img src={saved} alt="Your signature" className="mx-auto h-16 object-contain" />
        </button>
        <button className="btn plain sm" onClick={() => (localStorage.removeItem(SAVED), setSaved(null))}>
          Forget and draw again
        </button>
      </div>
    );
  return (
    <div className="space-y-2">
      <canvas ref={canvas} width={720} height={330} onPointerDown={down} className="aspect-[720/330] w-full touch-none rounded-xl border border-line bg-white" />
      <div className="flex gap-1.5">
        <button className="btn main sm" disabled={!drawn} onClick={use}>
          <Check size={15} /> Use
        </button>
        <button className="btn sm" disabled={!drawn} onClick={clear}>
          Clear
        </button>
      </div>
      <p className="text-[13px] text-mute">Sign with your mouse, pen or finger.</p>
    </div>
  );
}
