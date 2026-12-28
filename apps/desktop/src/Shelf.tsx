import { dragOutFiles } from "./shelfDrag";
import { useEffect, useState } from "react";
import { ipcInvoke as invoke, ipcListen as listen } from "./ipc";
import { ChevronDown, ChevronUp, File as FileIcon, Image as ImageIcon, X } from "lucide-react";

const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
const isImg = (p: string) => /\.(png|jpe?g|webp|gif|bmp|tiff?)$/i.test(p);

/** Clean metallic SVG paperclip matching the reference Float Shelf interaction. */
function PaperclipMark({ className = "" }: { className?: string }) {
  return (
    <svg viewBox="0 0 36 52" className={className} fill="none" aria-hidden="true">
      <path
        d="M11 16V37C11 41.97 15.03 46 20 46C24.97 46 29 41.97 29 37V12C29 7.58 25.42 4 21 4C16.58 4 13 7.58 13 12V34C13 36.21 14.79 38 17 38C19.21 38 21 36.21 21 34V16"
        stroke="#737370"
        strokeWidth="2.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M11 16V37C11 41.97 15.03 46 20 46C24.97 46 29 41.97 29 37V12C29 7.58 25.42 4 21 4C16.58 4 13 7.58 13 12V34"
        stroke="#d4d4d0"
        strokeWidth="1.2"
        strokeLinecap="round"
        transform="translate(-0.7, -0.4)"
      />
    </svg>
  );
}

export default function Shelf() {
  const [items, setItems] = useState<string[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [expanded, setExpanded] = useState(false);
  const [dragOver, setDragOver] = useState(false);

  useEffect(() => {
    invoke<string[]>("shelf_get")
      .then((list) => {
        setItems(list);
        if (list.length > 0) setExpanded(true);
      })
      .catch(() => {});

    let offEvent: (() => void) | undefined;
    let offDrop: (() => void) | undefined;
    let cancelled = false;

    listen<string[]>("shelf-update", (ev) => {
      setItems(ev.payload);
      if (ev.payload.length > 0) setExpanded(true);
    }).then((u) => {
      if (cancelled) u();
      else offEvent = u;
    });

    if ("__TAURI_INTERNALS__" in window) {
      import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
        getCurrentWebview()
          .onDragDropEvent(async (e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") setDragOver(true);
        else if (p.type === "leave") setDragOver(false);
        else if (p.type === "drop") {
          setDragOver(false);
          if (p.paths?.length) {
            const next = await invoke<string[]>("shelf_add", { paths: p.paths });
            setItems(next);
            setExpanded(true);
          }
        }
      })
          .then((u) => {
            if (cancelled) u();
            else offDrop = u;
          })
      );
    }

    return () => {
      cancelled = true;
      offEvent?.();
      offDrop?.();
    };
  }, []);

  // Load real thumbnails offline for image files on the shelf
  useEffect(() => {
    for (const p of items) {
      if (isImg(p) && !thumbs[p]) {
        invoke<string>("read_image_data_url", { path: p })
          .then((url) => setThumbs((prev) => ({ ...prev, [p]: url })))
          .catch(() => {});
      }
    }
  }, [items, thumbs]);

  const removeOne = async (p: string) => {
    setItems(await invoke<string[]>("shelf_remove", { path: p }));
  };
  const clearAll = async () => {
    await invoke("shelf_clear");
    setItems([]);
  };

  const topItems = items.slice(0, 3);

  return (
    <div className="flex h-screen w-screen flex-col items-center justify-start p-2 select-none">
      {/* Compact paperclip-stack pill OR expanded narrow vertical strip — solid crisp white, zero bleed-through */}
      <div
        data-tauri-drag-region
        onMouseDown={(e) => {
          if ((e.target as HTMLElement).closest("button, [draggable='true']")) return;
          if (e.button === 0 && "__TAURI_INTERNALS__" in window) {
            void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().startDragging());
          }
        }}
        className="relative flex w-[108px] cursor-grab flex-col items-center overflow-hidden rounded-[28px] border bg-[#ffffff] text-[#171717] active:cursor-grabbing"
        style={{
          borderColor: dragOver ? "#2563eb" : "#dededb",
          borderWidth: dragOver ? 2 : 1,
          boxShadow: "0 14px 30px -12px rgba(0,0,0,0.26), 0 2px 6px rgba(0,0,0,0.08)",
          maxHeight: expanded ? "calc(100vh - 16px)" : "122px",
          transition: "max-height 190ms cubic-bezier(0.22, 1, 0.36, 1), border-color 140ms ease",
        }}
      >
        {/* Top drag handle (grab to move floating shelf anywhere) */}
        <div
          data-tauri-drag-region
          className="mt-2 mb-0.5 flex h-2 w-full shrink-0 cursor-grab items-center justify-center active:cursor-grabbing"
          title="Drag to move"
        >
          <span className="h-1 w-7 rounded-full bg-[#e4e4e2]" />
        </div>

        {/* Top-left close button */}
        <button
          onClick={() => void clearAll()}
          className="absolute left-2.5 top-2.5 z-10 flex h-6 w-6 items-center justify-center rounded-full bg-[#171717] text-white transition-transform hover:scale-105"
          aria-label="Close and clear shelf"
        >
          <X className="h-3.5 w-3.5" />
        </button>

        {/* Paperclip + stacked thumbnail deck (click to toggle expand/collapse) */}
        <button
          onClick={() => setExpanded((v) => !v)}
          className="relative mt-4 flex h-[64px] w-[72px] shrink-0 items-center justify-center focus:outline-none"
          title={expanded ? "Collapse shelf" : "Expand shelf"}
        >
          {topItems.length === 0 ? (
            <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-dashed border-[#c9c9c4] bg-[#f7f7f5]">
              <FileIcon className="h-5 w-5 text-[#9a9a95]" />
            </div>
          ) : (
            topItems.map((p, idx) => {
              const rev = topItems.length - 1 - idx;
              const rot = rev === 0 ? 0 : rev === 1 ? -8 : 7;
              const ty = rev * -2;
              return (
                <div
                  key={p}
                  className="absolute flex h-12 w-12 items-center justify-center overflow-hidden rounded-xl border border-[#e4e4e2] bg-[#f7f7f5] shadow-sm"
                  style={{
                    transform: `translateY(${ty}px) rotate(${rot}deg)`,
                    zIndex: 10 - rev,
                    transition: "transform 180ms cubic-bezier(0.22, 1, 0.36, 1)",
                  }}
                >
                  {thumbs[p] ? (
                    <img src={thumbs[p]} alt="" className="h-full w-full object-cover" draggable={false} />
                  ) : isImg(p) ? (
                    <ImageIcon className="h-5 w-5 text-[#6b6b68]" />
                  ) : (
                    <FileIcon className="h-5 w-5 text-[#2563eb]" />
                  )}
                </div>
              );
            })
          )}
          <PaperclipMark className="pointer-events-none absolute -right-1 -top-2 z-20 h-9 w-7 rotate-12 drop-shadow-sm" />
        </button>

        {/* Collapse / Drag-all count handle */}
        <button
          draggable={items.length > 0}
          onDragStart={(e) => {
            e.preventDefault();
            if (items.length > 0) void dragOutFiles(items);
          }}
          onClick={() => setExpanded((v) => !v)}
          className={`mt-1 flex w-full shrink-0 items-center justify-center gap-1 rounded-b-[20px] px-2 py-2.5 text-[11px] font-semibold text-[#52524e] outline-none transition-colors hover:bg-[#fafaf9] hover:text-[#171717] focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[#2563eb]/40 ${expanded ? "border-b border-[#ecece9] rounded-b-none" : ""}`}
          title={items.length > 0 ? "Click to toggle or drag to copy all" : "Drop files here"}
        >
          {expanded ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
          <span>{items.length} {items.length === 1 ? "item" : "items"}</span>
        </button>

        {/* Drag-over badge */}
        {dragOver && (
          <div className="w-full shrink-0 bg-[#eff6ff] py-1.5 text-center text-[10px] font-semibold text-[#2563eb]">
            Drop to add
          </div>
        )}

        {/* Expanded vertical thumbnail list */}
        {expanded && (
          <div className="flex w-full min-h-0 flex-1 flex-col items-center gap-2.5 overflow-y-auto px-2 py-3">
            {items.length === 0 ? (
              <p className="px-1 text-center text-[10px] leading-snug text-[#6b6b68]">
                Drop files here
              </p>
            ) : (
              items.map((p) => (
                <div
                  key={p}
                  draggable
                  onDragStart={(e) => {
                    e.preventDefault();
                    void dragOutFiles([p]);
                  }}
                  className="group relative flex w-full cursor-grab flex-col items-center gap-1"
                  title={p}
                >
                  <button
                    onClick={() => void removeOne(p)}
                    className="absolute -top-1 right-1 z-10 hidden h-4 w-4 items-center justify-center rounded-full bg-[#171717] text-white group-hover:flex"
                    aria-label={`Remove ${baseName(p)}`}
                  >
                    <X className="h-2.5 w-2.5" />
                  </button>
                  <div className="flex h-12 w-12 items-center justify-center overflow-hidden rounded-xl border border-[#e4e4e2] bg-[#f7f7f5] transition-transform duration-150 group-hover:scale-105">
                    {thumbs[p] ? (
                      <img src={thumbs[p]} alt="" className="h-full w-full object-cover" draggable={false} />
                    ) : isImg(p) ? (
                      <ImageIcon className="h-5 w-5 text-[#6b6b68]" />
                    ) : (
                      <FileIcon className="h-5 w-5 text-[#2563eb]" />
                    )}
                  </div>
                  <span className="w-full truncate px-1 text-center text-[10px] font-medium text-[#3f3f3c]">
                    {baseName(p)}
                  </span>
                </div>
              ))
            )}
          </div>
        )}
      </div>
    </div>
  );
}
