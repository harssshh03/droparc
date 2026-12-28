import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { imageUrl, invoke, pageUrl, type Done, type Info, type Op } from "../lib/ipc";
import { Bar } from "../lib/ui";
import { errText } from "../lib/util";

export type StudioApi = {
  paths: string[];
  setPaths: (p: string[]) => void;
  info: Info;
  /** Options beside the preview instead of under it */
  wide: boolean;
  /** 0 to 1 while a job runs */
  busy: number | null;
  error: string | null;
  cancel?: () => void;
  reset: () => void;
  /** Runs a tool, shows its progress, and closes the panel when it worked */
  run: (op: Op | (() => Promise<Done>)) => void;
};

export const Ctx = createContext<StudioApi>(null!);
export const useStudio = () => useContext(Ctx);

/** One tool: a preview, its few options, and Reset and Apply at the bottom. */
export function Pane({ preview, children, action, op, disabled }: { preview: ReactNode; children?: ReactNode; action: string; op: () => Op | (() => Promise<Done>); disabled?: boolean }) {
  const { run, busy, error, cancel, reset, wide } = useStudio();
  const working = busy !== null;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className={`flex min-h-0 flex-1 ${wide ? "" : "flex-col"}`}>
        <section className={`relative min-h-0 min-w-0 flex-1 ${wide ? "pb-1 pl-4" : "px-4"} ${working ? "pointer-events-none opacity-60" : ""}`}>{preview}</section>
        <div className={`shrink-0 space-y-3.5 overflow-y-auto p-4 ${wide ? "w-[256px] !pt-0" : "max-h-[62%]"} ${working ? "pointer-events-none opacity-60" : ""}`}>{children}</div>
      </div>
      {error && (
        <p role="alert" className="mx-4 mb-1 line-clamp-3 text-[13px] text-bad select-text">
          {error}
        </p>
      )}
      <footer className="flex h-15 shrink-0 items-center gap-3 border-t border-line px-4">
        {working ? (
          <>
            <Bar value={busy} />
            {cancel && (
              <button className="btn" onClick={cancel}>
                Cancel
              </button>
            )}
          </>
        ) : (
          <>
            <button className="btn plain -ml-2.5" onClick={reset}>
              Reset
            </button>
            <button className="btn main ml-auto min-w-28" disabled={disabled} onClick={() => run(op())}>
              {action}
            </button>
          </>
        )}
      </footer>
    </div>
  );
}

export const Hint = ({ children }: { children: ReactNode }) => <p className="text-[13px] text-mute">{children}</p>;

/** Loads something for the current file. Late answers for a previous file are ignored. */
export function useLoaded<T>(load: () => Promise<T>, deps: unknown[], drop?: (v: T) => void) {
  const [state, setState] = useState<{ value?: T; error?: string }>({});
  useEffect(() => {
    let live = true;
    let got: T | undefined;
    setState({});
    load().then(
      (value) => {
        if (!live) return drop?.(value);
        got = value;
        setState({ value });
      },
      (e) => live && setState({ error: errText(e) }),
    );
    return () => {
      live = false;
      if (got !== undefined) drop?.(got);
    };
  }, deps);
  return state;
}

export const useImage = (path: string, max = 2000) => useLoaded(() => imageUrl(path, max || undefined), [path, max]);
export const usePage = (path: string, page: number, width = 1200) => useLoaded(() => pageUrl(path, page, width), [path, page, width], URL.revokeObjectURL);
export const usePageCount = (path: string) => useLoaded(() => invoke<number>("pdf_pages", { path }), [path]);

/**
 * A picture scaled to fit, with an overlay that covers it exactly.
 * `children` gets the picture's own size in pixels.
 */
export function Stage({ src, error, children, checks }: { src?: string; error?: string; children?: (w: number, h: number) => ReactNode; checks?: boolean }) {
  const [size, setSize] = useState<[number, number] | null>(null);
  const [box, setBox] = useState<HTMLDivElement | null>(null);
  const [room, setRoom] = useState([0, 0]);
  useEffect(() => setSize(null), [src]);
  useEffect(() => {
    if (!box) return;
    const o = new ResizeObserver(([e]) => setRoom([e.contentRect.width, e.contentRect.height]));
    o.observe(box);
    return () => o.disconnect();
  }, [box]);
  if (error) return <div className="grid h-full place-items-center px-10 text-center text-mute">{error}</div>;
  const k = size ? Math.min(room[0] / size[0], room[1] / size[1], 3) : 0;
  return (
    <div ref={setBox} className="grid size-full place-items-center overflow-hidden">
      <div className={`relative ${checks ? "checks" : ""}`} style={size ? { width: size[0] * k, height: size[1] * k } : { opacity: 0 }}>
        {src && <img src={src} alt="" draggable={false} onLoad={(e) => setSize([e.currentTarget.naturalWidth, e.currentTarget.naturalHeight])} className={size ? "block size-full" : "max-w-full"} />}
        {size && children?.(...size)}
      </div>
    </div>
  );
}

/** Follows the pointer until it is released, giving movement as a fraction of `el`. */
export function follow(e: React.PointerEvent, el: Element, onMove: (dx: number, dy: number, ev: PointerEvent) => void, onEnd?: () => void) {
  e.preventDefault();
  e.stopPropagation();
  const r = el.getBoundingClientRect();
  const [x, y] = [e.clientX, e.clientY];
  const move = (m: PointerEvent) => onMove((m.clientX - x) / r.width, (m.clientY - y) / r.height, m);
  const end = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", end);
    removeEventListener("pointercancel", end);
    onEnd?.();
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", end);
  addEventListener("pointercancel", end);
}

export function PageNav({ page, count, onPage }: { page: number; count: number; onPage: (p: number) => void }) {
  return (
    <div className="flex items-center justify-between">
      <button className="btn sm" disabled={page <= 0} onClick={() => onPage(page - 1)}>
        Previous
      </button>
      <span className="text-[13px] tabular-nums">
        Page {page + 1} of {count}
      </span>
      <button className="btn sm" disabled={page >= count - 1} onClick={() => onPage(page + 1)}>
        Next
      </button>
    </div>
  );
}
