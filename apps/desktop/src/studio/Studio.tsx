import { getCurrentWindow } from "@tauri-apps/api/window";
import { ChevronLeft, ChevronRight, Plus } from "lucide-react";
import { useEffect, useRef, useState, type ComponentType } from "react";
import { pickFiles } from "../lib/actions";
import { inspect, invoke, runOp, toast, useEvent, useFileDrop, type Done, type Info, type Kind, type Op } from "../lib/ipc";
import { TOOLS } from "../lib/tools";
import { TitleBar } from "../lib/ui";
import { errText, sound, useSettings } from "../lib/util";
import { Collage, ImageAdjust, ImageBackground, ImageCompress, ImageCrop, ImageCutout, ImageDraw, ImageRedact } from "./images";
import { Ctx, type StudioApi } from "./kit";
import { MediaCompress, MediaCrop, MediaFrames, MediaGif, MediaJoin, MediaSpeed, MediaSplit, MediaTrim } from "./media";
import { PdfCompress, PdfCrop, PdfLock, PdfMerge, PdfOrganize, PdfRedact, PdfSign, PdfSplit } from "./pdfs";

const media = { compress: MediaCompress, trim: MediaTrim, speed: MediaSpeed, split: MediaSplit, join: MediaJoin };
const PANES: Partial<Record<Kind, Record<string, ComponentType>>> = {
  image: { compress: ImageCompress, crop: ImageCrop, draw: ImageDraw, cutout: ImageCutout, background: ImageBackground, adjust: ImageAdjust, redact: ImageRedact, collage: Collage },
  pdf: { compress: PdfCompress, crop: PdfCrop, sign: PdfSign, organize: PdfOrganize, merge: PdfMerge, split: PdfSplit, redact: PdfRedact, lock: PdfLock, unlock: () => <PdfLock open /> },
  video: { ...media, crop: MediaCrop, gif: MediaGif, frames: MediaFrames },
  audio: media,
};
/** Tools that use every file at once. The rest go through the files one by one. */
const TOGETHER = ["merge", "join", "collage", "compress", "adjust"];
/** Tools where more files can be added */
const GROWS = ["merge", "join", "collage"];
const WIDE = ["draw", "sign"];

type Job = { tool: string; paths: string[] };

/** A small panel for one tool. It opens for a file, does its job, and goes away. */
export default function ToolPanel() {
  useSettings();
  const [job, setJob] = useState<(Job & { info: Info; n: number }) | null>(null);
  const [files, setFiles] = useState<string[]>([]);
  const [at, setAt] = useState(0);
  const [round, setRound] = useState(0);
  const [busy, setBusy] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const cancel = useRef<(() => void) | undefined>(undefined);
  const latest = useRef(0);

  const open = async (j: Job | null) => {
    if (!j?.paths.length) return;
    const n = ++latest.current;
    // A job from the panel before this one is still running: stop it, its panel is gone.
    cancel.current?.();
    try {
      const info = await inspect(j.paths);
      if (n !== latest.current) return;
      if (!PANES[info.kind]?.[j.tool]) throw new Error("This tool can't open that file.");
      setFiles(j.paths);
      setAt(0);
      setError(null);
      setBusy(null);
      setJob({ ...j, info, n });
    } catch (e) {
      close();
      void toast({ error: errText(e) });
    }
  };
  const close = () => {
    cancel.current?.();
    void getCurrentWindow().hide();
    // Lets go of the preview, so the file isn't kept open.
    setJob(null);
  };
  useEffect(() => void invoke<Job | null>("tool_job").then(open), []);
  useEvent<Job>("tool-load", open);
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && !e.defaultPrevented && !(e.target as Element).closest?.("input, textarea") && live.current();
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);
  const live = useRef(close);
  live.current = close;

  const add = async (more: string[]) => {
    if (!job || !more.length || !GROWS.includes(job.tool)) return;
    const paths = [...new Set([...files, ...more])];
    const info = await inspect(paths);
    if (info.kind !== job.info.kind) return setError("Add files of the same kind.");
    setError(null);
    setFiles(paths);
    setJob({ ...job, info, paths });
  };
  useFileDrop((p) => void add(p));

  if (!job) return null;
  const { tool, info } = job;
  const together = TOGETHER.includes(tool);
  const Tool = PANES[info.kind]![tool];

  const run = async (op: Op | (() => Promise<Done>)) => {
    const n = latest.current;
    setError(null);
    setBusy(0);
    try {
      let work: Promise<Done>;
      if (typeof op === "function") work = op();
      else {
        const j = runOp(op, (v) => n === latest.current && setBusy(v));
        cancel.current = j.cancel;
        work = j.done;
      }
      const d = await work;
      cancel.current = undefined;
      if (!d.outputs.length && d.failed.length) throw new Error(d.failed[0][1]);
      void toast({ done: d });
      if (n !== latest.current) return;
      if (!together && at < files.length - 1) setAt(at + 1);
      else close();
    } catch (e) {
      cancel.current = undefined;
      if (n !== latest.current || /cancel/i.test(errText(e))) return;
      setError(errText(e));
      void sound("error");
    } finally {
      if (n === latest.current) setBusy(null);
    }
  };
  const api: StudioApi = {
    paths: together ? files : [files[at] ?? files[0]],
    setPaths: setFiles,
    info,
    wide: WIDE.includes(tool),
    busy,
    error,
    cancel: cancel.current,
    reset: () => (setFiles(job.paths), setError(null), setRound(round + 1)),
    run: (op) => void run(op),
  };
  const title = TOOLS.find((t) => t.id === tool && t.kinds.includes(info.kind))?.label;

  return (
    <Ctx.Provider value={api}>
      <div className="flex h-full flex-col">
        <TitleBar
          title={title}
          onClose={close}
          left={
            GROWS.includes(tool) ? (
              <button className="btn plain icon" aria-label="Add files" title="Add files" disabled={busy !== null} onClick={() => pickFiles(info.kind).then(add)}>
                <Plus size={18} />
              </button>
            ) : (
              !together &&
              files.length > 1 && (
                <span className="flex items-center text-[12.5px] text-mute tabular-nums">
                  <button className="btn plain icon !w-6" aria-label="Previous file" disabled={!at || busy !== null} onClick={() => setAt(at - 1)}>
                    <ChevronLeft size={16} />
                  </button>
                  {at + 1} of {files.length}
                  <button className="btn plain icon !w-6" aria-label="Next file" disabled={at >= files.length - 1 || busy !== null} onClick={() => setAt(at + 1)}>
                    <ChevronRight size={16} />
                  </button>
                </span>
              )
            )
          }
        />
        <Tool key={`${job.n} ${tool} ${round} ${together ? "" : at}`} />
      </div>
    </Ctx.Provider>
  );
}
