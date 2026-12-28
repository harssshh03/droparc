import { X } from "lucide-react";
import { useRef } from "react";
import type { Area } from "../lib/ipc";
import { clamp } from "../lib/util";
import { follow } from "./kit";

const SIDES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as const;
const spot = (s: string): React.CSSProperties => ({ left: s.includes("w") ? "0%" : s.includes("e") ? "100%" : "50%", top: s.includes("n") ? "0%" : s.includes("s") ? "100%" : "50%", cursor: `${s}-resize` });

/** Moves the edges named in `side` and keeps the box inside the picture. `ratio` is width/height as fractions. */
function resize(b: Area, side: string, dx: number, dy: number, ratio?: number): Area {
  let [l, t, r, d] = [b.x, b.y, b.x + b.w, b.y + b.h];
  const min = 0.02;
  if (side.includes("w")) l = clamp(l + dx, 0, r - min);
  if (side.includes("e")) r = clamp(r + dx, l + min, 1);
  if (side.includes("n")) t = clamp(t + dy, 0, d - min);
  if (side.includes("s")) d = clamp(d + dy, t + min, 1);
  if (ratio) {
    // The side that stays put is the opposite corner.
    const [left, up] = [side.includes("w"), side.includes("n")];
    const [roomW, roomH] = [left ? r : 1 - l, up ? d : 1 - t];
    let w = side === "n" || side === "s" ? (d - t) * ratio : r - l;
    w = Math.min(w, roomW, roomH * ratio);
    const h = w / ratio;
    if (left) l = r - w;
    else r = l + w;
    if (up) t = d - h;
    else d = t + h;
  }
  return { ...b, x: l, y: t, w: r - l, h: d - t };
}

/** One box for cropping. Everything outside is dimmed. */
export function CropBox({ value: b, onChange, ratio }: { value: Area; onChange: (a: Area) => void; ratio?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const key = (e: React.KeyboardEvent) => {
    const v = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!v) return;
    e.preventDefault();
    const s = 0.005;
    onChange(e.shiftKey ? resize(b, "se", v[0] * s, v[1] * s, ratio) : { ...b, x: clamp(b.x + v[0] * s, 0, 1 - b.w), y: clamp(b.y + v[1] * s, 0, 1 - b.h) });
  };
  return (
    <div ref={ref} className="absolute inset-0 touch-none overflow-hidden">
      <div
        tabIndex={0}
        role="group"
        aria-label="Crop area. Arrow keys move it, Shift and arrows resize it"
        onKeyDown={key}
        onPointerDown={(e) => follow(e, ref.current!, (dx, dy) => onChange({ ...b, x: clamp(b.x + dx, 0, 1 - b.w), y: clamp(b.y + dy, 0, 1 - b.h) }))}
        className="absolute cursor-move border-2 border-white shadow-[0_0_0_9999px_rgb(10_14_28/0.55)] outline-offset-0"
        style={{ left: `${b.x * 100}%`, top: `${b.y * 100}%`, width: `${b.w * 100}%`, height: `${b.h * 100}%` }}
      >
        {SIDES.map((s) => (
          <span key={s} className="absolute grid size-6 -translate-1/2 place-items-center" style={spot(s)} onPointerDown={(e) => follow(e, ref.current!, (dx, dy) => onChange(resize(b, s, dx, dy, ratio)))}>
            <span className="size-3 rounded-full border-2 border-acc bg-white" />
          </span>
        ))}
      </div>
    </div>
  );
}

/** Any number of boxes, drawn by dragging. Used to hide things. */
export function RedactBoxes({ value, onChange }: { value: Area[]; onChange: (a: Area[]) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const start = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    const r = ref.current!.getBoundingClientRect();
    const [x, y] = [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height];
    let last: Area | null = null;
    follow(
      e,
      ref.current!,
      (dx, dy) => {
        const [x2, y2] = [clamp(x + dx, 0, 1), clamp(y + dy, 0, 1)];
        last = { x: Math.min(x, x2), y: Math.min(y, y2), w: Math.abs(x2 - x), h: Math.abs(y2 - y) };
        onChange([...value, last]);
      },
      // A tiny box is a stray click.
      () => last && (last.w < 0.005 || last.h < 0.005) && onChange(value),
    );
  };
  return (
    <div ref={ref} onPointerDown={start} className="absolute inset-0 cursor-crosshair touch-none">
      {value.map((b, i) => (
        <div
          key={i}
          onPointerDown={(e) => follow(e, ref.current!, (dx, dy) => onChange(value.map((v, j) => (j === i ? { ...b, x: clamp(b.x + dx, 0, 1 - b.w), y: clamp(b.y + dy, 0, 1 - b.h) } : v))))}
          className="absolute cursor-move bg-[#16181d]/85 ring-1 ring-white"
          style={{ left: `${b.x * 100}%`, top: `${b.y * 100}%`, width: `${b.w * 100}%`, height: `${b.h * 100}%` }}
        >
          <button aria-label="Remove this box" className="btn icon absolute -top-3 -right-3 !size-6 rounded-full" onPointerDown={(e) => e.stopPropagation()} onClick={() => onChange(value.filter((_, j) => j !== i))}>
            <X size={13} />
          </button>
        </div>
      ))}
    </div>
  );
}
