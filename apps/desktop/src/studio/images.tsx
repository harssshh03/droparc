import { FlipHorizontal2, FlipVertical2, ImagePlus, Link, RotateCcw, RotateCw, Unlink } from "lucide-react";
import { useEffect, useState } from "react";
import { pickFiles } from "../lib/actions";
import { imageUrl, invoke, type Area, type Done } from "../lib/ipc";
import { Choice, Labelled, Slider, Swatches } from "../lib/ui";
import { baseName, errText, fmtSize } from "../lib/util";
import { Thumb } from "../lib/Thumb";
import { CropBox, RedactBoxes } from "./Boxes";
import { DrawSheet, DrawTools, render, useDraw, useSheet } from "./Draw";
import { Hint, Pane, Stage, useImage, useLoaded, useStudio } from "./kit";
import { Sort } from "./Sort";

const RATIOS: [string, string][] = [["free", "Free"], ["1:1", "1:1"], ["4:3", "4:3"], ["3:2", "3:2"], ["16:9", "16:9"], ["9:16", "9:16"]];
const FULL: Area = { x: 0.08, y: 0.08, w: 0.84, h: 0.84 };
export const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

/** The largest box of this shape in the middle, as fractions of a w by h picture. */
export function fitRatio(ratio: string, w: number, h: number): { box: Area; ratio?: number } {
  if (ratio === "free") return { box: FULL };
  const [a, b] = ratio.split(":").map(Number);
  const r = ((a / b) * h) / w;
  const bw = Math.min(1, r) * 0.94;
  return { box: { x: (1 - bw) / 2, y: (1 - bw / r) / 2, w: bw, h: bw / r }, ratio: r };
}

export function CropPane({ kind, src, error, op, size, children }: { kind: string; src?: string; error?: string; op: (a: Area) => Record<string, unknown> & { op: string }; size?: [number, number]; children?: React.ReactNode }) {
  const [ratio, setRatio] = useState("free");
  const [box, setBox] = useState(FULL);
  const [dim, setDim] = useState<[number, number]>([1, 1]);
  useEffect(() => (setBox(FULL), setRatio("free")), [src]);
  const real = size ?? dim;
  const fit = fitRatio(ratio, ...dim);
  return (
    <Pane
      action={`Crop ${kind}`}
      disabled={!src}
      op={() => op(box)}
      preview={
        <Stage src={src} error={error}>
          {(w, h) => (
            <>
              <Tell w={w} h={h} on={setDim} />
              <CropBox value={box} onChange={setBox} ratio={fit.ratio} />
            </>
          )}
        </Stage>
      }
    >
      {children}
      <Choice label="Shape" value={ratio} onChange={(v) => (setRatio(v), setBox(fitRatio(v, ...dim).box))} options={RATIOS} />
      {/* A PDF page has no pixels of its own. */}
      {kind === "picture" && real[0] > 1 && <SizeFields box={box} size={real} ratio={fit.ratio} onChange={setBox} />}
    </Pane>
  );
}

/** The size of the crop in pixels. Type a number to set it exactly. */
export function SizeFields({ box, size, ratio, onChange }: { box: Area; size: [number, number]; ratio?: number; onChange: (a: Area) => void }) {
  const set = (side: "w" | "h", px: number) => {
    let w = side === "w" ? px / size[0] : ratio ? (px / size[1]) * ratio : box.w;
    let h = side === "h" ? px / size[1] : ratio ? w / ratio : box.h;
    const k = ratio ? Math.min(1, 1 / w, 1 / h) : 1;
    [w, h] = [Math.min(1, w * k), Math.min(1, h * k)];
    onChange({ ...box, w, h, x: Math.min(box.x, 1 - w), y: Math.min(box.y, 1 - h) });
  };
  return (
    <div className="grid grid-cols-2 gap-2">
      <PxField label="W" name="Width" value={Math.round(box.w * size[0])} onChange={(v) => set("w", v)} />
      <PxField label="H" name="Height" value={Math.round(box.h * size[1])} onChange={(v) => set("h", v)} />
    </div>
  );
}

function PxField({ label, name, value, onChange }: { label: string; name: string; value: number; onChange: (v: number) => void }) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    if (text !== null && /^\d+$/.test(text) && +text > 0) onChange(+text);
    setText(null);
  };
  return (
    <label className="relative block">
      <span className="absolute top-2 left-3 text-[13px] text-mute">{label}</span>
      <input className="field pl-9 tabular-nums" inputMode="numeric" aria-label={`${name} in pixels`} value={text ?? value} onChange={(e) => setText(e.target.value)} onBlur={done} onKeyDown={(e) => e.key === "Enter" && done()} />
    </label>
  );
}

/** Reports the picture's size to the parent once it is known. */
export function Tell({ w, h, on }: { w: number; h: number; on: (s: [number, number]) => void }) {
  useEffect(() => on([w, h]), [w, h]);
  return null;
}

export function ImageCrop() {
  const path = useStudio().paths[0];
  const { value, error } = useImage(path, 0);
  return <CropPane kind="picture" src={value} error={error} op={(area) => ({ op: "image_crop", path, area })} />;
}

export function ImageRedact() {
  const path = useStudio().paths[0];
  const { value, error } = useImage(path);
  const [areas, setAreas] = useState<Area[]>([]);
  const [mode, setMode] = useState("solid");
  useEffect(() => setAreas([]), [path]);
  return (
    <Pane action="Hide for good" disabled={!areas.length} op={() => ({ op: "image_redact", path, areas, mode })} preview={<Stage src={value} error={error}>{() => <RedactBoxes value={areas} onChange={setAreas} />}</Stage>}>
      <Hint>Drag over anything private. It is removed for good.</Hint>
      <Labelled label="Cover with">
        <Choice label="Cover with" value={mode} onChange={setMode} options={[["solid", "Black"], ["blur", "Blur"], ["pixelate", "Pixels"]]} />
      </Labelled>
      {mode !== "solid" && <Hint>For passwords and card numbers use Black. Blurred text can sometimes be guessed.</Hint>}
    </Pane>
  );
}

export function ImageCutout() {
  const path = useStudio().paths[0];
  const { value, error } = useImage(path);
  const [strength, setStrength] = useState(24);
  return (
    <Pane action="Remove background" op={() => ({ op: "image_cutout", path, strength })} preview={<Stage src={value} error={error} />}>
      <Slider label="Strength" value={strength} min={4} max={90} onChange={setStrength} />
      <Hint>For plain backdrops, like product shots, logos and scans.</Hint>
    </Pane>
  );
}

/** Soft mixes of four corner colours, then plain ones */
const MESHES = [
  ["#ffd3a8", "#ff9a8b", "#ffe9d2", "#f76e8e"],
  ["#c9e4ff", "#a7b8ff", "#e9f4ff", "#c79bff"],
  ["#d7f7e0", "#8fdcc4", "#f4ffe0", "#5bb8c9"],
  ["#ffd9ec", "#e7a8f0", "#fff0e0", "#9fb4ff"],
  ["#2b3a67", "#6a4c93", "#162447", "#c06c84"],
  ["#fff3c4", "#ffd06b", "#fffbe8", "#ff9f68"],
  ["#f4f4f7", "#dfe3ec", "#ffffff", "#cfd5e2"],
];
const PLAINS = ["#ffffff", "#eceef2", "#16181d", "#d92d55", "#2f6fed", "#f4b63f"];

/** Paints the same four corner mix as the saved file, small and stretched. */
export function mesh(colors: string[], n = 32) {
  const c = document.createElement("canvas");
  c.width = c.height = n;
  const g = c.getContext("2d")!;
  const img = g.createImageData(n, n);
  const k = colors.map(rgb);
  const ease = (t: number) => t * t * (3 - 2 * t);
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      const [u, v] = [ease(x / (n - 1)), ease(y / (n - 1))];
      for (let i = 0; i < 3; i++) img.data[(y * n + x) * 4 + i] = (k[0][i] * (1 - u) + k[1][i] * u) * (1 - v) + (k[2][i] * (1 - u) + k[3][i] * u) * v;
      img.data[(y * n + x) * 4 + 3] = 255;
    }
  g.putImageData(img, 0, 0);
  return `center / 100% 100% url("${c.toDataURL()}")`;
}
const MESH_BG = MESHES.map((m) => mesh(m));

export function ImageBackground() {
  const path = useStudio().paths[0];
  // Full size, so the space and corners match the saved file.
  const { value, error } = useImage(path, 0);
  const [colors, setColors] = useState(MESHES[0]);
  const [image, setImage] = useState<string | null>(null);
  // Kept as a share of the picture, so a small icon and a big photo look alike.
  const [[pad, round, dark], setLook] = useState([8, 2, 40]);
  const [ratio, setRatio] = useState("auto");
  const [dim, setDim] = useState<[number, number] | null>(null);
  const pic = useLoaded(() => (image ? imageUrl(image, 1400) : Promise.resolve("")), [image]);
  useEffect(() => setDim(null), [path]);
  const px = (v: number) => Math.round((Math.max(...(dim ?? [0, 0])) * v) / 100);
  const key = image ? "" : colors.join();
  const use = (c: string[]) => (setColors(c), setImage(null));
  const bg = pic.value ? `center / cover url("${pic.value}")` : new Set(colors).size === 1 ? colors[0] : (MESH_BG[MESHES.indexOf(colors)] ?? mesh(colors));
  const ring = (on: boolean) => `h-8 rounded-lg border border-line ${on ? "outline-2 outline-offset-2 outline-acc" : ""}`;
  return (
    <Pane
      action="Add background"
      disabled={!dim}
      op={() => ({ op: "image_background", path, colors: colors.map(rgb), image, padding: px(pad), radius: px(round), shadow: dark, ratio })}
      preview={error ? <Stage error={error} /> : <Backdrop src={value} dim={dim} setDim={setDim} pad={px(pad)} radius={px(round)} shadow={dark} ratio={ratio} bg={bg} />}
    >
      <Choice label="Shape" value={ratio} onChange={setRatio} options={[["auto", "Auto"], ["1:1", "1:1"], ["16:9", "16:9"], ["4:5", "4:5"]]} />
      <div className="grid grid-cols-7 gap-2">
        {MESHES.map((m, i) => (
          <button key={i} aria-label={`Soft background ${i + 1}`} aria-pressed={key === m.join()} onClick={() => use(m)} style={{ background: MESH_BG[i] }} className={ring(key === m.join())} />
        ))}
        {PLAINS.map((c) => (
          <button key={c} aria-label={`Plain background ${c}`} aria-pressed={key === [c, c, c, c].join()} onClick={() => use([c, c, c, c])} style={{ background: c }} className={ring(key === [c, c, c, c].join())} />
        ))}
        <button className={`${ring(!!image)} grid place-items-center bg-white text-mute hover:text-ink`} aria-label="Your own picture" title="Your own picture" onClick={() => pickFiles("image").then((p) => p[0] && setImage(p[0]))}>
          <ImagePlus size={16} />
        </button>
      </div>
      <Slider label="Padding" value={pad} min={0} max={40} step={0.5} onChange={(v) => setLook([v, round, dark])} show={`${px(pad)} px`} />
      <Slider label="Corners" value={round} min={0} max={25} step={0.5} onChange={(v) => setLook([pad, v, dark])} show={`${px(round)} px`} />
      <Slider label="Shadow" value={dark} min={0} max={100} onChange={(v) => setLook([pad, round, v])} show={`${dark}%`} />
    </Pane>
  );
}

/** Live preview of the background tool, drawn with CSS at the same proportions as the saved file. */
function Backdrop({ src, dim, setDim, pad, radius, shadow, ratio, bg }: { src?: string; dim: [number, number] | null; setDim: (d: [number, number]) => void; pad: number; radius: number; shadow: number; ratio: string; bg: string }) {
  const [room, setRoom] = useState([600, 500]);
  const [box, setBox] = useState<HTMLElement | null>(null);
  useEffect(() => {
    if (!box) return;
    const o = new ResizeObserver(([e]) => setRoom([e.contentRect.width, e.contentRect.height]));
    o.observe(box);
    return () => o.disconnect();
  }, [box]);
  let [w, h] = [(dim?.[0] ?? 1) + 2 * pad, (dim?.[1] ?? 1) + 2 * pad];
  if (ratio !== "auto") {
    const [x, y] = ratio.split(":").map(Number);
    if (w / h < x / y) w = (h * x) / y;
    else h = (w * y) / x;
  }
  const k = Math.min(room[0] / w, room[1] / h);
  return (
    <div ref={setBox} className="grid size-full place-items-center overflow-hidden">
      <div className="grid place-items-center overflow-hidden" style={dim ? { width: w * k, height: h * k, background: bg } : { opacity: 0 }}>
        {src && (
          <img
            src={src}
            alt=""
            onLoad={(e) => setDim([e.currentTarget.naturalWidth, e.currentTarget.naturalHeight])}
            style={dim ? { width: dim[0] * k, height: dim[1] * k, borderRadius: radius * k, boxShadow: shadow ? `0 ${(shadow / 3) * k}px ${shadow * k}px rgb(0 0 0 / 0.35)` : undefined } : undefined}
          />
        )}
      </div>
    </div>
  );
}

const PLAIN = { rotate: 0, flip_h: false, flip_v: false, brightness: 0, contrast: 0, saturation: 0 };

export function ImageAdjust() {
  const { paths } = useStudio();
  const { value, error } = useImage(paths[0], 0);
  const [o, setO] = useState(PLAIN);
  const [dim, setDim] = useState<[number, number]>([0, 0]);
  const [width, setWidth] = useState("");
  const [height, setHeight] = useState("");
  const [locked, setLocked] = useState(true);
  useEffect(() => (setO(PLAIN), setWidth(""), setHeight("")), [paths[0]]);
  const sideways = o.rotate % 180 !== 0;
  const [w, h] = sideways ? [dim[1], dim[0]] : dim;
  const num = (s: string) => (/^\d+$/.test(s) && +s > 0 ? Math.min(+s, 20000) : null);
  const set = (p: Partial<typeof PLAIN>) => setO({ ...o, ...p });
  const same = JSON.stringify(o) === JSON.stringify(PLAIN) && !num(width) && !num(height);
  return (
    <Pane
      action={paths.length > 1 ? `Save ${paths.length} pictures` : "Save picture"}
      disabled={same}
      op={() => ({ op: "image_edit", paths, ...o, width: num(width), height: locked && num(width) ? null : num(height) })}
      preview={
        <div className="size-full transition-transform" style={{ transform: `rotate(${o.rotate}deg) scale(${(o.flip_h ? -1 : 1) * (sideways ? 0.7 : 1)}, ${(o.flip_v ? -1 : 1) * (sideways ? 0.7 : 1)})`, filter: `brightness(${1 + o.brightness / 200}) contrast(${1 + o.contrast / 100}) saturate(${1 + o.saturation / 100})` }}>
          <Stage src={value} error={error} checks>
            {(a, b) => <Tell w={a} h={b} on={setDim} />}
          </Stage>
        </div>
      }
    >
      <Labelled label="Size in pixels">
        <div className="flex items-center gap-2">
          <input className="field" inputMode="numeric" aria-label="Width" placeholder={String(w || "Width")} value={width} onChange={(e) => (setWidth(e.target.value), locked && setHeight(num(e.target.value) && w ? String(Math.max(1, Math.round((num(e.target.value)! * h) / w))) : ""))} />
          <button className="btn plain icon shrink-0" aria-label="Keep the proportions" title={locked ? "Keeps the proportions" : "Width and height are separate"} aria-pressed={locked} onClick={() => setLocked(!locked)}>
            {locked ? <Link size={16} /> : <Unlink size={16} />}
          </button>
          <input className="field" inputMode="numeric" aria-label="Height" placeholder={String(h || "Height")} value={height} onChange={(e) => (setHeight(e.target.value), locked && setWidth(num(e.target.value) && h ? String(Math.max(1, Math.round((num(e.target.value)! * w) / h))) : ""))} />
        </div>
      </Labelled>
      <Labelled label="Turn">
        <div className="grid grid-cols-4 gap-1.5">
          <button className="btn sm" aria-label="Turn left" title="Turn left" onClick={() => set({ rotate: (o.rotate + 270) % 360 })}><RotateCcw size={16} /></button>
          <button className="btn sm" aria-label="Turn right" title="Turn right" onClick={() => set({ rotate: (o.rotate + 90) % 360 })}><RotateCw size={16} /></button>
          <button className="btn sm" aria-label="Mirror" title="Mirror" aria-pressed={o.flip_h} onClick={() => set({ flip_h: !o.flip_h })}><FlipHorizontal2 size={16} /></button>
          <button className="btn sm" aria-label="Flip" title="Flip" aria-pressed={o.flip_v} onClick={() => set({ flip_v: !o.flip_v })}><FlipVertical2 size={16} /></button>
        </div>
      </Labelled>
      <Slider label="Brightness" value={o.brightness} min={-100} max={100} onChange={(brightness) => set({ brightness })} />
      <Slider label="Contrast" value={o.contrast} min={-60} max={60} onChange={(contrast) => set({ contrast })} />
      <Slider label="Colour" value={o.saturation} min={-100} max={100} onChange={(saturation) => set({ saturation })} />
    </Pane>
  );
}

export function ImageCompress() {
  const { paths, info } = useStudio();
  const [how, setHow] = useState("quality");
  const [quality, setQuality] = useState(75);
  const [kb, setKb] = useState("500");
  const { value, error } = useImage(paths[0]);
  const target = Number(kb) > 0 ? Math.round(Number(kb) * 1024) : 0;
  return (
    <Pane action={paths.length > 1 ? `Compress ${paths.length} pictures` : "Compress"} disabled={how === "size" && !target} op={() => ({ op: "image_compress", paths, quality, target_bytes: how === "size" ? target : null })} preview={<Stage src={value} error={error} checks />}>
      <Hint>Now {fmtSize(info.bytes)}{paths.length > 1 ? " in total" : ""}</Hint>
      <Choice label="How" value={how} onChange={setHow} options={[["quality", "By quality"], ["size", "To a size"]]} />
      {how === "quality" ? (
        <Slider label="Quality" value={quality} min={20} max={95} onChange={setQuality} show={`${quality}%`} />
      ) : (
        <Labelled label="Each picture at most">
          <div className="flex items-center gap-2">
            <input className="field" inputMode="decimal" aria-label="Size in KB" value={kb} onChange={(e) => setKb(e.target.value)} /> KB
          </div>
          <div className="mt-2 flex gap-1.5">
            {["100", "500", "1024", "2048"].map((v) => (
              <button key={v} className="btn sm flex-1 !px-0" aria-pressed={kb === v} onClick={() => setKb(v)}>
                {+v >= 1024 ? `${+v / 1024} MB` : `${v} KB`}
              </button>
            ))}
          </div>
        </Labelled>
      )}
    </Pane>
  );
}

export function Collage() {
  const { paths, setPaths } = useStudio();
  const [columns, setColumns] = useState(0);
  const [gap, setGap] = useState(24);
  const [color, setColor] = useState("#ffffff");
  const cols = columns || Math.ceil(Math.sqrt(paths.length));
  return (
    <Pane
      action="Make collage"
      disabled={paths.length < 2}
      op={() => ({ op: "collage", paths, columns, gap, color: rgb(color) })}
      preview={
        <div className="grid h-full place-items-center overflow-auto">
          <div className="w-full max-w-[520px] rounded-lg p-3" style={{ background: color }}>
            <Sort items={paths} id={(p) => p} onChange={setPaths} name={(p) => baseName(p)} columns={`repeat(${Math.min(cols, paths.length)}, minmax(0, 1fr))`} min={2}>
              {(p) => <Thumb path={p} className="aspect-square w-full !rounded-md" />}
            </Sort>
          </div>
        </div>
      }
    >
      <Labelled label="Columns">
        <Choice label="Columns" value={columns} onChange={setColumns} options={[[0, "Auto"], [1, "1"], [2, "2"], [3, "3"], [4, "4"]]} />
      </Labelled>
      <Slider label="Gap" value={gap} min={0} max={120} onChange={setGap} />
      <Labelled label="Background">
        <Swatches value={color} colors={["#ffffff", "#eceef2", "#16181d", "#ffe9d6", "#dbe8ff"]} onChange={setColor} />
      </Labelled>
      <Hint>Drag the pictures to change their order.</Hint>
    </Pane>
  );
}

export function ImageDraw() {
  const path = useStudio().paths[0];
  const { value, error } = useImage(path, 0);
  const sheet = useSheet();
  const d = useDraw();
  const [dim, setDim] = useState<[number, number]>([1, 1]);
  useEffect(() => sheet.reset([]), [path]);
  const save = async (): Promise<Done> => {
    const blob = await render(sheet.items, ...dim, value!);
    try {
      return await invoke<Done>("save_drawing", new Uint8Array(await blob.arrayBuffer()), { headers: { path: encodeURIComponent(path) } });
    } catch (e) {
      throw new Error(errText(e));
    }
  };
  return (
    <Pane
      action="Save picture"
      disabled={!sheet.items.length}
      op={() => save}
      preview={
        <Stage src={value} error={error} checks>
          {(w, h) => (
            <>
              <Tell w={w} h={h} on={setDim} />
              <DrawSheet w={w} h={h} sheet={sheet} d={d} />
            </>
          )}
        </Stage>
      }
    >
      <DrawTools d={d} sheet={sheet} w={dim[0]} h={dim[1]} only={["select", "pen", "marker", "arrow", "box", "oval", "text", "sticker"]} />
    </Pane>
  );
}
