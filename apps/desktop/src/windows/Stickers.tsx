import { Check, ImagePlus, RotateCw, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { pickFiles } from "../lib/actions";
import { imageUrl, invoke, useEvent, type StickerItem } from "../lib/ipc";
import { ART, stickerUrl } from "../lib/stickers";
import { StickerTray } from "../lib/StickerTray";
import { clamp, uid, useSettings } from "../lib/util";

/** The see-through layer that holds stickers on the screen. Clicks pass through unless it is being edited. */
export default function Stickers() {
  useSettings();
  const [list, setList] = useState<StickerItem[]>([]);
  const [edit, setEdit] = useState(false);
  const [sel, setSel] = useState<string | null>(null);
  const [color, setColor] = useState<string | null>(null);
  const loaded = useRef(false);
  const latest = useRef(list);
  latest.current = list;

  useEffect(() => {
    void invoke<StickerItem[]>("stickers_get").then((v) => {
      setList(v);
      loaded.current = true;
    });
    void invoke<boolean>("stickers_editing").then(setEdit);
  }, []);
  useEvent<boolean>("stickers-edit", (on) => {
    // Turned off by the shortcut: keep the last changes.
    if (!on && loaded.current) void invoke("stickers_save", { list: latest.current });
    // Turned on: pick up stickers added from the main window.
    if (on) void invoke<StickerItem[]>("stickers_get").then(setList);
    setEdit(on);
    setSel(null);
  });
  useEffect(() => {
    if (!edit || !loaded.current) return;
    const t = setTimeout(() => void invoke("stickers_save", { list }), 400);
    return () => clearTimeout(t);
  }, [list, edit]);

  const change = (id: string, patch: Partial<StickerItem>) => setList((l) => l.map((s) => (s.id === id ? { ...s, ...patch } : s)));
  const remove = (id: string) => (setList((l) => l.filter((s) => s.id !== id)), setSel(null));
  const add = (art: string) => {
    const s: StickerItem = { id: uid(), art, color: art in ART ? color : null, x: 0.3 + Math.random() * 0.4, y: 0.2 + Math.random() * 0.35, size: 140, angle: Math.round(Math.random() * 20 - 10) };
    setList((l) => [...l, s]);
    setSel(s.id);
  };
  const done = async () => {
    await invoke("stickers_save", { list: latest.current });
    await invoke("stickers_mode", { edit: false });
  };

  const onKey = (e: KeyboardEvent) => {
    if (!edit) return;
    if (e.key === "Escape") return void done();
    const s = list.find((x) => x.id === sel);
    if (!s) return;
    const step = e.shiftKey ? 0.02 : 0.004;
    if (e.key === "Delete" || e.key === "Backspace") remove(s.id);
    else if (e.key === "ArrowLeft") change(s.id, { x: s.x - step });
    else if (e.key === "ArrowRight") change(s.id, { x: s.x + step });
    else if (e.key === "ArrowUp") change(s.id, { y: s.y - step });
    else if (e.key === "ArrowDown") change(s.id, { y: s.y + step });
  };
  const keyRef = useRef(onKey);
  keyRef.current = onKey;
  useEffect(() => {
    const f = (e: KeyboardEvent) => keyRef.current(e);
    addEventListener("keydown", f);
    return () => removeEventListener("keydown", f);
  }, []);

  return (
    <div className="relative size-full overflow-hidden" style={edit ? { background: "rgb(10 14 28 / 0.28)" } : undefined} onPointerDown={(e) => e.target === e.currentTarget && setSel(null)}>
      {list.map((s) => (
        <Placed key={s.id} s={s} edit={edit} selected={sel === s.id} onSelect={() => setSel(s.id)} onChange={(p) => change(s.id, p)} onRemove={() => remove(s.id)} />
      ))}
      {edit && (
        <div className="float pop absolute bottom-6 left-1/2 w-[620px] -translate-x-1/2 p-4">
          <div className="mb-3 flex items-center gap-2">
            <div className="flex-1">
              <h2>Stick something on your screen</h2>
              <p className="text-[13px] text-mute">Drag to move, pull the corner to resize or turn. Clicks go through once you're done.</p>
            </div>
            {!!list.length && (
              <button className="btn" onClick={() => (setList([]), setSel(null))}>
                <Trash2 size={15} /> Remove all
              </button>
            )}
            <button className="btn main" onClick={done}>
              <Check size={16} /> Done
            </button>
          </div>
          <StickerTray
            color={color}
            onColor={(c) => {
              setColor(c);
              const s = list.find((x) => x.id === sel);
              if (s && s.art in ART) change(s.id, { color: c });
            }}
            onPick={add}
            extra={
              <button className="btn sm" onClick={() => pickFiles("image").then((p) => p.forEach(add))}>
                <ImagePlus size={15} /> Your picture
              </button>
            }
          />
        </div>
      )}
    </div>
  );
}

function Placed({ s, edit, selected, onSelect, onChange, onRemove }: { s: StickerItem; edit: boolean; selected: boolean; onSelect: () => void; onChange: (p: Partial<StickerItem>) => void; onRemove: () => void }) {
  const [src, setSrc] = useState(() => stickerUrl(s.art, s.color));
  useEffect(() => {
    if (s.art in ART) setSrc(stickerUrl(s.art, s.color));
    else void imageUrl(s.art, 1000).then(setSrc, () => setSrc(""));
  }, [s.art, s.color]);
  if (!src) return null;

  const drag = (e: React.PointerEvent, turn: boolean) => {
    if (!edit || e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    onSelect();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const [x0, y0] = [e.clientX, e.clientY];
    const [cx, cy] = [s.x * innerWidth, s.y * innerHeight];
    const [d0, a0] = [Math.hypot(x0 - cx, y0 - cy), Math.atan2(y0 - cy, x0 - cx)];
    const move = (m: PointerEvent) => {
      if (!turn) return onChange({ x: clamp(s.x + (m.clientX - x0) / innerWidth, 0, 1), y: clamp(s.y + (m.clientY - y0) / innerHeight, 0, 1) });
      const size = clamp((s.size * Math.hypot(m.clientX - cx, m.clientY - cy)) / d0, 40, 900);
      onChange({ size, angle: s.angle + ((Math.atan2(m.clientY - cy, m.clientX - cx) - a0) * 180) / Math.PI });
    };
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };

  return (
    <div
      onPointerDown={(e) => drag(e, false)}
      className={`absolute touch-none ${edit ? "cursor-move" : ""} ${selected ? "rounded-xl outline-2 outline-dashed outline-white" : ""}`}
      style={{ left: `${s.x * 100}%`, top: `${s.y * 100}%`, width: s.size, height: s.size, transform: `translate(-50%, -50%) rotate(${s.angle}deg)` }}
    >
      <img src={src} alt="" className="pointer-events-none size-full object-contain drop-shadow-[0_2px_3px_rgb(0_0_0/0.28)]" />
      {selected && (
        <>
          <button aria-label="Resize and turn" className="btn icon absolute -right-4 -bottom-4 cursor-nwse-resize rounded-full" onPointerDown={(e) => drag(e, true)}>
            <RotateCw size={15} />
          </button>
          <button aria-label="Remove sticker" className="btn icon absolute -top-4 -right-4 rounded-full" onPointerDown={(e) => e.stopPropagation()} onClick={onRemove}>
            <Trash2 size={15} />
          </button>
        </>
      )}
    </div>
  );
}
