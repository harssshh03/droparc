"use client";
import { useState } from "react";
import { play } from "cuelume";
import { FILE_ACTIONS, KINDS, targetsOf, type Slice } from "../lib/features";
import { Disc } from "./disc";
import { FileIcon } from "./file-icon";

const WHEELS = [
  ["Shift", "Convert", "Change the format"],
  ["Ctrl", "Tools", "Crop, compress, sign"],
  ["Alt", "Files", "Share, float, zip"],
] as const;

/** The three wheels, for every kind of file. */
export function TryIt() {
  const [kind, setKind] = useState(KINDS[0]);
  const [wheel, setWheel] = useState(0);
  const [over, setOver] = useState(0);
  // The app does the same: files without tools go straight to the file wheel.
  const at = wheel === 1 && !kind.tools.length ? 2 : wheel;
  const slices: Slice[] = at === 0 ? targetsOf(kind, kind.file.split(".")[1].toUpperCase()).slice(0, 8).map((t) => ({ label: t, hint: `Saves a ${t} next to the original` })) : at === 1 ? kind.tools : FILE_ACTIONS;
  const hover = (i: number) => {
    if (i !== over) play("select", { emphasis: "subtle" });
    setOver(i);
  };
  const s = slices[Math.min(over, slices.length - 1)];
  return (
    <div className="panel grid items-center gap-8 p-4 md:grid-cols-[1fr_300px] md:gap-12 md:p-9">
      <div className="order-2 md:order-1">
        <div role="group" aria-label="Which file" className="mb-5 grid grid-cols-3 gap-1 sm:grid-cols-5">
          {KINDS.map((k) => (
            <button key={k.id} aria-pressed={k === kind} data-cuelume-select onClick={() => (setKind(k), setOver(0))} className="file">
              <FileIcon format={k.file.split(".")[1].toUpperCase()} className="w-14" />
              {k.file}
            </button>
          ))}
        </div>
        <div role="group" aria-label="Which key" className="space-y-1">
          {WHEELS.map(([key, name, what], i) => (
            <button key={key} aria-pressed={at === i} disabled={i === 1 && !kind.tools.length} data-cuelume-tap onClick={() => (setWheel(i), setOver(0))} className="row">
              <kbd className="key">{key}</kbd>
              <span className="w-16 font-medium">{name}</span>
              <span className="text-mute max-sm:hidden">{i === 1 && !kind.tools.length ? "Not for this kind" : what}</span>
            </button>
          ))}
        </div>
      </div>
      <div className="order-1 md:order-2">
        <div className="mx-auto max-w-[300px]">
          <Disc slices={slices} over={Math.min(over, slices.length - 1)} onOver={hover} name={WHEELS[at][1]} />
        </div>
        <p className="mt-1 text-center text-[13px] text-mute" aria-live="polite">
          {s.hint}
        </p>
      </div>
    </div>
  );
}
