import { Pause, Play, Plus, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { fileUrl, invoke, type Area } from "../lib/ipc";
import { Choice, Labelled, Slider } from "../lib/ui";
import { baseName, clamp, fmtSize, fmtTime, parseTime } from "../lib/util";
import { CropBox } from "./Boxes";
import { fitRatio, SizeFields } from "./images";
import { follow, Hint, Pane, useLoaded, useStudio } from "./kit";
import { FileOrder } from "./pdfs";

type Media = { duration: number; width: number; height: number; has_video: boolean; has_audio: boolean };

function usePlayer() {
  const path = useStudio().paths[0];
  const ref = useRef<HTMLVideoElement>(null);
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [own, setOwn] = useState(0);
  const [broken, setBroken] = useState(false);
  const info = useLoaded(() => invoke<Media>("media_info", { path }), [path]);
  useEffect(() => (setTime(0), setOwn(0), setBroken(false), setPlaying(false)), [path]);
  const length = info.value?.duration || own;
  const seek = (t: number) => {
    const v = clamp(t, 0, length);
    setTime(v);
    if (ref.current) ref.current.currentTime = v;
  };
  const toggle = () => (ref.current?.paused ? void ref.current.play().catch(() => setBroken(true)) : ref.current?.pause());
  return { path, ref, time, setTime, playing, setPlaying, length, setOwn, broken, setBroken, seek, toggle, info };
}
type Player = ReturnType<typeof usePlayer>;

/** The clip with a play button. Some formats can be edited but not shown; that is said plainly. */
function Screen({ p, children, foot, range }: { p: Player; children?: ReactNode; foot?: ReactNode; range?: [number, number] }) {
  const { info } = useStudio();
  const video = info.kind === "video";
  const fit = p.info.value?.width ? p.info.value.width / p.info.value.height : undefined;
  return (
    <div className="flex h-full flex-col gap-4">
      <div className="grid min-h-0 flex-1 place-items-center">
        <div className="relative flex max-h-full max-w-full items-center justify-center" style={video && fit ? { aspectRatio: fit, height: fit < 1.4 ? "100%" : undefined, width: fit >= 1.4 ? "100%" : undefined } : undefined}>
          <video
            ref={p.ref}
            src={fileUrl(p.path)}
            preload="metadata"
            className={video && !p.broken ? "max-h-full max-w-full rounded-lg" : "size-0"}
            onLoadedMetadata={(e) => Number.isFinite(e.currentTarget.duration) && p.setOwn(e.currentTarget.duration)}
            onTimeUpdate={(e) => {
              const t = e.currentTarget.currentTime;
              p.setTime(t);
              if (range && t >= range[1] && !e.currentTarget.paused) {
                e.currentTarget.pause();
                p.seek(range[0]);
              }
            }}
            onPlay={() => p.setPlaying(true)}
            onPause={() => p.setPlaying(false)}
            onError={() => p.setBroken(true)}
          />
          {(!video || p.broken) && (
            <div className="px-10 py-16 text-center">
              <div className="text-[17px] font-semibold">{baseName(p.path)}</div>
              <div className="mt-1 text-mute">{p.broken ? "This format can't be played here, but it can still be edited." : fmtTime(p.length)}</div>
            </div>
          )}
          {children}
        </div>
      </div>
      <div className="flex items-center gap-3">
        <button className="btn icon !size-10 shrink-0 rounded-full" aria-label={p.playing ? "Pause" : "Play"} disabled={p.broken} onClick={() => (range && !p.playing && (p.time < range[0] || p.time >= range[1]) && p.seek(range[0]), p.toggle())}>
          {p.playing ? <Pause size={17} /> : <Play size={17} />}
        </button>
        <div className="min-w-0 flex-1">{foot ?? <Track p={p} />}</div>
        <span className="w-24 shrink-0 text-right text-[13px] text-mute tabular-nums">
          {fmtTime(p.time)} / {fmtTime(p.length)}
        </span>
      </div>
    </div>
  );
}

/** The timeline: click to jump, drag the ends to trim, marks where it is split. */
function Track({ p, range, onRange, marks = [] }: { p: Player; range?: [number, number]; onRange?: (r: [number, number]) => void; marks?: number[] }) {
  const ref = useRef<HTMLDivElement>(null);
  const pct = (t: number) => `${p.length ? (t / p.length) * 100 : 0}%`;
  const scrub = (e: React.PointerEvent) => {
    const r = ref.current!.getBoundingClientRect();
    const t = ((e.clientX - r.left) / r.width) * p.length;
    p.seek(t);
    follow(e, ref.current!, (dx) => p.seek(t + dx * p.length));
  };
  const handle = (i: 0 | 1) => {
    const set = (t: number) => {
      const next: [number, number] = [...range!];
      next[i] = i ? clamp(t, range![0] + 0.1, p.length) : clamp(t, 0, range![1] - 0.1);
      onRange!(next);
      p.seek(next[i]);
    };
    return (
      <div
        role="slider"
        tabIndex={0}
        aria-label={i ? "End" : "Start"}
        aria-valuemin={0}
        aria-valuemax={p.length}
        aria-valuenow={range![i]}
        aria-valuetext={fmtTime(range![i])}
        onKeyDown={(e) => {
          const by = { ArrowLeft: -0.1, ArrowRight: 0.1 }[e.key];
          if (by) e.preventDefault(), set(range![i] + by * (e.shiftKey ? 10 : 1));
        }}
        onPointerDown={(e) => follow(e, ref.current!, (dx) => set(range![i] + dx * p.length))}
        className="absolute inset-y-0 z-10 w-3 -translate-x-1/2 cursor-ew-resize touch-none rounded bg-acc"
        style={{ left: pct(range![i]) }}
      />
    );
  };
  return (
    <div ref={ref} onPointerDown={scrub} className="relative h-10 cursor-pointer touch-none rounded-lg bg-soft">
      {range && <div className="absolute inset-y-0 border-y-2 border-acc bg-acc-soft" style={{ left: pct(range[0]), width: pct(range[1] - range[0]) }} />}
      {marks.map((m) => (
        <div key={m} className="absolute inset-y-0 w-0.5 bg-acc" style={{ left: pct(m) }} />
      ))}
      <div className="pointer-events-none absolute -inset-y-1 w-0.5 -translate-x-1/2 rounded bg-ink" style={{ left: pct(p.time) }} />
      {range && onRange && p.length > 0 && (
        <>
          {handle(0)}
          {handle(1)}
        </>
      )}
    </div>
  );
}

function TimeField({ label, value, onChange }: { label: string; value: number; onChange: (t: number) => void }) {
  const [text, setText] = useState(fmtTime(value));
  useEffect(() => setText(fmtTime(value)), [value]);
  const done = () => {
    const t = parseTime(text);
    if (t === null) setText(fmtTime(value));
    else onChange(t);
  };
  return (
    <Labelled label={label}>
      <input className="field tabular-nums" aria-label={label} value={text} onChange={(e) => setText(e.target.value)} onBlur={done} onKeyDown={(e) => e.key === "Enter" && done()} />
    </Labelled>
  );
}

function useRange(p: Player, most = Infinity) {
  const [r, setR] = useState<[number, number]>([0, 0]);
  useEffect(() => setR([0, Math.min(p.length, most)]), [p.length, p.path]);
  return [r, setR] as const;
}

function Ends({ p, r, setR }: { p: Player; r: readonly [number, number]; setR: (r: [number, number]) => void }) {
  return (
    <>
      <div className="grid grid-cols-2 gap-2">
        <TimeField label="Start" value={r[0]} onChange={(t) => setR([clamp(t, 0, r[1] - 0.1), r[1]])} />
        <TimeField label="End" value={r[1]} onChange={(t) => setR([r[0], clamp(t, r[0] + 0.1, p.length)])} />
      </div>
      <div className="grid grid-cols-2 gap-2">
        <button className="btn sm" disabled={p.time >= r[1]} onClick={() => setR([p.time, r[1]])}>
          Start here
        </button>
        <button className="btn sm" disabled={p.time <= r[0]} onClick={() => setR([r[0], p.time])}>
          End here
        </button>
      </div>
    </>
  );
}

export function MediaTrim() {
  const p = usePlayer();
  const [r, setR] = useRange(p);
  const same = r[0] <= 0 && r[1] >= p.length;
  return (
    <Pane action="Trim" disabled={!p.length || same} op={() => ({ op: "media_trim", path: p.path, start: r[0], end: r[1] })} preview={<Screen p={p} range={r} foot={<Track p={p} range={r} onRange={setR} />} />}>
      <Ends p={p} r={r} setR={setR} />
      <Hint>Keeps {fmtTime(r[1] - r[0])}. Drag the ends of the bar.</Hint>
    </Pane>
  );
}

export function MediaGif() {
  const p = usePlayer();
  const [r, setR] = useRange(p, 6);
  const [width, setWidth] = useState(480);
  const secs = r[1] - r[0];
  return (
    <Pane action="Make GIF" disabled={!p.length} op={() => ({ op: "media_gif", path: p.path, start: r[0], end: r[1], width })} preview={<Screen p={p} range={r} foot={<Track p={p} range={r} onRange={setR} />} />}>
      <Ends p={p} r={r} setR={setR} />
      <Labelled label="Width">
        <Choice label="Width" value={width} onChange={setWidth} options={[[320, "320"], [480, "480"], [640, "640"], [800, "800"]]} />
      </Labelled>
      <Hint>
        {fmtTime(secs)} long. {secs > 15 ? "Long GIFs get very large. Under 15 seconds works best." : ""}
      </Hint>
    </Pane>
  );
}

function Marks({ p, marks, setMarks, add, empty }: { p: Player; marks: number[]; setMarks: (m: number[]) => void; add: string; empty: string }) {
  const here = Math.round(p.time * 10) / 10;
  return (
    <>
      <button className="btn w-full" disabled={!p.length || marks.includes(here)} onClick={() => setMarks([...marks, here].sort((a, b) => a - b))}>
        <Plus size={16} /> {add} {fmtTime(here)}
      </button>
      {marks.length ? (
        <ul className="space-y-1">
          {marks.map((m) => (
            <li key={m} className="flex items-center rounded-lg bg-soft pl-3 text-[13px] tabular-nums">
              <button className="flex-1 py-1.5 text-left" onClick={() => p.seek(m)}>
                {fmtTime(m)}
              </button>
              <button className="btn plain icon !size-7" aria-label={`Remove ${fmtTime(m)}`} onClick={() => setMarks(marks.filter((x) => x !== m))}>
                <X size={13} />
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <Hint>{empty}</Hint>
      )}
    </>
  );
}

export function MediaSplit() {
  const p = usePlayer();
  const [marks, setMarks] = useState<number[]>([]);
  useEffect(() => setMarks([]), [p.path]);
  const at = marks.filter((m) => m > 0 && m < p.length);
  return (
    <Pane action={at.length ? `Split into ${at.length + 1}` : "Split"} disabled={!at.length} op={() => ({ op: "media_split", path: p.path, at })} preview={<Screen p={p} foot={<Track p={p} marks={marks} />} />}>
      <Marks p={p} marks={marks} setMarks={setMarks} add="Split at" empty="Move the playhead, then add a split there." />
    </Pane>
  );
}

export function MediaFrames() {
  const p = usePlayer();
  const [marks, setMarks] = useState<number[]>([]);
  useEffect(() => setMarks([]), [p.path]);
  const at = marks.length ? marks : [p.time];
  return (
    <Pane action={at.length > 1 ? `Save ${at.length} pictures` : "Save this frame"} disabled={!p.length} op={() => ({ op: "media_frames", path: p.path, at })} preview={<Screen p={p} foot={<Track p={p} marks={marks} />} />}>
      <Marks p={p} marks={marks} setMarks={setMarks} add="Add frame" empty="Saves the frame you see. Add more to save several at once." />
    </Pane>
  );
}

export function MediaSpeed() {
  const p = usePlayer();
  const [factor, setFactor] = useState(1.5);
  useEffect(() => {
    if (p.ref.current) p.ref.current.playbackRate = factor;
  }, [factor, p.path]);
  return (
    <Pane action="Change speed" disabled={factor === 1} op={() => ({ op: "media_speed", path: p.path, factor })} preview={<Screen p={p} />}>
      <Slider label="Speed" value={factor} min={0.5} max={2} step={0.05} onChange={setFactor} show={`${factor}x`} />
      <Choice label="Common speeds" value={factor} onChange={setFactor} options={[[0.5, "0.5x"], [0.75, "0.75x"], [1.25, "1.25x"], [1.5, "1.5x"], [2, "2x"]]} />
      <Hint>
        New length: {fmtTime(p.length / factor)}. Voices keep their pitch. Press play to hear it.
      </Hint>
    </Pane>
  );
}

export function MediaCrop() {
  const p = usePlayer();
  const v = p.info.value;
  const [ratio, setRatio] = useState("free");
  const [box, setBox] = useState<Area>({ x: 0.1, y: 0.1, w: 0.8, h: 0.8 });
  const [w, h] = [v?.width || 1, v?.height || 1];
  const fit = fitRatio(ratio, w, h);
  return (
    <Pane action="Crop video" disabled={!v} op={() => ({ op: "media_crop", path: p.path, area: box })} preview={<Screen p={p}>{!p.broken && v && <CropBox value={box} onChange={setBox} ratio={fit.ratio} />}</Screen>}>
      <Labelled label="Shape">
        <Choice label="Shape" value={ratio} onChange={(r) => (setRatio(r), setBox(fitRatio(r, w, h).box))} options={[["free", "Free"], ["1:1", "1:1"], ["16:9", "16:9"], ["9:16", "9:16"]]} />
      </Labelled>
      <SizeFields box={box} size={[w, h]} ratio={fit.ratio} onChange={setBox} />
    </Pane>
  );
}

export function MediaCompress() {
  const { paths, info } = useStudio();
  const p = usePlayer();
  const [mb, setMb] = useState("");
  const each = info.bytes / paths.length / 1048576;
  const now = mb || String(Math.max(0.1, +(each / 2).toFixed(1)));
  const target = Math.round(Number(now) * 1048576);
  const picks = info.kind === "audio" ? [1, 3, 5, 10] : [8, 10, 25, 50];
  return (
    <Pane action={paths.length > 1 ? `Compress ${paths.length} files` : "Compress"} disabled={!(target > 0)} op={() => ({ op: "media_compress", paths, target_bytes: target })} preview={<Screen p={p} />}>
      <Hint>Now {fmtSize(info.bytes)}{paths.length > 1 ? " in total" : ""}</Hint>
      <Labelled label="At most">
        <div className="flex items-center gap-2">
          <input className="field" inputMode="decimal" aria-label="Size in MB" value={now} onChange={(e) => setMb(e.target.value)} /> MB
        </div>
        <div className="mt-2 grid grid-cols-4 gap-1.5">
          {picks.map((v) => (
            <button key={v} className="btn sm !px-0" aria-pressed={now === String(v)} onClick={() => setMb(String(v))}>
              {v} MB
            </button>
          ))}
        </div>
      </Labelled>
      {info.kind === "video" && <Hint>10 MB fits a free Discord message, 25 MB fits most email.</Hint>}
    </Pane>
  );
}

export function MediaJoin() {
  const { paths } = useStudio();
  return (
    <Pane action={`Join ${paths.length} clips`} disabled={paths.length < 2} op={() => ({ op: "media_join", paths })} preview={<FileOrder />}>
      <Hint>{paths.length < 2 ? "Add at least one more clip with the plus at the top." : "Drag to change the order. Clips of different sizes are fitted to the first one."}</Hint>
    </Pane>
  );
}
