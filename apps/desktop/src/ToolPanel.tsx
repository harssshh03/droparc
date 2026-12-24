import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

type MetaEntry = { key: string; value: string };
type CompressResult = { path: string; before_bytes: number; after_bytes: number; saved_percent: number };
type Rect = { x: number; y: number; w: number; h: number };
type AnnTool = "pen" | "highlighter" | "box" | "arrow" | "text";
type AnnStroke = {
  kind: AnnTool;
  color: string;
  pts: { x: number; y: number }[];
  text?: string;
};

const PRESET_SWATCHES = [
  { label: "Light", a: "#F4F4F2", b: "#F4F4F2" },
  { label: "White", a: "#FFFFFF", b: "#FFFFFF" },
  { label: "Cream", a: "#FFF6EE", b: "#FFF6EE" },
  { label: "Coral", a: "#F4573F", b: "#F4573F" },
  { label: "Plum", a: "#2A1438", b: "#2A1438" },
  { label: "Charcoal", a: "#171717", b: "#171717" },
];

const ANN_COLORS = ["#F4573F", "#171717", "#D97706", "#059669", "#525252", "#FFFFFF"];

function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace("#", "");
  if (h.length !== 6) return [244, 87, 63];
  return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
}

export default function ToolPanel({ initialTool, initialPath }: { initialTool: string; initialPath: string }) {
  const [tool, setTool] = useState(initialTool);
  const [path, setPath] = useState(initialPath);
  const [imgUrl, setImgUrl] = useState("");
  const [nat, setNat] = useState({ w: 800, h: 600 });
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [err, setErr] = useState("");

  // Crop state (normalized 0..1 for crisp responsive handles)
  const [crop, setCrop] = useState<Rect>({ x: 0.1, y: 0.1, w: 0.8, h: 0.8 });
  const [cropPreset, setCropPreset] = useState("Free");
  const cropDrag = useRef<{ handle: string; sx: number; sy: number; orig: Rect } | null>(null);
  const previewBox = useRef<HTMLDivElement | null>(null);

  // Add BG state
  const [bgA, setBgA] = useState("#F4F4F2");
  const [bgB, setBgB] = useState("#F4F4F2");
  const [bgCustomPath, setBgCustomPath] = useState<string | null>(null);
  const [bgCustomPreview, setBgCustomPreview] = useState<string | null>(null);
  const [padding, setPadding] = useState(64);
  const [radius, setRadius] = useState(20);
  const [shadow, setShadow] = useState(28);
  const [ratio, setRatio] = useState("auto");

  // Compress state
  const [quality, setQuality] = useState(80);
  const [targetKb, setTargetKb] = useState("");
  const [compressRes, setCompressRes] = useState<CompressResult | null>(null);

  // Metadata state
  const [meta, setMeta] = useState<MetaEntry[]>([]);
  const [selectedMeta, setSelectedMeta] = useState<string[]>([]);

  // Redact state (normalized 0..1 rects)
  const [redactMode, setRedactMode] = useState<"solid" | "pixelate" | "blur">("solid");
  const [redactRects, setRedactRects] = useState<Rect[]>([]);
  const [redactDraft, setRedactDraft] = useState<Rect | null>(null);
  const redactStart = useRef<{ x: number; y: number } | null>(null);

  // Annotate state
  const annCanvas = useRef<HTMLCanvasElement | null>(null);
  const [annTool, setAnnTool] = useState<AnnTool>("pen");
  const [annColor, setAnnColor] = useState("#F4573F");
  const [strokes, setStrokes] = useState<AnnStroke[]>([]);
  const [redoStack, setRedoStack] = useState<AnnStroke[]>([]);
  const activeStroke = useRef<AnnStroke | null>(null);

  // Edit state
  const [rotateDeg, setRotateDeg] = useState(0);
  const [flipH, setFlipH] = useState(false);
  const [flipV, setFlipV] = useState(false);
  const [resizeW, setResizeW] = useState("");
  const [resizeH, setResizeH] = useState("");
  const [brightness, setBrightness] = useState(0);
  const [contrast, setContrast] = useState(0);
  const [saturation, setSaturation] = useState(0);

  // PDF Tools state
  const [pdfPages, setPdfPages] = useState(0);
  const [pdfPageIdx, setPdfPageIdx] = useState(0);
  const [pdfOrder, setPdfOrder] = useState<number[]>([]);
  const [pdfRatio, setPdfRatio] = useState("A4");
  const [pdfApplyAll, setPdfApplyAll] = useState(true);

  useEffect(() => {
    invoke<[string, string] | null>("get_pending_tool").then((res) => {
      if (res) {
        setTool(res[0]);
        setPath(res[1]);
        setStatus("");
        setErr("");
      }
    }).catch(() => {});
    let off: (() => void) | undefined;
    listen<{ tool: string; path: string }>("tool-load", (ev) => {
      setTool(ev.payload.tool);
      setPath(ev.payload.path);
      setStatus("");
      setErr("");
    }).then((u) => (off = u));
    return () => off?.();
  }, []);

  useEffect(() => {
    if (!path) return;
    if (tool === "pdf") {
      invoke<number>("pdf_info", { path })
        .then((n) => {
          setPdfPages(n);
          setPdfOrder(Array.from({ length: n }, (_, i) => i));
          setPdfPageIdx(0);
        })
        .catch((e) => setErr(String(e)));
      invoke<string>("pdf_preview", { path, pageIdx: 0 }).then(setImgUrl).catch(() => {});
      return;
    }
    invoke<string>("read_image_data_url", { path })
      .then((url) => {
        setImgUrl(url);
        const im = new Image();
        im.onload = () => setNat({ w: im.naturalWidth, h: im.naturalHeight });
        im.src = url;
      })
      .catch(() => setImgUrl(""));
    if (tool === "metadata") {
      invoke<MetaEntry[]>("tool_read_metadata", { input: path }).then(setMeta).catch((e) => setErr(String(e)));
    }
  }, [tool, path]);

  useEffect(() => {
    if (tool === "pdf" && path && pdfPages > 0) {
      invoke<string>("pdf_preview", { path, pageIdx: pdfPageIdx }).then(setImgUrl).catch(() => {});
    }
  }, [tool, path, pdfPageIdx, pdfPages]);

  // Redraw annotation canvas
  useEffect(() => {
    if (tool !== "annotate" || !annCanvas.current || !imgUrl) return;
    const canvas = annCanvas.current;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const im = new Image();
    im.onload = () => {
      canvas.width = im.naturalWidth;
      canvas.height = im.naturalHeight;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(im, 0, 0);
      const drawStroke = (st: AnnStroke) => {
        ctx.save();
        ctx.strokeStyle = st.color;
        ctx.fillStyle = st.color;
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        if (st.kind === "highlighter") {
          ctx.globalAlpha = 0.35;
          ctx.lineWidth = Math.max(18, canvas.width * 0.025);
        } else {
          ctx.lineWidth = Math.max(4, canvas.width * 0.006);
        }
        if (st.kind === "pen" || st.kind === "highlighter") {
          if (st.pts.length > 0) {
            ctx.beginPath();
            ctx.moveTo(st.pts[0].x, st.pts[0].y);
            for (const p of st.pts.slice(1)) ctx.lineTo(p.x, p.y);
            ctx.stroke();
          }
        } else if (st.kind === "box" && st.pts.length >= 2) {
          const a = st.pts[0];
          const b = st.pts[st.pts.length - 1];
          ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);
        } else if (st.kind === "arrow" && st.pts.length >= 2) {
          const a = st.pts[0];
          const b = st.pts[st.pts.length - 1];
          const angle = Math.atan2(b.y - a.y, b.x - a.x);
          const head = Math.max(18, canvas.width * 0.025);
          ctx.beginPath();
          ctx.moveTo(a.x, a.y);
          ctx.lineTo(b.x, b.y);
          ctx.stroke();
          ctx.beginPath();
          ctx.moveTo(b.x, b.y);
          ctx.lineTo(b.x - head * Math.cos(angle - 0.45), b.y - head * Math.sin(angle - 0.45));
          ctx.moveTo(b.x, b.y);
          ctx.lineTo(b.x - head * Math.cos(angle + 0.45), b.y - head * Math.sin(angle + 0.45));
          ctx.stroke();
        } else if (st.kind === "text" && st.text && st.pts[0]) {
          ctx.font = `700 ${Math.max(24, canvas.width * 0.036)}px system-ui, sans-serif`;
          ctx.fillText(st.text, st.pts[0].x, st.pts[0].y);
        }
        ctx.restore();
      };
      for (const s of strokes) drawStroke(s);
      if (activeStroke.current) drawStroke(activeStroke.current);
    };
    im.src = imgUrl;
  }, [tool, imgUrl, strokes]);

  const applyCropPreset = (p: string) => {
    setCropPreset(p);
    const ratios: Record<string, number> = { "1:1": 1, "16:9": 16 / 9, "9:16": 9 / 16, "4:3": 4 / 3, "3:4": 3 / 4 };
    if (!ratios[p]) return;
    const targetNat = ratios[p];
    const imgRatio = nat.w / Math.max(1, nat.h);
    const normRatio = targetNat / imgRatio;
    let w = crop.w;
    let h = w / normRatio;
    if (h > 1) { h = 0.9; w = h * normRatio; }
    if (w > 1) { w = 0.9; h = w / normRatio; }
    setCrop({ x: Math.max(0, (1 - w) / 2), y: Math.max(0, (1 - h) / 2), w, h });
  };

  const onCropPointerMove = (e: React.PointerEvent) => {
    if (!cropDrag.current || !previewBox.current) return;
    const rect = previewBox.current.getBoundingClientRect();
    const dx = (e.clientX - cropDrag.current.sx) / rect.width;
    const dy = (e.clientY - cropDrag.current.sy) / rect.height;
    const { handle, orig } = cropDrag.current;
    let { x, y, w, h } = orig;
    if (handle.includes("e")) w = Math.max(0.05, Math.min(1 - x, orig.w + dx));
    if (handle.includes("s")) h = Math.max(0.05, Math.min(1 - y, orig.h + dy));
    if (handle.includes("w")) {
      const nx = Math.max(0, Math.min(orig.x + orig.w - 0.05, orig.x + dx));
      w = orig.x + orig.w - nx;
      x = nx;
    }
    if (handle.includes("n")) {
      const ny = Math.max(0, Math.min(orig.y + orig.h - 0.05, orig.y + dy));
      h = orig.y + orig.h - ny;
      y = ny;
    }
    if (handle === "move") {
      x = Math.max(0, Math.min(1 - w, orig.x + dx));
      y = Math.max(0, Math.min(1 - h, orig.y + dy));
    }
    setCrop({ x, y, w, h });
  };

  const reset = () => {
    setStatus(""); setErr(""); setCompressRes(null);
    setCrop({ x: 0.1, y: 0.1, w: 0.8, h: 0.8 }); setCropPreset("Free");
    setBgA("#F4F4F2"); setBgB("#F4F4F2"); setBgCustomPath(null); setBgCustomPreview(null);
    setPadding(64); setRadius(20); setShadow(28); setRatio("auto");
    setQuality(80); setTargetKb(""); setSelectedMeta([]);
    setRedactMode("solid"); setRedactRects([]); setRedactDraft(null);
    setStrokes([]); setRedoStack([]);
    setRotateDeg(0); setFlipH(false); setFlipV(false); setResizeW(""); setResizeH("");
    setBrightness(0); setContrast(0); setSaturation(0);
  };

  const apply = async () => {
    setBusy(true); setErr(""); setStatus("");
    try {
      if (tool === "crop") {
        const out = await invoke<string>("tool_crop", {
          input: path,
          x: Math.round(crop.x * nat.w),
          y: Math.round(crop.y * nat.h),
          w: Math.max(1, Math.round(crop.w * nat.w)),
          h: Math.max(1, Math.round(crop.h * nat.h)),
        });
        setStatus(`Saved ${out.split(/[\\/]/).pop()}`);
      } else if (tool === "bg") {
        const out = await invoke<string>("tool_add_bg", {
          input: path,
          opts: { color_a: hexToRgb(bgA), color_b: hexToRgb(bgB), bg_image: bgCustomPath, padding, radius, shadow, ratio },
        });
        setStatus(`Saved ${out.split(/[\\/]/).pop()}`);
      } else if (tool === "compress") {
        const res = await invoke<CompressResult>("tool_compress", {
          input: path,
          quality,
          targetBytes: targetKb ? Math.round(Number(targetKb) * 1024) : null,
        });
        setCompressRes(res);
        setStatus(`Saved ${res.saved_percent}% smaller`);
      } else if (tool === "metadata") {
        const out = await invoke<string>("tool_strip_metadata", {
          input: path,
          keys: selectedMeta.length > 0 ? selectedMeta : null,
        });
        setStatus(`Cleaned → ${out.split(/[\\/]/).pop()}`);
      } else if (tool === "redact") {
        if (!redactRects.length) { setErr("Drag on the image to draw at least one redaction box."); setBusy(false); return; }
        const out = await invoke<string>("tool_redact", {
          input: path,
          rects: redactRects.map((r) => ({
            x: Math.round(r.x * nat.w),
            y: Math.round(r.y * nat.h),
            w: Math.max(1, Math.round(r.w * nat.w)),
            h: Math.max(1, Math.round(r.h * nat.h)),
            mode: redactMode,
          })),
        });
        setStatus(`Redacted (metadata wiped) → ${out.split(/[\\/]/).pop()}`);
      } else if (tool === "annotate" && annCanvas.current) {
        const blob = await new Promise<Blob | null>((res) => annCanvas.current!.toBlob(res, "image/png"));
        if (!blob) throw new Error("Failed to export annotated canvas");
        const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
        const out = await invoke<string>("tool_save_annotated", { input: path, pngBytes: bytes });
        setStatus(`Saved ${out.split(/[\\/]/).pop()}`);
      } else if (tool === "edit") {
        const out = await invoke<string>("tool_edit", {
          input: path,
          opts: {
            rotate_deg: rotateDeg, flip_h: flipH, flip_v: flipV,
            resize_w: resizeW ? Number(resizeW) : null,
            resize_h: resizeH ? Number(resizeH) : null,
            brightness, contrast, saturation,
          },
        });
        setStatus(`Saved ${out.split(/[\\/]/).pop()}`);
      } else if (tool === "pdf") {
        const out = await invoke<string>("pdf_crop", { path, ratio: pdfRatio, applyAll: pdfApplyAll, pageIdx: pdfPageIdx });
        setStatus(`Saved ${out.split(/[\\/]/).pop()}`);
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const title = tool === "bg" ? "Add BG" : tool === "pdf" ? "PDF Tools" : tool.charAt(0).toUpperCase() + tool.slice(1);

  return (
    <div className="flex h-screen flex-col p-4">
      <header className="mb-3 space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div className="min-w-0">
            <h1 className="text-base font-semibold">{title}</h1>
            <p className="truncate text-xs mute" title={path}>{path.split(/[\\/]/).pop() || "No file selected"}</p>
          </div>
          <button onClick={() => void getCurrentWindow().hide()} className="btn btn-secondary shrink-0 px-3 py-1.5 text-xs">Close</button>
        </div>
        {tool !== "pdf" && (
          <nav className="flex flex-wrap gap-1 rounded-lg border border-[var(--line)] bg-[var(--card)] p-1">
            {([
              ["crop", "Crop"],
              ["bg", "Add BG"],
              ["redact", "Redact"],
              ["annotate", "Annotate"],
              ["compress", "Compress"],
              ["metadata", "Metadata"],
              ["edit", "Edit"],
            ] as const).map(([id, label]) => (
              <button
                key={id}
                onClick={() => { setTool(id); setStatus(""); setErr(""); }}
                className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                  tool === id ? "bg-[#F4573F] text-white" : "text-[var(--mute)] hover:bg-[var(--surface-2)] hover:text-[var(--ink)]"
                }`}
              >
                {label}
              </button>
            ))}
          </nav>
        )}
      </header>

      <div className="card flex flex-1 flex-col gap-3 overflow-y-auto p-4 text-sm">
        {/* CROP with draggable corner & edge handles + dimmed outside area */}
        {tool === "crop" && imgUrl && (
          <div className="space-y-3">
            <div
              ref={previewBox}
              onPointerMove={onCropPointerMove}
              onPointerUp={() => (cropDrag.current = null)}
              className="relative mx-auto w-fit max-w-full overflow-hidden rounded-xl border border-[var(--line)] bg-[#f2f2f0]"
              style={{ touchAction: "none" }}
            >
              <img src={imgUrl} alt="Crop preview" className="block max-h-72 max-w-full object-contain select-none" draggable={false} />
              <div
                onPointerDown={(e) => { cropDrag.current = { handle: "move", sx: e.clientX, sy: e.clientY, orig: crop }; }}
                className="absolute cursor-move border-2 border-[#F4573F]"
                style={{
                  left: `${crop.x * 100}%`, top: `${crop.y * 100}%`,
                  width: `${crop.w * 100}%`, height: `${crop.h * 100}%`,
                  boxShadow: "0 0 0 9999px rgba(36, 25, 35, 0.52)",
                }}
              >
                {["nw", "n", "ne", "e", "se", "s", "sw", "w"].map((h) => {
                  const pos: Record<string, React.CSSProperties> = {
                    nw: { left: -6, top: -6, cursor: "nwse-resize" }, n: { left: "50%", top: -6, marginLeft: -6, cursor: "ns-resize" },
                    ne: { right: -6, top: -6, cursor: "nesw-resize" }, e: { right: -6, top: "50%", marginTop: -6, cursor: "ew-resize" },
                    se: { right: -6, bottom: -6, cursor: "nwse-resize" }, s: { left: "50%", bottom: -6, marginLeft: -6, cursor: "ns-resize" },
                    sw: { left: -6, bottom: -6, cursor: "nesw-resize" }, w: { left: -6, top: "50%", marginTop: -6, cursor: "ew-resize" },
                  };
                  return (
                    <span
                      key={h}
                      onPointerDown={(e) => { e.stopPropagation(); cropDrag.current = { handle: h, sx: e.clientX, sy: e.clientY, orig: crop }; }}
                      className="absolute h-3 w-3 rounded-full border border-white bg-[#F4573F]"
                      style={pos[h]}
                    />
                  );
                })}
              </div>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {["Free", "1:1", "16:9", "9:16", "4:3", "3:4"].map((p) => (
                <button key={p} onClick={() => applyCropPreset(p)} className={`btn py-1 text-xs ${cropPreset === p ? "btn-primary" : "btn-secondary"}`}>{p}</button>
              ))}
            </div>
            <div className="grid grid-cols-2 gap-3 text-xs">
              <label>Width (px)<input type="number" min={1} max={nat.w} value={Math.round(crop.w * nat.w)} onChange={(e) => setCrop({ ...crop, w: Math.max(0.05, Math.min(1 - crop.x, +e.target.value / nat.w)) })} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2.5 py-1.5" /></label>
              <label>Height (px)<input type="number" min={1} max={nat.h} value={Math.round(crop.h * nat.h)} onChange={(e) => setCrop({ ...crop, h: Math.max(0.05, Math.min(1 - crop.y, +e.target.value / nat.h)) })} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2.5 py-1.5" /></label>
            </div>
          </div>
        )}

        {/* ADD BG with live preview */}
        {tool === "bg" && (
          <div className="space-y-3">
            {imgUrl && (
              <div
                className="mx-auto flex max-h-60 items-center justify-center overflow-hidden rounded-2xl border border-[var(--line)]"
                style={{
                  padding: Math.round(padding * 0.25),
                  background: bgCustomPreview ? `url(${bgCustomPreview}) center/cover` : bgA === bgB ? bgA : `linear-gradient(135deg, ${bgA}, ${bgB})`,
                  aspectRatio: ratio === "auto" ? undefined : ratio.replace(":", "/"),
                }}
              >
                <img
                  src={imgUrl}
                  alt="Add BG preview"
                  className="max-h-44 object-contain"
                  style={{ borderRadius: radius * 0.4, boxShadow: `0 ${Math.round(shadow * 0.35)}px ${Math.round(shadow * 0.7)}px rgba(0,0,0,0.28)` }}
                />
              </div>
            )}
            <div className="flex flex-wrap items-center gap-2">
              {PRESET_SWATCHES.map((s) => (
                <button key={s.label} onClick={() => { setBgA(s.a); setBgB(s.b); setBgCustomPath(null); setBgCustomPreview(null); }} className="h-8 w-8 rounded-xl border border-white/80 shadow-sm" style={{ background: s.a }} title={s.label} />
              ))}
              <input type="color" value={bgA} onChange={(e) => { setBgA(e.target.value); setBgCustomPath(null); setBgCustomPreview(null); }} className="h-8 w-8 cursor-pointer rounded-lg border border-[var(--line)]" />
              <input type="color" value={bgB} onChange={(e) => { setBgB(e.target.value); setBgCustomPath(null); setBgCustomPreview(null); }} className="h-8 w-8 cursor-pointer rounded-lg border border-[var(--line)]" />
              <label className="btn btn-secondary cursor-pointer py-1 text-xs">
                Custom BG
                <input type="file" accept="image/*" className="hidden" onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) {
                    const fr = new FileReader();
                    fr.onload = () => setBgCustomPreview(String(fr.result));
                    fr.readAsDataURL(f);
                    setBgCustomPath((f as unknown as { path?: string }).path ?? null);
                  }
                }} />
              </label>
            </div>
            <label className="block text-xs">Padding: {padding} px<input type="range" min={0} max={240} value={padding} onChange={(e) => setPadding(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
            <label className="block text-xs">Corners: {radius} px<input type="range" min={0} max={96} value={radius} onChange={(e) => setRadius(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
            <label className="block text-xs">Shadow: {shadow} px<input type="range" min={0} max={80} value={shadow} onChange={(e) => setShadow(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
            <div className="flex gap-1.5">{["auto", "1:1", "16:9", "4:5"].map((r) => (<button key={r} onClick={() => setRatio(r)} className={`btn py-1 text-xs ${ratio === r ? "btn-primary" : "btn-secondary"}`}>{r === "auto" ? "Auto" : r}</button>))}</div>
          </div>
        )}

        {/* REDACT with direct drag-to-draw boxes */}
        {tool === "redact" && imgUrl && (
          <div className="space-y-3">
            <p className="rounded-xl bg-[var(--acc-soft)] p-2.5 text-xs">Solid box is recommended for sensitive text. Redaction permanently destroys pixels and strips all metadata & thumbnails.</p>
            <div
              className="relative mx-auto inline-block max-h-72 cursor-crosshair overflow-hidden rounded-xl border border-[var(--line)]"
              style={{ touchAction: "none" }}
              onPointerDown={(e) => {
                const r = e.currentTarget.getBoundingClientRect();
                redactStart.current = { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
              }}
              onPointerMove={(e) => {
                if (!redactStart.current) return;
                const r = e.currentTarget.getBoundingClientRect();
                const cx = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
                const cy = Math.max(0, Math.min(1, (e.clientY - r.top) / r.height));
                const sx = redactStart.current.x, sy = redactStart.current.y;
                setRedactDraft({ x: Math.min(sx, cx), y: Math.min(sy, cy), w: Math.abs(cx - sx), h: Math.abs(cy - sy) });
              }}
              onPointerUp={() => {
                if (redactDraft && redactDraft.w > 0.01 && redactDraft.h > 0.01) setRedactRects((prev) => [...prev, redactDraft]);
                redactStart.current = null; setRedactDraft(null);
              }}
            >
              <img src={imgUrl} alt="Redact preview" className="block max-h-72 max-w-full object-contain select-none" draggable={false} />
              {[...redactRects, ...(redactDraft ? [redactDraft] : [])].map((b, i) => (
                <div
                  key={i}
                  className="pointer-events-none absolute border border-white/60"
                  style={{
                    left: `${b.x * 100}%`, top: `${b.y * 100}%`, width: `${b.w * 100}%`, height: `${b.h * 100}%`,
                    background: redactMode === "solid" ? "#000" : redactMode === "blur" ? "rgba(0,0,0,0.28)" : "repeating-conic-gradient(#444 0% 25%, #888 0% 50%) 50% / 10px 10px",
                    backdropFilter: redactMode === "blur" ? "blur(8px)" : undefined,
                  }}
                />
              ))}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {(["solid", "pixelate", "blur"] as const).map((m) => (
                <button key={m} onClick={() => setRedactMode(m)} className={`btn py-1 text-xs capitalize ${redactMode === m ? "btn-primary" : "btn-secondary"}`}>{m === "solid" ? "Solid Box" : m}</button>
              ))}
              <button onClick={() => setRedactRects((r) => r.slice(0, -1))} className="btn btn-secondary py-1 text-xs">Undo box</button>
              <button onClick={() => setRedactRects([])} className="btn btn-secondary py-1 text-xs">Clear</button>
            </div>
          </div>
        )}

        {/* ANNOTATE live HTML5 canvas */}
        {tool === "annotate" && (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center gap-1.5">
              {(["pen", "highlighter", "box", "arrow", "text"] as AnnTool[]).map((t) => (
                <button key={t} onClick={() => setAnnTool(t)} className={`btn py-1 text-xs capitalize ${annTool === t ? "btn-primary" : "btn-secondary"}`}>{t}</button>
              ))}
              {ANN_COLORS.map((c) => (
                <button key={c} onClick={() => setAnnColor(c)} className="h-6 w-6 rounded-full border border-[var(--line-strong)]" style={{ background: c, outline: annColor === c ? "2px solid #2A1438" : undefined }} />
              ))}
              <button onClick={() => { if (!strokes.length) return; setRedoStack((r) => [...r, strokes[strokes.length - 1]]); setStrokes((s) => s.slice(0, -1)); }} className="btn btn-secondary py-1 text-xs">Undo</button>
              <button onClick={() => { if (!redoStack.length) return; const last = redoStack[redoStack.length - 1]; setRedoStack((r) => r.slice(0, -1)); setStrokes((s) => [...s, last]); }} className="btn btn-secondary py-1 text-xs">Redo</button>
            </div>
            <canvas
              ref={annCanvas}
              className="mx-auto max-h-72 max-w-full cursor-crosshair rounded-xl border border-[var(--line)]"
              style={{ touchAction: "none" }}
              onPointerDown={(e) => {
                if (!annCanvas.current) return;
                const r = annCanvas.current.getBoundingClientRect();
                const sx = annCanvas.current.width / r.width;
                const sy = annCanvas.current.height / r.height;
                const pt = { x: (e.clientX - r.left) * sx, y: (e.clientY - r.top) * sy };
                if (annTool === "text") {
                  const text = window.prompt("Text to add:");
                  if (text) { setStrokes((s) => [...s, { kind: "text", color: annColor, pts: [pt], text }]); setRedoStack([]); }
                  return;
                }
                activeStroke.current = { kind: annTool, color: annColor, pts: [pt] };
              }}
              onPointerMove={(e) => {
                if (!activeStroke.current || !annCanvas.current) return;
                const r = annCanvas.current.getBoundingClientRect();
                const pt = { x: (e.clientX - r.left) * (annCanvas.current.width / r.width), y: (e.clientY - r.top) * (annCanvas.current.height / r.height) };
                activeStroke.current.pts.push(pt);
                setStrokes((s) => [...s]);
              }}
              onPointerUp={() => {
                if (activeStroke.current) {
                  setStrokes((s) => [...s, activeStroke.current!]);
                  setRedoStack([]);
                  activeStroke.current = null;
                }
              }}
            />
          </div>
        )}

        {/* COMPRESS */}
        {tool === "compress" && (
          <div className="space-y-3">
            {imgUrl && <img src={imgUrl} alt="Compress preview" className="mx-auto max-h-48 rounded-xl border border-[var(--line)]" />}
            <label className="block text-xs">Quality: {quality}%<input type="range" min={15} max={95} value={quality} onChange={(e) => setQuality(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
            <label className="block text-xs">Target size (KB, optional)<input type="number" min={10} placeholder="e.g. 250" value={targetKb} onChange={(e) => setTargetKb(e.target.value)} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2.5 py-1.5 text-sm" /></label>
            {compressRes && <p className="rounded-xl bg-[var(--surface-2)] p-3 text-xs">{(compressRes.before_bytes / 1024).toFixed(1)} KB → {(compressRes.after_bytes / 1024).toFixed(1)} KB ({compressRes.saved_percent}% saved)</p>}
          </div>
        )}

        {/* METADATA */}
        {tool === "metadata" && (
          <div className="space-y-2">
            <p className="text-xs mute">Select fields to remove, or leave unchecked to remove all metadata.</p>
            {meta.map((m) => (
              <label key={m.key} className="flex items-start justify-between gap-2 rounded-xl border border-[var(--line)] bg-[var(--surface-2)] px-3 py-2 text-xs">
                <span className="flex items-center gap-2"><input type="checkbox" checked={selectedMeta.includes(m.key)} onChange={(e) => setSelectedMeta((prev) => e.target.checked ? [...prev, m.key] : prev.filter((x) => x !== m.key))} /><span className="font-medium">{m.key}</span></span>
                <span className="truncate mute">{m.value}</span>
              </label>
            ))}
          </div>
        )}

        {/* EDIT with live CSS transform/filter preview */}
        {tool === "edit" && (
          <div className="space-y-3">
            {imgUrl && (
              <div className="flex justify-center overflow-hidden rounded-xl border border-[var(--line)] bg-[var(--surface-2)] p-3">
                <img
                  src={imgUrl}
                  alt="Edit preview"
                  className="max-h-48 object-contain transition-transform"
                  style={{
                    transform: `rotate(${rotateDeg}deg) scaleX(${flipH ? -1 : 1}) scaleY(${flipV ? -1 : 1})`,
                    filter: `brightness(${100 + brightness}%) contrast(${100 + contrast}%) saturate(${100 + saturation}%)`,
                  }}
                />
              </div>
            )}
            <div className="flex flex-wrap gap-1.5">
              <button onClick={() => setRotateDeg((d) => (d + 270) % 360)} className="btn btn-secondary py-1 text-xs">Rotate -90°</button>
              <button onClick={() => setRotateDeg((d) => (d + 90) % 360)} className="btn btn-secondary py-1 text-xs">Rotate +90°</button>
              <button onClick={() => setFlipH((v) => !v)} className={`btn py-1 text-xs ${flipH ? "btn-primary" : "btn-secondary"}`}>Flip H</button>
              <button onClick={() => setFlipV((v) => !v)} className={`btn py-1 text-xs ${flipV ? "btn-primary" : "btn-secondary"}`}>Flip V</button>
            </div>
            <div className="grid grid-cols-2 gap-3 text-xs">
              <label>Resize W (px)<input type="number" min={1} placeholder="Auto" value={resizeW} onChange={(e) => setResizeW(e.target.value)} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2.5 py-1.5" /></label>
              <label>Resize H (px)<input type="number" min={1} placeholder="Auto" value={resizeH} onChange={(e) => setResizeH(e.target.value)} className="mt-1 w-full rounded-lg border border-[var(--line)] bg-[var(--surface-2)] px-2.5 py-1.5" /></label>
            </div>
            <label className="block text-xs">Brightness: {brightness}<input type="range" min={-100} max={100} value={brightness} onChange={(e) => setBrightness(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
            <label className="block text-xs">Contrast: {contrast}<input type="range" min={-100} max={100} value={contrast} onChange={(e) => setContrast(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
            <label className="block text-xs">Saturation: {saturation}<input type="range" min={-100} max={100} value={saturation} onChange={(e) => setSaturation(+e.target.value)} className="mt-1 w-full accent-[#F4573F]" /></label>
          </div>
        )}

        {/* PDF TOOLS */}
        {tool === "pdf" && (
          <div className="space-y-3 text-xs">
            <p className="rounded-xl bg-[var(--acc-soft)] p-2.5">Outputs a brand-new rasterized PDF (original untouched, zero hidden redacted text). Vector text-preserving editing requires adding <code>lopdf</code> (MIT).</p>
            {imgUrl && <img src={imgUrl} alt="PDF preview" className="mx-auto max-h-56 rounded-xl border border-[var(--line)] bg-white" />}
            <div className="flex items-center justify-between gap-2">
              <button disabled={pdfPageIdx <= 0} onClick={() => setPdfPageIdx((i) => Math.max(0, i - 1))} className="btn btn-secondary py-1 text-xs">Prev</button>
              <span className="font-semibold">Page {pdfPageIdx + 1} / {Math.max(1, pdfPages)}</span>
              <button disabled={pdfPageIdx >= pdfPages - 1} onClick={() => setPdfPageIdx((i) => Math.min(pdfPages - 1, i + 1))} className="btn btn-secondary py-1 text-xs">Next</button>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {["A4", "Letter", "1:1", "16:9", "4:3"].map((r) => (
                <button key={r} onClick={() => setPdfRatio(r)} className={`btn py-1 text-xs ${pdfRatio === r ? "btn-primary" : "btn-secondary"}`}>{r}</button>
              ))}
              <label className="ml-2 flex items-center gap-1.5"><input type="checkbox" checked={pdfApplyAll} onChange={(e) => setPdfApplyAll(e.target.checked)} />All pages</label>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button onClick={() => void invoke<string>("pdf_rotate", { path, degrees: 90, pageIndices: pdfApplyAll ? [] : [pdfPageIdx] }).then((o) => setStatus(`Saved ${o.split(/[\\/]/).pop()}`)).catch((e) => setErr(String(e)))} className="btn btn-secondary py-1 text-xs">Rotate 90°</button>
              <button onClick={() => void invoke<string[]>("pdf_split", { path }).then((v) => setStatus(`Split into ${v.length} PDFs`)).catch((e) => setErr(String(e)))} className="btn btn-secondary py-1 text-xs">Split All</button>
              <button onClick={() => {
                const next = pdfOrder.filter((i) => i !== pdfPageIdx);
                if (!next.length) { setErr("Cannot delete the last page"); return; }
                void invoke<string>("pdf_reorder", { path, order: next }).then((o) => setStatus(`Saved ${o.split(/[\\/]/).pop()}`)).catch((e) => setErr(String(e)));
              }} className="btn btn-secondary py-1 text-xs">Delete Page {pdfPageIdx + 1}</button>
            </div>
          </div>
        )}

        {status && <p className="rounded-xl bg-[var(--acc-soft)] px-3 py-2 text-xs font-semibold text-[#171717]">{status}</p>}
        {err && <p className="rounded-xl bg-red-50 px-3 py-2 text-xs font-semibold text-[var(--danger)]">{err}</p>}
      </div>

      <footer className="mt-3 flex items-center justify-between gap-2">
        <button onClick={reset} className="btn btn-secondary">Reset</button>
        <button onClick={() => void apply()} disabled={busy} className="btn btn-primary">
          {busy ? "Working…" : tool === "bg" ? "Save with Background" : tool === "pdf" ? `Crop PDF (${pdfRatio})` : "Apply"}
        </button>
      </footer>
    </div>
  );
}
