import { RotateCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { pageUrl, type Area, type Op } from "../lib/ipc";
import { Choice, Labelled } from "../lib/ui";
import { baseName, fmtSize } from "../lib/util";
import { Thumb } from "../lib/Thumb";
import { RedactBoxes } from "./Boxes";
import { DrawSheet, DrawTools, render, useDraw, useSheet, type Item } from "./Draw";
import { CropPane } from "./images";
import { Hint, PageNav, Pane, Stage, usePage, usePageCount, useStudio } from "./kit";
import { runOp } from "../lib/ipc";
import { Sort } from "./Sort";

/** One page that only renders when it scrolls into view, so long documents open at once. */
function PageThumb({ path, page, turn = 0 }: { path: string; page: number; turn?: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const [url, setUrl] = useState("");
  useEffect(() => {
    let live = true;
    let made = "";
    const o = new IntersectionObserver(
      ([e]) => {
        if (!e.isIntersecting) return;
        o.disconnect();
        pageUrl(path, page, 260).then(
          (u) => {
            made = u;
            live ? setUrl(u) : URL.revokeObjectURL(u);
          },
          () => {},
        );
      },
      { rootMargin: "300px" },
    );
    o.observe(ref.current!);
    return () => {
      live = false;
      o.disconnect();
      if (made) URL.revokeObjectURL(made);
    };
  }, [path, page]);
  return (
    <div ref={ref} className="grid aspect-[3/4] place-items-center overflow-hidden rounded-lg bg-soft">
      {url && <img src={url} alt="" className="max-h-full max-w-full transition-transform" style={{ transform: `rotate(${turn}deg) scale(${turn % 180 ? 0.75 : 1})` }} />}
    </div>
  );
}

export function PdfOrganize() {
  const path = useStudio().paths[0];
  const count = usePageCount(path);
  const [pages, setPages] = useState<[number, number][]>([]);
  useEffect(() => setPages(Array.from({ length: count.value ?? 0 }, (_, i) => [i, 0])), [count.value, path]);
  const same = pages.length === count.value && pages.every(([p, r], i) => p === i && !r);
  const all = () => setPages(pages.map(([p, r]) => [p, (r + 90) % 360]));
  return (
    <Pane
      action="Save PDF"
      disabled={!pages.length || same}
      op={() => ({ op: "pdf_organize", path, pages })}
      preview={
        count.error ? (
          <Stage error={count.error} />
        ) : (
          <div className="h-full overflow-y-auto p-1">
            <Sort items={pages} id={([p]) => String(p)} onChange={setPages} name={([p]) => `Page ${p + 1}`} min={1}>
              {([p, r], i) => (
                <div>
                  <PageThumb path={path} page={p} turn={r} />
                  <div className="flex items-center justify-between pt-1 pl-1 text-[13px]">
                    {p + 1}
                    <button className="btn plain icon !size-7" aria-label={`Turn page ${p + 1}`} title="Turn" onClick={() => setPages(pages.map((x, j) => (j === i ? [x[0], (x[1] + 90) % 360] : x)))}>
                      <RotateCw size={14} />
                    </button>
                  </div>
                </div>
              )}
            </Sort>
          </div>
        )
      }
    >
      <Hint>Drag pages to reorder them. Point at a page to remove or turn it.</Hint>
      <Hint>
        {pages.length} of {count.value ?? 0} pages kept
      </Hint>
      <div className="grid grid-cols-2 gap-1.5">
        <button className="btn sm" onClick={all}>
          Turn all
        </button>
        <button className="btn sm" onClick={() => setPages([...pages].reverse())}>
          Reverse
        </button>
      </div>
    </Pane>
  );
}

export function PdfSplit() {
  const path = useStudio().paths[0];
  const count = usePageCount(path);
  const [how, setHow] = useState("each");
  const [ranges, setRanges] = useState("");
  return (
    <Pane
      action="Split PDF"
      disabled={(how === "ranges" && !ranges.trim()) || !count.value}
      op={() => ({ op: "pdf_split", path, ranges: how === "each" ? "" : ranges })}
      preview={
        count.error ? (
          <Stage error={count.error} />
        ) : (
          <div className="grid h-full grid-cols-[repeat(auto-fill,minmax(120px,1fr))] content-start gap-3 overflow-y-auto p-1">
            {Array.from({ length: count.value ?? 0 }, (_, i) => (
              <div key={i}>
                <PageThumb path={path} page={i} />
                <div className="pt-1 text-center text-[13px]">{i + 1}</div>
              </div>
            ))}
          </div>
        )
      }
    >
      <Choice label="How to split" value={how} onChange={setHow} options={[["each", "Every page"], ["ranges", "By range"]]} />
      {how === "ranges" ? (
        <Labelled label="Pages">
          <input className="field" aria-label="Page ranges" placeholder="1-3, 4, 5-8" value={ranges} onChange={(e) => setRanges(e.target.value)} />
          <p className="mt-1.5 text-[13px] text-mute">Each part between commas becomes its own PDF.</p>
        </Labelled>
      ) : (
        <Hint>Makes {count.value ?? 0} PDFs with one page each.</Hint>
      )}
    </Pane>
  );
}

/** Reorderable list of whole files, for merging and joining. */
export function FileOrder({ min = 2 }: { min?: number }) {
  const { paths, setPaths } = useStudio();
  return (
    <div className="h-full overflow-y-auto p-1">
      <Sort items={paths} id={(p) => p} onChange={setPaths} name={(p) => baseName(p)} columns="1fr" min={Math.min(min, 1)}>
        {(p, i) => (
          <div className="card flex items-center gap-3 p-2.5 pr-10">
            <span className="w-6 text-center text-[13px] text-mute">{i + 1}</span>
            <Thumb path={p} className="size-11" />
            <span className="min-w-0 flex-1 truncate">{baseName(p)}</span>
          </div>
        )}
      </Sort>
    </div>
  );
}

export function PdfMerge() {
  const { paths } = useStudio();
  return (
    <Pane action={`Merge ${paths.length} PDFs`} disabled={paths.length < 2} op={() => ({ op: "pdf_merge", paths })} preview={<FileOrder />}>
      <Hint>{paths.length < 2 ? "Add at least one more PDF with the plus at the top." : "Drag to change the order. The first file comes first."}</Hint>
    </Pane>
  );
}

export function PdfCompress() {
  const { paths, info } = useStudio();
  const [level, setLevel] = useState("medium");
  const page = usePage(paths[0], 0);
  return (
    <Pane action={paths.length > 1 ? `Compress ${paths.length} PDFs` : "Compress"} op={() => ({ op: "pdf_compress", paths, level })} preview={<Stage src={page.value} error={page.error} />}>
      <Hint>Now {fmtSize(info.bytes)}</Hint>
      <Choice label="How much" value={level} onChange={setLevel} options={[["small", "Smallest"], ["medium", "Balanced"], ["sharp", "Sharpest"]]} />
      <Hint>Shrinks the pictures inside. Text stays sharp.</Hint>
    </Pane>
  );
}

export function PdfCrop() {
  const path = useStudio().paths[0];
  const count = usePageCount(path);
  const [page, setPage] = useState(0);
  const [all, setAll] = useState(true);
  useEffect(() => setPage(0), [path]);
  const { value, error } = usePage(path, page);
  return (
    <CropPane kind="PDF" src={value} error={error ?? count.error} op={(area) => ({ op: "pdf_crop", path, area, only: all ? [] : [page] })}>
      <PageNav page={page} count={count.value ?? 1} onPage={setPage} />
      <label className="flex items-center gap-2 text-[13px]">
        <input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} /> Crop every page the same way
      </label>
      <Hint>Cropped parts are hidden, not deleted. Use Redact for private content.</Hint>
    </CropPane>
  );
}

export function PdfLock({ open = false }: { open?: boolean }) {
  const path = useStudio().paths[0];
  const [a, setA] = useState("");
  const [b, setB] = useState("");
  const page = usePage(path, 0);
  const differ = !open && b !== "" && a !== b;
  return (
    <Pane
      action={open ? "Remove password" : "Lock PDF"}
      disabled={!a || (!open && a !== b)}
      op={() => ({ op: open ? "pdf_unlock" : "pdf_lock", path, password: a })}
      preview={open && page.error ? <div className="grid h-full place-items-center text-center text-mute">This PDF is locked. Enter its password to save an open copy.</div> : <Stage src={page.value} error={page.error} />}
    >
      <Labelled label="Password">
        <input type="password" className="field" aria-label="Password" value={a} onChange={(e) => setA(e.target.value)} />
      </Labelled>
      {!open && (
        <Labelled label="Same password again">
          <input type="password" className="field" aria-label="Same password again" value={b} onChange={(e) => setB(e.target.value)} />
          {differ && <p className="mt-1.5 text-[13px] text-bad">The passwords don't match.</p>}
        </Labelled>
      )}
      <Hint>{open ? "You need to know the password. The original file stays as it is." : "Saves a locked copy (AES-256). Keep the password safe: without it nobody can open the file, not even you."}</Hint>
    </Pane>
  );
}

export function PdfRedact() {
  const path = useStudio().paths[0];
  const count = usePageCount(path);
  const [page, setPage] = useState(0);
  const [areas, setAreas] = useState<Area[]>([]);
  useEffect(() => (setAreas([]), setPage(0)), [path]);
  const { value, error } = usePage(path, page);
  return (
    <Pane
      action="Hide for good"
      disabled={!areas.length}
      op={() => ({ op: "pdf_redact", path, areas })}
      preview={
        <Stage src={value} error={error ?? count.error}>
          {() => <RedactBoxes value={areas.filter((a) => a.page === page)} onChange={(v) => setAreas([...areas.filter((a) => a.page !== page), ...v.map((a) => ({ ...a, page }))])} />}
        </Stage>
      }
    >
      <PageNav page={page} count={count.value ?? 1} onPage={setPage} />
      <Hint>Drag over anything private. {areas.length ? `${areas.length} hidden so far.` : ""}</Hint>
      <Hint>Pages with hidden parts are saved as pictures, so nothing can be copied out from underneath.</Hint>
    </Pane>
  );
}

const blobUrl = (b: Blob) =>
  new Promise<string>((ok) => {
    const r = new FileReader();
    r.onload = () => ok(r.result as string);
    r.readAsDataURL(b);
  });

/** Sign, fill in and draw. Every page keeps its own sheet; each one becomes a clear layer on that page. */
export function PdfSign() {
  const path = useStudio().paths[0];
  const count = usePageCount(path);
  const [page, setPage] = useState(0);
  const [saved, setSaved] = useState<Record<number, { items: Item[]; w: number; h: number }>>({});
  const [dim, setDim] = useState<[number, number]>([1, 1]);
  // Until the page shows, its size is unknown and a signature would land in the wrong size.
  const [ready, setReady] = useState(false);
  const sheet = useSheet();
  const d = useDraw("sign");
  const { value, error } = usePage(path, page, 1400);
  useEffect(() => (setSaved({}), setPage(0), setReady(false), sheet.reset([])), [path]);

  const pages = { ...saved, [page]: { items: sheet.items, w: dim[0], h: dim[1] } };
  const go = (p: number) => {
    if (p === page) return;
    setSaved(pages);
    setReady(false);
    if (pages[p]) setDim([pages[p].w, pages[p].h]);
    sheet.reset(pages[p]?.items ?? []);
    d.setSel(null);
    setPage(p);
  };
  const used = Object.entries(pages).filter(([, p]) => p.items.length);
  const save = async () => {
    const stamps = [];
    for (const [p, s] of used) stamps.push({ page: +p, x: 0, y: 0, w: 1, h: 1, png: await blobUrl(await render(s.items, s.w, s.h, undefined, 1.5)) });
    const op: Op = { op: "pdf_stamp", path, stamps };
    return runOp(op).done;
  };
  return (
    <Pane
      action="Save PDF"
      disabled={!used.length}
      op={() => save}
      preview={
        <Stage src={value} error={error ?? count.error}>
          {(w, h) => (
            <>
              <SetSize w={w} h={h} on={(s) => (setDim(s), setReady(true))} />
              <DrawSheet w={w} h={h} sheet={sheet} d={d} />
            </>
          )}
        </Stage>
      }
    >
      <PageNav page={page} count={count.value ?? 1} onPage={go} />
      <div inert={!ready} className={`space-y-3.5 ${ready ? "" : "opacity-50"}`}>
        <DrawTools d={d} sheet={sheet} w={dim[0]} h={dim[1]} />
      </div>
    </Pane>
  );
}

function SetSize({ w, h, on }: { w: number; h: number; on: (s: [number, number]) => void }) {
  useEffect(() => on([w, h]), [w, h]);
  return null;
}
