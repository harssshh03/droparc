import { X } from "lucide-react";
import { useRef, useState, type ReactNode } from "react";

/**
 * A grid that can be reordered by dragging, or with Ctrl and the arrow keys.
 * Uses pointer events because Windows file drops take over normal HTML dragging.
 */
export function Sort<T>({ items, id, onChange, children, name, columns = "repeat(auto-fill, minmax(130px, 1fr))", min = 0 }: { items: T[]; id: (t: T) => string; onChange: (t: T[]) => void; children: (t: T, i: number) => ReactNode; name: (t: T, i: number) => string; columns?: string; min?: number }) {
  const grid = useRef<HTMLUListElement>(null);
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);
  const move = (from: number, to: number) => {
    if (from === to || to < 0 || to >= items.length) return;
    const next = [...items];
    next.splice(to, 0, ...next.splice(from, 1));
    onChange(next);
  };
  const start = (e: React.PointerEvent, from: number) => {
    if (e.button !== 0 || (e.target as Element).closest("button")) return;
    const [x, y] = [e.clientX, e.clientY];
    const boxes = [...grid.current!.children].map((c) => c.getBoundingClientRect());
    let to = -1;
    const onMove = (m: PointerEvent) => {
      if (to < 0 && Math.hypot(m.clientX - x, m.clientY - y) < 6) return;
      const d = boxes.map((b) => Math.hypot(m.clientX - b.x - b.width / 2, m.clientY - b.y - b.height / 2));
      to = d.indexOf(Math.min(...d));
      setDrag({ from, to });
    };
    const end = () => {
      removeEventListener("pointermove", onMove);
      removeEventListener("pointerup", end);
      removeEventListener("pointercancel", end);
      setDrag(null);
      if (to >= 0) move(from, to);
    };
    addEventListener("pointermove", onMove);
    addEventListener("pointerup", end);
    addEventListener("pointercancel", end);
  };
  const key = (e: React.KeyboardEvent, i: number) => {
    const by = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key];
    if (e.key === "Delete" && items.length > min) onChange(items.filter((_, j) => j !== i));
    else if (by && e.ctrlKey) {
      e.preventDefault();
      move(i, i + by);
      (grid.current?.children[i + by] as HTMLElement | undefined)?.focus();
    }
  };
  return (
    <ul ref={grid} className="grid gap-3" style={{ gridTemplateColumns: columns }}>
      {items.map((t, i) => (
        <li
          key={id(t)}
          tabIndex={0}
          aria-label={`${name(t, i)}, ${i + 1} of ${items.length}. Ctrl and arrow keys move it, Delete removes it`}
          onPointerDown={(e) => start(e, i)}
          onKeyDown={(e) => key(e, i)}
          className={`group relative cursor-grab touch-none rounded-xl ${drag?.from === i ? "opacity-40" : ""} ${drag && drag.to === i && drag.from !== i ? "ring-2 ring-acc" : ""}`}
        >
          {children(t, i)}
          {items.length > min && (
            <button aria-label={`Remove ${name(t, i)}`} className="btn icon absolute top-1 right-1 !size-6 rounded-full opacity-0 group-hover:opacity-100 focus-visible:opacity-100" onClick={() => onChange(items.filter((_, j) => j !== i))}>
              <X size={13} />
            </button>
          )}
        </li>
      ))}
    </ul>
  );
}
