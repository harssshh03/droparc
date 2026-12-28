import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef } from "react";

export { invoke, listen };

export type Kind = "image" | "video" | "audio" | "pdf" | "doc" | "sheet" | "slides" | "subtitle" | "archive" | "file";
export type Info = { kind: Kind; targets: string[]; lossy: string[]; bytes: number; count: number; missing: string | null };
export type Done = { undo: number; outputs: string[]; text: string | null; before: number; after: number; failed: [string, string][] };
export type WheelKey = "shift" | "ctrl" | "alt";
export type Settings = {
  convert_key: WheelKey;
  tools_key: WheelKey;
  files_key: WheelKey;
  panel_shortcut: string;
  sticker_shortcut: string;
  output_folder: string | null;
  quality: number;
  pdf_dpi: number;
  sound: boolean;
  clipboard_history: boolean;
  welcomed: boolean;
};
export type HistoryItem = { input: string; action: string; output: string; timestamp: number };
export type Helper = { id: string; name: string; installed: boolean; unlocks: string };
export type Area = { page?: number; x: number; y: number; w: number; h: number };
export type Op = { op: string; [k: string]: unknown };
export type StickerItem = { id: string; art: string; color: string | null; x: number; y: number; size: number; angle: number };

let jobs = 1;

/** Runs a tool. `cancel()` stops it and removes anything half done. */
export function runOp(op: Op, onProgress?: (v: number) => void) {
  // Windows share the backend, so the number has to be unique across them.
  const job = (Math.floor(Math.random() * 1e6) * 1000 + jobs++) % 4e9;
  const ch = new Channel<number>();
  ch.onmessage = (v) => onProgress?.(v);
  const done = invoke<Done>("run_op", { job, op, onProgress: ch }).then(async (d) => {
    // Text that was read goes straight to the clipboard.
    if (d.text) await invoke("copy_text", { text: d.text });
    return d;
  });
  return { done, cancel: () => void invoke("cancel_op", { job }) };
}

export const undo = (id: number) => invoke<void>("undo_op", { id });
export const inspect = (paths: string[]) => invoke<Info>("inspect", { paths });

/** Panel sizes. Tools that need room to draw are wide, the rest stay small. */
const SIZES: Record<string, [number, number]> = {
  draw: [940, 660],
  sign: [940, 700],
  organize: [700, 640],
  crop: [520, 660],
  redact: [520, 660],
  background: [460, 720],
  adjust: [460, 720],
  trim: [600, 600],
  gif: [600, 640],
  split: [600, 620],
  frames: [600, 620],
  speed: [520, 580],
  lock: [380, 560],
  unlock: [380, 500],
  merge: [420, 520],
  join: [420, 520],
};
export const openTool = (tool: string, paths: string[]) => {
  const [width, height] = SIZES[tool] ?? [440, 600];
  return invoke<void>("open_tool", { tool, paths, width, height });
};
/** Shows a finished job, or a short message, in the note at the bottom of the screen. */
export const toast = (t: Toast) => emitTo("wheel", "toast", t);
export type Toast = { text?: string; done?: Done; error?: string };
export const fileUrl = (path: string) => convertFileSrc(path);

/** URL of a picture the web view can draw, whatever the format. */
export const imageUrl = async (path: string, max?: number) => fileUrl(await invoke<string>("preview_image", { path, max }));

/** URL of one PDF page. Revoke it when done. */
export const pageUrl = async (path: string, page: number, width: number) =>
  URL.createObjectURL(new Blob([await invoke<ArrayBuffer>("pdf_page", { path, page, width })], { type: "image/jpeg" }));

/** Turns a pending "unlisten" into an effect cleanup that also works if it unmounts first. */
export function cleanup(p: Promise<UnlistenFn>) {
  let off: UnlistenFn | undefined;
  let gone = false;
  void p.then((u) => (gone ? u() : (off = u)));
  return () => {
    gone = true;
    off?.();
  };
}

/** Listens to an app event for as long as the component lives. */
export function useEvent<T>(name: string, fn: (payload: T) => void) {
  const ref = useRef(fn);
  ref.current = fn;
  useEffect(() => cleanup(listen<T>(name, (e) => ref.current(e.payload))), [name]);
}

/** Files dragged in from Windows. */
export function useFileDrop(onDrop: (paths: string[]) => void, onOver?: (over: boolean) => void) {
  const ref = useRef({ onDrop, onOver });
  ref.current = { onDrop, onOver };
  useEffect(
    () =>
      cleanup(
        getCurrentWebview().onDragDropEvent(({ payload: p }) => {
          if (p.type === "enter") ref.current.onOver?.(true);
          else if (p.type === "leave") ref.current.onOver?.(false);
          else if (p.type === "drop") {
            ref.current.onOver?.(false);
            if (p.paths.length) ref.current.onDrop(p.paths);
          }
        }),
      ),
    [],
  );
}
