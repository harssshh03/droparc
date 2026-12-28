import { useEffect, useRef, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

export type DiscSlice = { id: string; label: string; icon?: LucideIcon };

export const SIZE = 360;
const C = SIZE / 2;
const [R0, R1] = [70, 155];
/** Half the gap between slices, and how round their corners are */
const [GAP, ROUND] = [2.2, 11];

const dot = (r: number, a: number) => [C + r * Math.sin(a), C - r * Math.cos(a)];
/** A point `along` a ray at angle `a`, moved `side` to its right. */
const beside = (a: number, along: number, side: number) => [C + along * Math.sin(a) + side * Math.cos(a), C - along * Math.cos(a) + side * Math.sin(a)];

/** A ring slice with evenly rounded corners and the same gap at both ends. */
function slicePath(i: number, n: number) {
  const ring = (r: number, s: number) => `M${C} ${C - r}A${r} ${r} 0 1 ${s} ${C} ${C + r}A${r} ${r} 0 1 ${s} ${C} ${C - r}Z`;
  if (n === 1) return ring(R1, 1) + ring(R0, 0);
  const step = (2 * Math.PI) / n;
  const [a, b] = [(i - 0.5) * step, (i + 0.5) * step];
  const [ro, ri, off] = [R1 - ROUND, R0 + ROUND, GAP + ROUND];
  const [out, inn] = [Math.asin(off / ro), Math.asin(off / ri)];
  const [so, si] = [Math.sqrt(ro * ro - off * off), Math.sqrt(ri * ri - off * off)];
  const bend = `A${ROUND} ${ROUND} 0 0 1`;
  const p = (v: number[]) => v.map((x) => x.toFixed(2)).join(" ");
  return `M${p(beside(a, so, GAP))}${bend} ${p(dot(R1, a + out))}A${R1} ${R1} 0 0 1 ${p(dot(R1, b - out))}${bend} ${p(beside(b, so, -GAP))}L${p(beside(b, si, -GAP))}${bend} ${p(dot(R0, b - inn))}A${R0} ${R0} 0 0 0 ${p(dot(R0, a + inn))}${bend} ${p(beside(a, si, GAP))}Z`;
}

/** Which slice is under a point of the disc, or -1. Pixels, with the disc `size` wide. */
export function hit(x: number, y: number, n: number, size: number) {
  const [dx, dy] = [x - size / 2, y - size / 2];
  const r = (Math.hypot(dx, dy) * SIZE) / size;
  // A bit past the edge still counts, so a quick throw doesn't miss.
  if (!n || r < R0 - 6 || r > C) return -1;
  const step = (2 * Math.PI) / n;
  return Math.floor(((Math.atan2(dx, -dy) + 2 * Math.PI + step / 2) % (2 * Math.PI)) / step) % n;
}

/** The wheel itself: frosted glass, soft slices, and a pill in the middle. `glass` is a 40 by 40 picture of what is behind it. */
export function Disc({ slices, over, name, pill, glass, className = "" }: { slices: DiscSlice[]; over: number; name?: string; pill?: ReactNode; glass?: string; className?: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    if (!glass) return;
    const px = Uint8ClampedArray.from(atob(glass), (c) => c.charCodeAt(0));
    const side = Math.sqrt(px.length / 4);
    if (!side || !Number.isInteger(side)) return;
    canvas.current!.width = canvas.current!.height = side;
    canvas.current!.getContext("2d")!.putImageData(new ImageData(px, side, side), 0, 0);
  }, [glass]);
  return (
    <div className={`disc ${className}`}>
      <div className="glass">{glass && <canvas ref={canvas} />}</div>
      <svg viewBox={`0 0 ${SIZE} ${SIZE}`} className="absolute inset-0 size-full">
        {slices.map((s, i) => {
          const [x, y] = dot((R0 + R1) / 2, (i / slices.length) * 2 * Math.PI);
          return (
            <g key={s.id} className={`slice ${i === over ? "on" : ""}`}>
              <path className="shape" d={slicePath(i, slices.length)} />
              {s.icon && <s.icon x={x - 11} y={y - 21} size={22} strokeWidth={1.7} />}
              <text x={x} y={y + (s.icon ? 17 : 5.5)} textAnchor="middle" fill="currentColor" fontSize={s.icon ? 12 : s.label.length > 5 ? 13 : 16} fontWeight={s.icon ? 500 : 600}>
                {s.label}
              </text>
            </g>
          );
        })}
      </svg>
      <div className="absolute inset-0 grid place-items-center">
        <div className="flex w-[34%] flex-col items-center gap-1.5 text-center">
          {name && <span className="text-[11.5px] font-medium text-ink/65">{name}</span>}
          {pill && <span className={`max-w-full truncate rounded-full px-3 py-1 text-[13px] font-semibold ${over >= 0 ? "bg-acc text-white" : "bg-white/85"}`}>{pill}</span>}
        </div>
      </div>
    </div>
  );
}
