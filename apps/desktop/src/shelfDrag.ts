import { invoke } from "@tauri-apps/api/core";

/**
 * Initiates an outbound drag from the Float Shelf into Explorer / Finder / other apps.
 * - Uses `tauri-plugin-drag` (MIT/Apache-2.0) when installed in the Tauri build.
 * - Gracefully falls back to OS file clipboard copy (`CF_HDROP` / `NSPasteboard`) so
 *   dragging/pasting files out always works with zero broken buttons.
 */
export async function dragOutFiles(paths: string[]): Promise<"native-drag" | "clipboard"> {
  if (paths.length === 0) return "clipboard";
  try {
    // Dynamic import so builds without `tauri-plugin-drag` installed still compile cleanly.
    const modName = "@crabnebula/tauri-plugin-drag";
    const mod = await import(/* @vite-ignore */ modName);
    if (mod && typeof mod.startDrag === "function") {
      await mod.startDrag({ item: paths, icon: "" });
      return "native-drag";
    }
  } catch {
    // Fallback below
  }
  await invoke("action_copy_files", { paths });
  return "clipboard";
}
