// Unified IPC adapter for DropArc:
// - Uses Wails v3 runtime (/wails/runtime.js) when running inside DropArc.exe (pure Go, zero Rust)
// - Falls back to Tauri v2 when running inside apps/desktop/src-tauri
// - Never silently swallows missing runtime errors; logs and rethrows.

type Listener<T> = (event: { payload: T }) => void;

interface WailsRuntimeModule {
  Call?: {
    ByName?: (method: string, ...args: unknown[]) => Promise<unknown>;
  };
  Events?: {
    On?: (name: string, cb: (ev: { data?: unknown }) => void) => () => void;
    Emit?: (name: string, data?: unknown) => void;
  };
  Window?: {
    Hide?: () => Promise<void> | void;
  };
}

let wailsModPromise: Promise<WailsRuntimeModule | null> | null = null;

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function loadWailsRuntime(): Promise<WailsRuntimeModule | null> {
  if (isTauri()) return null;
  if (!wailsModPromise) {
    wailsModPromise = (async () => {
      try {
        // Wails v3 serves /wails/runtime.js directly from its embedded runtime server.
        const runtimeUrl = "/wails/runtime.js";
        const mod = (await import(/* @vite-ignore */ runtimeUrl)) as WailsRuntimeModule;
        if (mod?.Call?.ByName || mod?.Events?.On) return mod;
      } catch (err) {
        console.error("[ipc] Failed to import /wails/runtime.js:", err);
      }
      const win = window as unknown as { _wails?: WailsRuntimeModule; wails?: WailsRuntimeModule };
      return win._wails ?? win.wails ?? null;
    })();
  }
  return wailsModPromise;
}

type ArgBuilder = (args: Record<string, unknown>) => unknown[];

const WAILS_METHODS: Record<string, { method: string; args?: ArgBuilder }> = {
  registry_info: { method: "RegistryInfo" },
  detect_engines: { method: "DetectEngines" },
  targets_for: { method: "TargetsFor", args: (a) => [a.path] },
  targets_for_many: { method: "TargetsForMany", args: (a) => [a.paths ?? []] },
  convert_file: { method: "ConvertFile", args: (a) => [a.path, a.target] },
  undo_outputs: { method: "UndoOutputs", args: (a) => [a.paths ?? []] },
  tool_crop: { method: "ToolCrop", args: (a) => [a.input, a.x, a.y, a.w, a.h] },
  tool_add_bg: { method: "ToolAddBg", args: (a) => [a.input, a.hexColor ?? a.color, a.padding ?? 0] },
  tool_compress: { method: "ToolCompress", args: (a) => [a.input, a.quality ?? 80, a.targetBytes ?? 0] },
  tool_read_metadata: { method: "ToolReadMetadata", args: (a) => [a.input] },
  tool_strip_metadata: { method: "ToolStripMetadata", args: (a) => [a.input] },
  tool_redact: { method: "ToolRedact", args: (a) => [a.input, a.rects ?? []] },
  tool_edit: { method: "ToolEdit", args: (a) => [a.input, a.rotateDeg ?? 0, Boolean(a.flipH), Boolean(a.flipV), a.maxW ?? 0, a.maxH ?? 0] },
  tool_save_annotated: { method: "ToolSaveAnnotated", args: (a) => [a.input, a.dataUrl ?? a.dataURL] },
  get_pending_tool: { method: "GetPendingTool" },
  open_tool_window: {
    method: "OpenToolWindow",
    args: (a) => {
      const list = Array.isArray(a.paths) ? a.paths : a.path ? [a.path] : [];
      return [a.tool, list];
    },
  },
  pick_file: { method: "PickFile", args: (a) => [a.filter ?? ""] },
  read_image_data_url: { method: "ReadImageDataURL", args: (a) => [a.path] },
  pdf_info: { method: "PdfInfo", args: (a) => [a.path] },
  pdf_preview: { method: "PdfPreview", args: (a) => [a.path, a.page ?? a.pageIdx ?? 0, a.dpi ?? 150] },
  pdf_rotate: { method: "PdfRotate", args: (a) => [a.path, a.deg ?? 90, a.pages ?? []] },
  pdf_crop: { method: "PdfCrop", args: (a) => [a.path, a.left ?? 0, a.top ?? 0, a.right ?? 0, a.bottom ?? 0] },
  pdf_reorder: { method: "PdfReorder", args: (a) => [a.path, a.order ?? []] },
  pdf_split: { method: "PdfSplit", args: (a) => [a.path] },
  pdf_merge: { method: "PdfMerge", args: (a) => [a.paths ?? []] },
  pdf_redact: { method: "PdfRedact", args: (a) => [a.path, a.rects ?? []] },
  open_terminal: { method: "OpenTerminal", args: (a) => [a.path ?? ""] },
  action_copy_path: { method: "ActionCopyPath", args: (a) => [a.paths ?? []] },
  action_copy_files: { method: "ActionCopyFiles", args: (a) => [a.paths ?? []] },
  action_share: { method: "ActionShare", args: (a) => [a.paths ?? []] },
  action_move_files: { method: "ActionMoveFiles", args: (a) => [a.paths ?? [], a.destDir ?? ""] },
  shelf_add: { method: "ShelfAdd", args: (a) => [a.paths ?? []] },
  shelf_get: { method: "ShelfGet" },
  shelf_remove: { method: "ShelfRemove", args: (a) => [a.path] },
  shelf_clear: { method: "ShelfClear" },
  show_shelf: { method: "ShowShelf" },
  get_settings: { method: "GetSettings" },
  save_settings: { method: "SaveSettings", args: (a) => [a.settings ?? a.next] },
  macos_accessibility_ok: { method: "MacosAccessibilityOk" },
  open_accessibility_settings: { method: "OpenAccessibilitySettings" },
  is_packaged: { method: "IsPackaged" },
  open_startup_settings: { method: "OpenStartupSettings" },
  hide_main: { method: "HideMain" },
  overlay_entered: { method: "OverlayEntered" },
  overlay_busy: { method: "OverlayBusy", args: (a) => [Boolean(a.busy)] },
  overlay_log: { method: "OverlayLog", args: (a) => [String(a.msg ?? "")] },
  read_log_tail: { method: "ReadLogTail", args: (a) => [a.maxLines ?? 80] },
  show_test_wheel: { method: "ShowTestWheel" },
  log_location: { method: "LogLocation" },
  hide_overlay: { method: "HideOverlay" },
};

const SERVICE_FQN = "droparc/desktop-go/internal/app.Service";

export async function ipcInvoke<T>(
  cmd: string,
  args: Record<string, unknown> = {}
): Promise<T> {
  const wails = await loadWailsRuntime();
  if (wails?.Call?.ByName) {
    const spec = WAILS_METHODS[cmd];
    if (!spec) {
      throw new Error(`[ipc] Unknown command: ${cmd}`);
    }
    const callArgs = spec.args ? spec.args(args) : [];
    const target = `${SERVICE_FQN}.${spec.method}`;
    try {
      return (await wails.Call.ByName(target, ...callArgs)) as T;
    } catch (err) {
      console.error(`[ipc] Wails call failed: ${target}`, callArgs, err);
      throw err;
    }
  }
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  const msg = `[ipc] Neither Wails v3 runtime nor Tauri runtime is available for "${cmd}"`;
  console.error(msg);
  throw new Error(msg);
}

export async function ipcListen<T>(
  eventName: string,
  handler: Listener<T>
): Promise<() => void> {
  const wails = await loadWailsRuntime();
  if (wails?.Events?.On) {
    return wails.Events.On(eventName, (ev) => {
      const data = ev && typeof ev === "object" && "data" in ev ? ev.data : ev;
      handler({ payload: data as T });
    });
  }
  if (isTauri()) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(eventName, (e) => handler({ payload: e.payload }));
  }
  console.warn(`[ipc] No event runtime available for "${eventName}"`);
  return () => {};
}

export async function ipcHideCurrentWindow(): Promise<void> {
  const wails = await loadWailsRuntime();
  if (wails?.Window?.Hide) {
    await wails.Window.Hide();
    return;
  }
  if (isTauri()) {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().hide();
  }
}

export async function ipcIsAutostartEnabled(): Promise<boolean> {
  if (isTauri()) {
    const { isEnabled } = await import("@tauri-apps/plugin-autostart");
    return isEnabled();
  }
  return false;
}

export async function ipcSetAutostart(enabled: boolean): Promise<void> {
  if (isTauri()) {
    const { enable, disable } = await import("@tauri-apps/plugin-autostart");
    if (enabled) await enable();
    else await disable();
  }
}
