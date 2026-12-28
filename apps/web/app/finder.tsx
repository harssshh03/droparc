"use client";
import { useState } from "react";
import { KINDS, targetsOf } from "../lib/features";

/** A sheet of paper with a folded corner and the format on it. */
function Sheet({ name }: { name: string }) {
  return (
    <svg viewBox="0 0 60 72" className="sheet" role="img" aria-label={name}>
      <path className="paper" d="M10 1h27.500a6 6 0 0 1 4.2 1.700l15.6 15.600a6 6 0 0 1 1.7 4.200V62a9 9 0 0 1-9 9H10a9 9 0 0 1-9-9V10a9 9 0 0 1 9-9Z" />
      <path className="fold" d="M39 2v12.500a6 6 0 0 0 6 6h13.200a6 6 0 0 0-.9-2.200L41.7 2.700A6 6 0 0 0 39 2Z" />
      <text x="30" y="49" textAnchor="middle" fontSize={name.length > 4 ? 12 : 13.5} fontWeight="600">
        {name}
      </text>
    </svg>
  );
}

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
            <k.icon size={14} strokeWidth={1.8} />
            {k.name}
          </button>
        ))}
      </div>
      <div className="mt-6 grid gap-x-12 gap-y-7 px-2.5 md:min-h-[142px] md:grid-cols-[250px_1fr]">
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
          <ul className="grid grid-cols-5 gap-2.5 sm:grid-cols-8">
            {to.map((t) => (
              <li key={from + t} className="pop">
                <Sheet name={t} />
              </li>
            ))}
          </ul>
        </div>
      </div>
    </div>
  );
}
