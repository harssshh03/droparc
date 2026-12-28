import { X } from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import type { Done } from "./ipc";
import { baseName, fmtSize } from "./util";

/** The mark: a file in the middle of the wheel, with one slice chosen. */
export const Logo = ({ size = 28 }: { size?: number }) => <img src="/logo.svg" alt="" width={size} height={size} />;

export const Keys = ({ keys }: { keys: string[] }) => (
  <span className="inline-flex items-center gap-1">
    {keys.map((k) => (
      <kbd key={k} className="key font-sans">
        {k}
      </kbd>
    ))}
  </span>
);

export function Switch({ on, onChange, label, disabled }: { on: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className={`relative h-6 w-10 shrink-0 rounded-full transition-colors ${on ? "bg-acc" : "bg-[color-mix(in_srgb,var(--mute)_45%,var(--card))]"}`}
    >
      <span className={`absolute top-[3px] left-[3px] size-[18px] rounded-full bg-white transition-transform ${on ? "translate-x-4" : ""}`} />
    </button>
  );
}

export function Choice<T extends string | number>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange: (v: T) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="flex gap-0.5 rounded-[10px] bg-soft p-[3px]">
      {options.map(([v, text]) => (
        <button
          key={String(v)}
          role="radio"
          aria-checked={v === value}
          onClick={() => onChange(v)}
          className={`h-7 flex-1 rounded-[7px] px-2 text-[13px] font-medium whitespace-nowrap ${v === value ? "bg-white shadow-[0_1px_2px_rgb(24_24_27/0.18)]" : "text-mute hover:text-ink"}`}
        >
          {text}
        </button>
      ))}
    </div>
  );
}

export function Slider({ label, value, min, max, step = 1, onChange, show }: { label: string; value: number; min: number; max: number; step?: number; onChange: (v: number) => void; show?: string }) {
  return (
    <label className="block">
      <span className="flex justify-between text-[13px]">
        <span className="font-medium">{label}</span>
        <span className="text-mute tabular-nums">{show ?? value}</span>
      </span>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(+e.target.value)} style={{ "--v": `calc(9px + (100% - 18px) * ${(value - min) / (max - min)})` } as CSSProperties} />
    </label>
  );
}

export const Labelled = ({ label, children }: { label: string; children: ReactNode }) => (
  <div>
    <div className="mb-1.5 text-[13px] font-medium">{label}</div>
    {children}
  </div>
);

export function Swatches({ value, colors, onChange }: { value: string; colors: string[]; onChange: (c: string) => void }) {
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {colors.map((c) => (
        <button
          key={c}
          aria-label={`Colour ${c}`}
          aria-pressed={c === value}
          onClick={() => onChange(c)}
          style={{ background: c }}
          className={`size-6 rounded-full border border-black/15 ${c === value ? "outline-2 outline-offset-2 outline-acc" : ""}`}
        />
      ))}
      <input type="color" aria-label="Any colour" value={value} onChange={(e) => onChange(e.target.value)} className="size-7 cursor-pointer rounded-full border-0 bg-transparent p-0" />
    </div>
  );
}

/** Progress. Slides back and forth until the first real number arrives. */
export const Bar = ({ value }: { value: number }) => (
  <div role="progressbar" aria-valuenow={value > 0.01 ? Math.round(value * 100) : undefined} className="h-1 w-full overflow-hidden rounded-full bg-soft">
    {value > 0.01 ? <div className="h-full rounded-full bg-acc transition-[width] duration-200" style={{ width: `${value * 100}%` }} /> : <div className="h-full w-[30%] animate-[slide_1.1s_ease-in-out_infinite] rounded-full bg-acc" />}
  </div>
);

/** What a finished tool made, in a few words. */
export function summary(d: Done) {
  if (!d.outputs.length && d.failed.length) return { title: d.failed[0][1] };
  if (d.text !== null) return d.text ? { title: "Text copied", detail: d.text.trim().slice(0, 120) } : { title: "No text found" };
  const title = d.outputs.length === 1 ? baseName(d.outputs[0]) : `${d.outputs.length} files saved`;
  const saved = d.before && d.after && d.after < d.before * 0.97 ? `, ${Math.round((1 - d.after / d.before) * 100)}% smaller` : "";
  return { title, detail: `${fmtSize(d.after)}${saved}` };
}

/** The top of a window: drag it to move, X puts it away. */
export function TitleBar({ title, left, onClose }: { title?: ReactNode; left?: ReactNode; onClose: () => void }) {
  return (
    <header data-tauri-drag-region className="grid h-13 shrink-0 grid-cols-[1fr_auto_1fr] items-center px-2.5">
      <div data-tauri-drag-region className="flex items-center">
        {left}
      </div>
      <div data-tauri-drag-region className="text-[14px] font-semibold">
        {title}
      </div>
      <button className="btn plain icon justify-self-end" aria-label="Close" title="Close" onClick={onClose}>
        <X size={17} />
      </button>
    </header>
  );
}
