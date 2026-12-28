import { useCallback, useEffect, useState } from "react";
import { invoke, useEvent, type Settings } from "./ipc";

export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
export const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
export const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));
export const uid = () => Math.random().toString(36).slice(2, 10);

export function fmtSize(b: number) {
  if (b < 1024) return `${b} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = b / 1024;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v < 10 ? v.toFixed(1) : Math.round(v)} ${units[i]}`;
}

/** 83.4 -> "1:23.4" */
export function fmtTime(s: number) {
  const tenths = Math.round(Math.max(0, s) * 10);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
}

/** "1:23.4" or "83.4" -> 83.4 */
export function parseTime(t: string) {
  if (!t.trim()) return null;
  const n = t.trim().split(":").map(Number);
  return n.every((x) => Number.isFinite(x) && x >= 0) ? n.reduce((a, b) => a * 60 + b, 0) : null;
}

let sounds = false;
export async function sound(name: "open" | "select" | "ready" | "error") {
  if (!sounds) return;
  const { play } = await import("cuelume");
  play(name, { emphasis: "subtle" });
}

/** Shared settings, kept in step between windows. */
export function useSettings() {
  const [settings, set] = useState<Settings | null>(null);
  const apply = useCallback((s: Settings) => {
    set(s);
    sounds = s.sound;
  }, []);
  useEffect(() => void invoke<Settings>("get_settings").then(apply), [apply]);
  useEvent<Settings>("settings", apply);
  const save = async (patch: Partial<Settings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    apply(next);
    try {
      await invoke("save_settings", { settings: next });
    } catch (e) {
      apply(settings);
      throw e;
    }
  };
  return { settings, save };
}

export const keysOf = (s: string) => s.split("+").filter(Boolean);
export const keyName = (k: string) => ({ shift: "Shift", ctrl: "Ctrl", alt: "Alt" })[k] ?? k;
