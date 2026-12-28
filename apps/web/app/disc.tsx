"use client";
import type { Slice } from "../lib/features";

const SIZE = 360;
const C = SIZE / 2;
const [R0, R1] = [70, 155];
/** Half the gap between slices, and how round their corners are */
const [GAP, ROUND] = [2.2, 11];

const dot = (r: number, a: number) => [C + r * Math.sin(a), C - r * Math.cos(a)];
const beside = (a: number, along: number, side: number) => [C + along * Math.sin(a) + side * Math.cos(a), C - along * Math.cos(a) + side * Math.sin(a)];

/** The same ring slice as in the app: evenly rounded corners, the same gap at both ends. */
function slicePath(i: number, n: number) {
  const step = (2 * Math.PI) / n;
  const [a, b] = [(i - 0.5) * step, (i + 0.5) * step];
  const [ro, ri, off] = [R1 - ROUND, R0 + ROUND, GAP + ROUND];
  const [out, inn] = [Math.asin(off / ro), Math.asin(off / ri)];
  const [so, si] = [Math.sqrt(ro * ro - off * off), Math.sqrt(ri * ri - off * off)];
  const bend = `A${ROUND} ${ROUND} 0 0 1`;
  const p = (v: number[]) => v.map((x) => x.toFixed(2)).join(" ");
  return `M${p(beside(a, so, GAP))}${bend} ${p(dot(R1, a + out))}A${R1} ${R1} 0 0 1 ${p(dot(R1, b - out))}${bend} ${p(beside(b, so, -GAP))}L${p(beside(b, si, -GAP))}${bend} ${p(dot(R0, b - inn))}A${R0} ${R0} 0 0 0 ${p(dot(R0, a + inn))}${bend} ${p(beside(a, si, GAP))}Z`;
}

export function Disc({ slices, over, onOver, name }: { slices: Slice[]; over: number; onOver: (i: number) => void; name: string }) {
  return (
    <div className="disc">
      <div className="glass" />
      <svg viewBox={`0 0 ${SIZE} ${SIZE}`} className="absolute inset-0 size-full">
        {slices.map((s, i) => {
          const [x, y] = dot((R0 + R1) / 2, (i / slices.length) * 2 * Math.PI).map((v) => +v.toFixed(2));
          return (
            <g key={s.label} role="button" tabIndex={0} aria-label={`${s.label}: ${s.hint}`} className={`slice ${i === over ? "on" : ""}`} onPointerEnter={() => onOver(i)} onFocus={() => onOver(i)} onClick={() => onOver(i)}>
              <path className="shape" d={slicePath(i, slices.length)} />
              {s.icon && <s.icon x={x - 11} y={y - 21} size={22} strokeWidth={1.7} />}
              <text x={x} y={y + (s.icon ? 17 : 5.5)} textAnchor="middle" fill="currentColor" fontSize={s.icon ? 12 : 16} fontWeight={s.icon ? 500 : 600}>
                {s.label}
              </text>
            </g>
          );
        })}
      </svg>
      <div className="pointer-events-none absolute inset-0 grid place-items-center">
        <div className="flex flex-col items-center gap-1.5">
          <span className="text-xs font-medium text-mute">{name}</span>
          <span className="rounded-full bg-acc px-2.5 py-0.5 text-[13px] font-medium text-white">{slices[over].label}</span>
        </div>
      </div>
    </div>
  );
}
