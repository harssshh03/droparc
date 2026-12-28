import { open } from "@tauri-apps/plugin-dialog";
import { invoke, runOp, type Done } from "./ipc";

/** Runs a file action. Gives a short message, a result when files were made or moved, or null when cancelled. */
export async function fileAction(id: string, paths: string[]): Promise<string | Done | null> {
  switch (id) {
    case "float":
      await invoke("float_add", { paths });
      return null;
    case "share":
      await invoke("share_files", { paths });
      return null;
    case "copy":
      await invoke("copy_files", { paths });
      return paths.length > 1 ? "Files copied" : "File copied";
    case "path":
      await invoke("copy_text", { text: paths.join("\r\n") });
      return "Path copied";
    case "terminal":
      await invoke("open_terminal", { path: paths[0] });
      return null;
    case "zip":
    case "duplicate":
      return runOp({ op: id, paths }).done;
    case "move":
    case "copyto": {
      const dir = await open({ directory: true, title: id === "move" ? "Move to" : "Copy to" });
      return dir ? runOp({ op: id === "move" ? "move_to" : "copy_to", paths, dir }).done : null;
    }
    default:
      throw new Error(`Unknown action: ${id}`);
  }
}

const FILTERS: Record<string, string[]> = {
  image: ["png", "jpg", "jpeg", "webp", "heic", "heif", "avif", "svg", "bmp", "tif", "tiff", "gif", "ico"],
  pdf: ["pdf"],
  video: ["mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv"],
  audio: ["m4a", "mp3", "wav", "aif", "aiff", "flac", "ogg", "opus", "aac", "wma"],
};

export async function pickFiles(kind?: string): Promise<string[]> {
  const extensions = kind ? FILTERS[kind] : undefined;
  return (await open({ multiple: true, title: "Choose files", filters: extensions ? [{ name: kind!, extensions }] : [] })) ?? [];
}

export const pickFolder = () => open({ directory: true, title: "Choose a folder" });
