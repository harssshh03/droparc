"use client";
import { useState } from "react";
import { KINDS, targetsOf } from "../lib/features";
import { FileIcon } from "./file-icon";

/** Pick the file you have, see what it can become. */
export function Finder() {
  const [from, setFrom] = useState("JPG");
  const kind = KINDS.find((k) => k.reads.includes(from))!;
  const to = targetsOf(kind, from);
  const needs = kind.needs && (!kind.needsFor || kind.needsFor.includes(from)) ? kind.needs : "";
  return (
    <div className="panel p-4 md:p-9">
      <div role="group" aria-label="Kind of file" className="flex flex-wrap gap-0.5">
        {KINDS.map((k) => (
          <button key={k.id} type="button" aria-pressed={k === kind} data-cuelume-select onClick={() => setFrom(k.reads[0])} className="pick">
            {k.name}
          </button>
        ))}
      </div>
      <div className="mt-6 grid gap-x-12 gap-y-7 px-2.5 md:min-h-[232px] md:grid-cols-[250px_1fr]">
        <div>
          <p className="mb-3 text-[13px] text-mute">You have</p>
          <div role="group" aria-label="Your file" className="flex flex-wrap gap-1.5">
            {kind.reads.map((r) => (
              <button key={r} type="button" aria-pressed={r === from} data-cuelume-select onClick={() => setFrom(r)} className="chip">
                {r}
              </button>
            ))}
          </div>
        </div>
        <div aria-live="polite">
          <p className="mb-3 text-[13px] text-mute">
            {from} can become{needs && <span> · {needs.replace("Needs", "needs")}</span>}
          </p>
          <ul className="grid grid-cols-4 gap-x-1.5 gap-y-3 sm:grid-cols-6">
            {to.map((t) => (
              <li key={from + t} className="pop text-center">
                <FileIcon format={t} className="w-full" />
                <span className="text-[12px] font-medium">{t}</span>
              </li>
            ))}
          </ul>
        </div>
      </div>
    </div>
  );
}
