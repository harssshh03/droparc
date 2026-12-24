"use client";
import { useEffect, useState } from "react";
import { play } from "cuelume";
import {
  Archive,
  Captions,
  File,
  FileText,
  FolderInput,
  Image as ImageIcon,
  Pin,
  Presentation,
  Share2,
  SquareTerminal,
  Table,
  Copy,
  type LucideIcon,
} from "lucide-react";
import { CATS, type Cat } from "../lib/registry";

export const ACTIONS: [string, LucideIcon, string][] = [
  ["Share", Share2, "Open the Windows share sheet for files and folders."],
  [
    "Float",
    Pin,
    "Keep files on an always-on-top shelf and drag them into another app.",
  ],
  ["Copy", Copy, "Copy files to the clipboard, ready to paste in Explorer."],
  [
    "Move",
    FolderInput,
    "Choose a destination folder and move the originals there.",
  ],
  ["Copy Path", FileText, "Copy full file paths as text, one path per line."],
  [
    "Terminal",
    SquareTerminal,
    "Open a folder, or a file’s containing folder, in Windows Terminal.",
  ],
];
const TAB_ICONS: Record<string, LucideIcon> = {
  images: ImageIcon,
  pdf: FileText,
  documents: File,
  slides: Presentation,
  sheets: Table,
  subs: Captions,
  archives: Archive,
};
const P = (r: number, a: number) => [
  200 + r * Math.cos(a),
  200 + r * Math.sin(a),
];

function seg(i: number, n: number) {
  const a0 = (i / n) * 2 * Math.PI - Math.PI / 2 + 0.137,
    a1 = ((i + 1) / n) * 2 * Math.PI - Math.PI / 2 - 0.137;
  const [r0, r1] = [84, 170];
  const [x0, y0] = P(r1, a0),
    [x1, y1] = P(r1, a1),
    [x2, y2] = P(r0, a1),
    [x3, y3] = P(r0, a0);
  const [lx, ly] = P((r0 + r1) / 2, (a0 + a1) / 2);
  return {
    d: `M${x0} ${y0}A${r1} ${r1} 0 0 1 ${x1} ${y1}L${x2} ${y2}A${r0} ${r0} 0 0 0 ${x3} ${y3}Z`,
    lx,
    ly,
  };
}

export function WheelSvg({
  items,
  icons,
  active,
  center,
  onHover,
  onPick,
}: {
  items: string[];
  icons?: LucideIcon[];
  active?: string | null;
  center?: string;
  onHover?: (s: string | null) => void;
  onPick?: (s: string) => void;
}) {
  return (
    <svg viewBox="0 0 400 400" className="w-full">
      <circle cx="200" cy="200" r="198" className="disc" />
      {items.map((it, i) => {
        const { d, lx, ly } = seg(i, items.length);
        const on = active === it;
        const Ic = icons?.[i];
        return (
          <g
            key={it}
            data-seg={it}
            tabIndex={0}
            role="button"
            aria-label={it}
            onPointerEnter={() => onHover?.(it)}
            onPointerLeave={() => onHover?.(null)}
            onFocus={() => onHover?.(it)}
            onClick={() => onPick?.(it)}
            onKeyDown={(e) =>
              (e.key === "Enter" || e.key === " ") && onPick?.(it)
            }
          >
            <path d={d} className="segb" />
            <path d={d} className={`seg ${on ? "on" : ""}`} />
            {Ic && (
              <Ic
                x={lx - 11}
                y={ly - 28}
                width={22}
                height={22}
                className={`ic ${on ? "on" : ""}`}
              />
            )}
            <text
              x={lx}
              y={Ic ? ly + 14 : ly + 1}
              textAnchor="middle"
              dominantBaseline="middle"
              className={`t ${on ? "on" : ""}`}
              style={Ic ? { fontSize: 12 } : undefined}
            >
              {Ic ? it.toUpperCase() : it}
            </text>
          </g>
        );
      })}
      <rect x="135" y="172" width="130" height="56" rx="28" className="pill" />
      <text
        x="200"
        y="201"
        textAnchor="middle"
        dominantBaseline="middle"
        style={{ fill: "var(--ink)", fontSize: 19, fontWeight: 400 }}
      >
        {center ?? active ?? ""}
      </text>
    </svg>
  );
}

export function Key({
  sym,
  name,
  pressed,
}: {
  sym: string;
  name: string;
  pressed?: boolean;
}) {
  return (
    <div className="keycap" aria-pressed={pressed}>
      <span className="s">{sym}</span>
      <span className="mute">{name}</span>
    </div>
  );
}

export function StaticWheel({
  items,
  icons,
  sym,
  name,
  label,
}: {
  items: string[];
  icons?: LucideIcon[];
  sym: string;
  name: string;
  label: (h: string) => string;
}) {
  const [h, setH] = useState<string | null>(null);
  return (
    <figure className="flex flex-col items-center">
      <Key sym={sym} name={name} />
      <div className="my-4 w-72">
        <WheelSvg
          items={items}
          icons={icons}
          active={h ?? items[0]}
          onHover={setH}
          onPick={() => play("select", { emphasis: "subtle" })}
        />
      </div>
      <figcaption className="text-xs mute">{label(h ?? items[0])}</figcaption>
    </figure>
  );
}

const ICONS = [
  "DOCX",
  "PDF",
  "EPUB",
  "PPTX",
  "PAGES",
  "GZ",
  "TAR",
  "ZIP",
  "TXT",
  "ODS",
  "XLSX",
];
export function Tile({ ext }: { ext: string }) {
  if (ICONS.includes(ext))
    return (
      <img
        src={`/icons/${ext.toLowerCase()}.png`}
        alt={ext}
        width={56}
        height={56}
        className="h-14 w-14 object-contain"
      />
    );
  return (
    <div className="relative h-14 w-14">
      <img
        src="/icons/blank.png"
        alt=""
        width={56}
        height={56}
        className="h-14 w-14 object-contain"
      />
      <span className="absolute inset-x-0 bottom-2.5 text-center text-[9px] font-bold mute">
        {ext}
      </span>
    </div>
  );
}

const DOC = CATS.find((c) => c.id === "documents") as Cat;
type Pt = { x: number; y: number };

export function HeroDemo() {
  const [shift, setShift] = useState(false);
  const [latched, setLatched] = useState(false);
  const [pos, setPos] = useState<Pt | null>(null);
  const [anchor, setAnchor] = useState<Pt | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  const [job, setJob] = useState<{ fmt: string; p: number } | null>(null);
  const wheel = !!pos && (shift || latched);

  useEffect(() => {
    const d = (e: KeyboardEvent) => e.key === "Shift" && setShift(true),
      u = (e: KeyboardEvent) => e.key === "Shift" && setShift(false);
    window.addEventListener("keydown", d);
    window.addEventListener("keyup", u);
    return () => {
      window.removeEventListener("keydown", d);
      window.removeEventListener("keyup", u);
    };
  }, []);
  useEffect(() => {
    if (wheel) play("open", { emphasis: "subtle" });
  }, [wheel]);
  useEffect(() => {
    if (hover && wheel) play("select", { emphasis: "subtle" });
  }, [hover, wheel]);
  useEffect(() => {
    if (wheel && !anchor && pos) setAnchor(pos);
    if (!pos) setAnchor(null);
  }, [wheel, anchor, pos]);
  useEffect(() => {
    if (!job) return;
    if (job.p >= 100) {
      play("ready", { emphasis: "subtle" });
      const t = setTimeout(() => setJob(null), 2200);
      return () => clearTimeout(t);
    }
    const t = setTimeout(
      () => setJob({ ...job, p: Math.min(100, job.p + 12) }),
      90,
    );
    return () => clearTimeout(t);
  }, [job]);

  const move = (e: React.PointerEvent) => {
    if (!pos) return;
    setPos({ x: e.clientX, y: e.clientY });
    setHover(
      document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest("[data-seg]")
        ?.getAttribute("data-seg") ?? null,
    );
  };
  const up = () => {
    if (wheel && hover) {
      play("tap", { emphasis: "strong" });
      setJob({ fmt: hover, p: 0 });
    } else play("close", { emphasis: "subtle" });
    setPos(null);
    setHover(null);
  };

  return (
    <div className="relative">
      <div className="flex flex-col items-center gap-2">
        <button
          aria-label="Shift key, tap to latch"
          onClick={() => setLatched((v) => !v)}
        >
          <Key sym="⇧" name="shift" pressed={shift || latched} />
        </button>
        <p className="text-xs mute">
          Hold Shift, or tap the key, then drag the file onto a format.
        </p>
      </div>
      <div className="relative mx-auto mt-8 grid h-56 max-w-xl select-none place-items-center">
        <div
          role="button"
          tabIndex={0}
          aria-label="Sample document, drag me"
          style={{ touchAction: "none", opacity: pos ? 0.3 : 1 }}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            setPos({ x: e.clientX, y: e.clientY });
            play("select");
          }}
          onPointerMove={move}
          onPointerUp={up}
          onPointerCancel={up}
          className="flex cursor-grab flex-col items-center gap-3 active:cursor-grabbing"
        >
          <Tile ext="DOCX" />
          <span className="chip px-3 py-1 text-xs">report.docx</span>
        </div>
      </div>
      {pos && (
        <div
          className="chip pointer-events-none fixed z-30 px-3 py-1.5 text-xs"
          style={{ left: pos.x, top: pos.y, transform: "translate(-50%,-50%)" }}
        >
          report.docx
        </div>
      )}
      {wheel && anchor && (
        <div
          className="fixed z-20 w-72"
          style={{
            left: anchor.x,
            top: anchor.y,
            transform: "translate(-50%,-50%)",
          }}
        >
          <WheelSvg items={DOC.outputs} active={hover} center="docx" />
        </div>
      )}
      <div
        className="glass absolute left-1/2 top-24 w-64 -translate-x-1/2 rounded-xl p-3 text-sm shadow-sm transition-opacity"
        style={{ opacity: job ? 1 : 0 }}
        aria-live="polite"
      >
        {job && (
          <>
            <p>
              {job.p >= 100
                ? `Saved report.${job.fmt.toLowerCase()} (demo)`
                : `Converting to ${job.fmt}…`}
            </p>
            <div className="mt-2 h-1 rounded bg-[var(--line)]">
              <div
                className="h-full rounded bg-[var(--acc)]"
                style={{ width: `${job.p}%` }}
              />
            </div>
          </>
        )}
      </div>
    </div>
  );
}

export function Formats() {
  const [id, setId] = useState("documents");
  const c = CATS.find((x) => x.id === id) as Cat;
  return (
    <div>
      <div
        role="tablist"
        className="mx-auto flex w-fit max-w-full gap-1 overflow-x-auto rounded-2xl p-1 text-sm"
      >
        {CATS.map((k) => {
          const Ic = TAB_ICONS[k.id];
          return (
            <button
              key={k.id}
              role="tab"
              aria-selected={id === k.id}
              data-cuelume-select
              onClick={() => setId(k.id)}
              className={`flex shrink-0 items-center gap-2 rounded-xl px-3 py-2 ${id === k.id ? "card shadow-sm" : "mute hover:text-[var(--ink)]"}`}
            >
              <Ic size={16} />
              {k.name}
            </button>
          );
        })}
      </div>
      <div className="card mt-4 px-6 py-10 text-center" key={id}>
        <h3 className="text-3xl font-medium tracking-tight">
          {c.name} conversions
        </h3>
        <div className="mx-auto mt-6 w-fit">
          <StaticWheel
            items={c.outputs}
            sym="⇧"
            name="shift"
            label={(h) => `Convert to ${h}`}
          />
        </div>
        <p className="mx-auto mt-4 max-w-md text-xs mute">
          Start dragging, then tap a key. The wheel stays open until you drop.
          Change the keys in Settings.
        </p>
      </div>
      <div className="mt-4 grid gap-4 md:grid-cols-3">
        {c.cards.map(([t, d, a, b]) => (
          <div key={t} className="card p-6">
            <div className="flex h-24 items-center justify-center gap-5">
              <Tile ext={a} />
              <span className="mute">→</span>
              <Tile ext={b} />
            </div>
            <h4 className="mt-6 font-medium">{t}</h4>
            <p className="mt-1 text-sm mute">{d}</p>
          </div>
        ))}
      </div>
    </div>
  );
}

export function ActionsSection() {
  return (
    <div className="mt-6 grid gap-4 md:grid-cols-[300px_1fr]">
      <div className="card p-6">
        <StaticWheel
          items={ACTIONS.map((a) => a[0])}
          icons={ACTIONS.map((a) => a[1])}
          sym="^"
          name="ctrl"
          label={(h) => h}
        />
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        {ACTIONS.map(([t, Ic, d]) => (
          <div key={t} className="card p-6">
            <Ic size={22} strokeWidth={1.5} />
            <h3 className="mt-6 font-medium">{t}</h3>
            <p className="mt-1 text-sm mute">{d}</p>
          </div>
        ))}
      </div>
    </div>
  );
}
