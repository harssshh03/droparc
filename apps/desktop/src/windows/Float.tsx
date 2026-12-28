import { Channel } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, FolderInput, Paperclip, Share2, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { fileAction } from "../lib/actions";
import { invoke, toast, useEvent, useFileDrop } from "../lib/ipc";
import { Thumb } from "../lib/Thumb";
import { baseName, errText, useSettings } from "../lib/util";

/** Files held by a paperclip, floating above everything until they are dragged to where they belong. */
export default function Float() {
  useSettings();
  const [files, setFiles] = useState<string[]>([]);
  const [near, setNear] = useState(false);
  const [list, setList] = useState(false);
  const [over, setOver] = useState(false);
  // Files dragged out pass over this window first. That must not count as adding them.
  const dragging = useRef(false);
  const back = useRef(false);

  useEffect(() => void invoke<string[]>("float_get").then(setFiles), []);
  useEvent<string[]>("float-update", setFiles);
  useFileDrop(
    (paths) => (dragging.current ? void (back.current = true) : void invoke("float_add", { paths })),
    (o) => setOver(o && !dragging.current),
  );
  useEffect(() => {
    if (!files.length) {
      setList(false);
      setNear(false);
      void getCurrentWindow().hide();
    }
  }, [files.length]);

  const rows = Math.min(files.length, 6);
  const [width, height] = list ? [236, 160 + rows * 48 + 62] : [112, near ? 158 : 118];
  useEffect(() => void (files.length && invoke("float_size", { width, height }).catch(() => {})), [width, height, files.length > 0]);

  const drag = async (item: string[]) => {
    dragging.current = true;
    back.current = false;
    let result = "";
    const onEvent = new Channel<{ result: string }>();
    onEvent.onmessage = (m) => (result = m.result);
    try {
      const image = await invoke<string>("preview_image", { path: item[0], max: 96 }).catch(() => "");
      await invoke("plugin:drag|start_drag", { item, image: image || BLANK, options: { mode: "copy" }, onEvent });
      // The answer and the call can arrive in either order.
      await new Promise((r) => setTimeout(r, 60));
      if (result === "Dropped" && !back.current) for (const path of item) await invoke("float_remove", { path });
    } catch (e) {
      void toast({ error: errText(e) });
    } finally {
      dragging.current = false;
    }
  };
  const act = async (id: string) => {
    try {
      const r = await fileAction(id, files);
      if (r) void toast(typeof r === "string" ? { text: r } : { done: r });
      void invoke("float_get");
    } catch (e) {
      void toast({ error: errText(e) });
    }
  };

  if (!files.length) return null;
  const top = files.slice(-3);
  return (
    <div className="relative size-full" onMouseEnter={() => setNear(true)} onMouseLeave={() => !dragging.current && setNear(false)}>
      <div className="relative h-[118px] w-[112px] cursor-grab" title={files.length === 1 ? baseName(files[0]) : `${files.length} files. Drag them where you need them`} onPointerDown={(e) => e.button === 0 && !(e.target as Element).closest("[data-tauri-drag-region]") && startOnMove(e, () => void drag(files))}>
        {top.map((p, i) => (
          <span key={p} className={`pop absolute top-[22px] left-[16px] rounded-xl bg-white p-1 shadow-[0_4px_12px_rgb(24_24_27/0.28)] ${over ? "ring-2 ring-acc" : ""}`} style={{ rotate: `${(i - top.length + 1) * -7}deg` }}>
            <Thumb path={p} className="size-[72px]" />
          </span>
        ))}
        <span data-tauri-drag-region title="Move" className="absolute top-1 left-[40px] grid h-9 w-8 cursor-move place-items-center">
          <Paperclip size={30} strokeWidth={2.2} className="pointer-events-none rotate-[135deg] text-[#8d8790] drop-shadow-[0_1px_0_rgb(255_255_255/0.9)]" />
        </span>
      </div>
      {(near || list) && (
        <div className="pop absolute top-[120px] left-0 flex w-full justify-center">
          <div className="flex h-8 items-center rounded-full border border-line bg-white/95 pr-1 pl-3 shadow-[0_2px_8px_rgb(24_24_27/0.18)]">
            <button className="text-[12.5px] font-semibold whitespace-nowrap" aria-expanded={list} onClick={() => setList(!list)}>
              {files.length === 1 ? "1 item" : `${files.length} items`}
            </button>
            <button className="btn plain icon ml-0.5 !size-6 rounded-full" aria-label="Let go of all files. They stay in their folder" title="Let go of all" onClick={() => invoke("float_remove", { path: null })}>
              <X size={13} />
            </button>
          </div>
        </div>
      )}
      {list && (
        <div className="float pop absolute inset-x-1.5 top-[158px] bottom-1.5 flex flex-col overflow-hidden p-1.5">
          <ul className="min-h-0 flex-1 overflow-y-auto">
            {files.map((p) => (
              <li key={p} className="group flex h-12 cursor-grab items-center gap-2 rounded-[10px] px-1.5 hover:bg-soft" title={p} onPointerDown={(e) => e.button === 0 && !(e.target as Element).closest("button") && startOnMove(e, () => void drag([p]))} onDoubleClick={() => invoke("reveal", { path: p })}>
                <Thumb path={p} className="size-9" />
                <span className="min-w-0 flex-1 truncate text-[13px]">{baseName(p)}</span>
                <button className="btn plain icon !size-6" aria-label={`Let go of ${baseName(p)}`} onClick={() => invoke("float_remove", { path: p })}>
                  <X size={13} />
                </button>
              </li>
            ))}
          </ul>
          <div className="flex justify-around border-t border-line pt-1">
            {ACTIONS.map(([id, label, Icon]) => (
              <button key={id} className="btn plain icon" title={label} aria-label={label} onClick={() => act(id)}>
                <Icon size={16} />
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

const ACTIONS = [
  ["copy", "Copy all", Copy],
  ["move", "Move all to a folder", FolderInput],
  ["share", "Share all", Share2],
] as const;
const BLANK = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/** Starts a drag once the pointer has moved a little, so plain clicks still work. */
function startOnMove(e: React.PointerEvent, go: () => void) {
  const [x, y] = [e.clientX, e.clientY];
  const move = (m: PointerEvent) => {
    if (Math.hypot(m.clientX - x, m.clientY - y) < 5) return;
    end();
    go();
  };
  const end = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", end);
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", end);
}
