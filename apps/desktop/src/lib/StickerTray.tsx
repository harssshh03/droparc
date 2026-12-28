import { useState, type ReactNode } from "react";
import { ART, COLORS, GROUPS, stickerUrl } from "./stickers";

/** Sticker picker: groups, colours and the drawings themselves. */
export function StickerTray({ color, onColor, onPick, extra, columns = 9 }: { color: string | null; onColor: (c: string | null) => void; onPick: (art: string) => void; extra?: ReactNode; columns?: number }) {
  const [group, setGroup] = useState(GROUPS[0]);
  return (
    <div>
      <div className="mb-2 flex flex-wrap items-center gap-1">
        {GROUPS.map((g) => (
          <button key={g} className="btn plain sm" aria-pressed={g === group} onClick={() => setGroup(g)}>
            {g}
          </button>
        ))}
        {extra && <span className="ml-auto">{extra}</span>}
      </div>
      <div className="grid gap-1" style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}>
        {Object.entries(ART)
          .filter(([, a]) => a.group === group)
          .map(([id, a]) => (
            <button key={id} title={a.name} aria-label={`Add ${a.name}`} onClick={() => onPick(id)} className="aspect-square rounded-[10px] p-1 hover:bg-soft">
              <img src={stickerUrl(id, color)} alt="" className="size-full" />
            </button>
          ))}
      </div>
      <div className="mt-2 flex items-center gap-1.5">
        <button className="btn plain sm" aria-pressed={color === null} onClick={() => onColor(null)}>
          Original
        </button>
        {COLORS.map((c) => (
          <button key={c} aria-label={`Colour ${c}`} aria-pressed={c === color} onClick={() => onColor(c)} style={{ background: c }} className={`size-[22px] rounded-full border border-black/15 ${c === color ? "outline-2 outline-offset-2 outline-acc" : ""}`} />
        ))}
      </div>
    </div>
  );
}
