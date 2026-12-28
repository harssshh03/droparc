import { useEffect, useState } from "react";
import { Disc } from "./Disc";
import { FILE_ACTIONS, toolsFor } from "./tools";

const W = 360;
const H = 236;
/** Where the file rests, and the middle of the wheel */
const [REST, MID] = [[64, 116], [180, 118]];
const DISC = 224;

/** What each wheel shows, the slice that gets the file, and what comes out. */
const SHOWS = [
  { slices: ["JPG", "PNG", "WEBP", "PDF", "GIF", "ICO"].map((t) => ({ id: t, label: t })), to: 1, out: "Photo.png" },
  { slices: toolsFor("image", 1).filter((t) => t.wheel).slice(0, 8).map((t) => ({ id: t.id, label: t.short ?? t.label, icon: t.icon })), to: 1, out: "Photo Cropped" },
  { slices: FILE_ACTIONS, to: 6, out: "Photo.zip" },
];
const NAMES = ["Convert", "Tools", "File"];
/** How long each step stays: rest, drag, key, wheel, over the slice, dropped */
const STEPS = [700, 750, 450, 750, 900, 1900];
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A short film of the one thing to learn: drag a file, tap a key, drop it on a slice. */
export function Demo({ wheel, keyLabel, onNext }: { wheel: number; keyLabel: string; onNext: () => void }) {
  const [step, setStep] = useState(still ? 4 : 0);
  useEffect(() => setStep(still ? 4 : 0), [wheel]);
  useEffect(() => {
    if (still) return;
    const t = setTimeout(() => (step === STEPS.length - 1 ? (setStep(0), onNext()) : setStep(step + 1)), STEPS[step]);
    return () => clearTimeout(t);
  }, [step, wheel]);

  const show = SHOWS[wheel];
  const angle = (show.to / show.slices.length) * 2 * Math.PI;
  const reach = (DISC * 112) / 360;
  const target = [MID[0] + reach * Math.sin(angle), MID[1] - reach * Math.cos(angle)];
  const [x, y] = step === 0 ? REST : step < 4 ? MID : target;
  const held = step > 0 && step < 5;
  const open = step === 3 || step === 4;

  return (
    <div aria-hidden className="relative mx-auto overflow-hidden" style={{ width: W, height: H }}>
      <Picture name="Photo.heic" x={REST[0]} y={REST[1]} dim={held} />
      {step === 5 && <Picture name={show.out} x={REST[0] + 104} y={REST[1]} fresh zip={wheel === 2} />}
      {open && (
        <div className="bloom absolute" style={{ width: DISC, left: MID[0] - DISC / 2, top: MID[1] - DISC / 2 }}>
          <Disc slices={show.slices} over={step === 4 ? show.to : -1} name={NAMES[wheel]} pill={step === 4 ? show.slices[show.to].label : "2.4 MB"} />
        </div>
      )}
      <kbd className={`key absolute bottom-1 left-1/2 !h-8 -translate-x-1/2 !px-3.5 font-sans !text-[13px] transition-all duration-150 ${step === 2 ? "translate-y-0.5 !border-b !border-acc !bg-acc text-white" : step === 1 ? "" : "opacity-0"}`}>{keyLabel}</kbd>
      <div className="absolute top-0 left-0 transition-transform duration-500 ease-[cubic-bezier(0.4,0,0.2,1)]" style={{ transform: `translate(${x}px, ${y}px)` }}>
        {held && <span className="absolute -top-5 -left-7 block h-9 w-11 rounded-md opacity-75 shadow-[0_2px_6px_rgb(24_24_27/0.3)]" style={{ background: SCENE }} />}
        <svg width="20" height="24" viewBox="0 0 20 24" className="absolute top-1 left-1 drop-shadow-[0_1px_1px_rgb(0_0_0/0.35)]">
          <path d="M1.5 1.5v17l4.4-4 2.9 6.6 3-1.3-2.9-6.5h6z" fill="#fff" stroke="#18181b" strokeWidth="1.4" strokeLinejoin="round" />
        </svg>
      </div>
    </div>
  );
}

const SCENE = "radial-gradient(circle at 74% 28%, #fff 0 9%, transparent 10%), linear-gradient(168deg, #c9d7ea 0 46%, #7f9cc4 46.5% 66%, #3d5a8a 66.5%)";

function Picture({ name, x, y, dim, fresh, zip }: { name: string; x: number; y: number; dim?: boolean; fresh?: boolean; zip?: boolean }) {
  return (
    <div className="absolute w-24 text-center" style={{ left: x - 48, top: y - 34 }}>
      <div className={`${fresh ? "bloom" : ""} ${dim ? "opacity-45" : ""}`}>
        <div className="mx-auto grid h-14 w-[70px] place-items-center rounded-lg border-2 border-white text-[13px] font-bold text-white shadow-[0_2px_8px_rgb(24_24_27/0.22)]" style={{ background: zip ? "#8d8790" : SCENE }}>
          {zip && "ZIP"}
        </div>
        <div className="mt-1.5 truncate text-[12px] font-medium">{name}</div>
      </div>
    </div>
  );
}
