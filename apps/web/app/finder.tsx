"use client";
import { useState } from "react";
import { KINDS, targetsOf } from "../lib/features";

/** A sheet of paper with a folded corner and the format on it. */
function Sheet({ name, dark = false }: { name: string; dark?: boolean }) {
  return (
    <svg viewBox="0 0 60 72" className={`sheet ${dark ? "dark" : ""}`} role="img" aria-label={name}>
      <path className="paper" d="M10 1h27.500a6 6 0 0 1 4.2 1.700l15.6 15.600a6 6 0 0 1 1.7 4.200V62a9 9 0 0 1-9 9H10a9 9 0 0 1-9-9V10a9 9 0 0 1 9-9Z" />
      <path className="fold" d="M39 2v12.500a6 6 0 0 0 6 6h13.200a6 6 0 0 0-.9-2.200L41.7 2.700A6 6 0 0 0 39 2Z" />
      <text x="30" y="49" textAnchor="middle" fontSize={name.length > 4 ? 13 : 15} fontWeight="650">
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
    <div className="grid items-start gap-6 md:grid-cols-[1fr_400px] md:gap-12">
      <div className="sticky top-[72px] z-[1] md:top-24 md:order-2">
        <div className="card p-5 md:p-7" aria-live="polite">
          <div className="flex items-center gap-4">
            <div className="w-11 shrink-0 md:w-16">
              <Sheet name={from} dark />
            </div>
            <p className="text-lg leading-snug font-semibold tracking-tight md:text-xl">
              {from} can become
              <span className="block text-sm font-normal tracking-normal text-mute">{needs || `${to.length} ${to.length === 1 ? "format" : "formats"}, ready to go`}</span>
            </p>
          </div>
          <ul className="mt-4 grid grid-cols-6 gap-2 md:mt-6 md:grid-cols-4 md:gap-3.5">
            {to.map((t) => (
              <li key={from + t} className="pop">
                <Sheet name={t} />
              </li>
            ))}
          </ul>
        </div>
      </div>
      <div className="space-y-5 md:order-1">
        {KINDS.map((k) => (
          <div key={k.id} role="group" aria-label={k.name} className="grid gap-2 sm:grid-cols-[132px_1fr]">
            <span className={`flex h-9 items-center gap-2 text-[15px] font-medium ${k === kind ? "" : "text-mute"}`}>
              <k.icon size={16} strokeWidth={1.8} />
              {k.name}
            </span>
            <div className="flex flex-wrap gap-1.5">
              {k.reads.map((r) => (
                <button key={r} type="button" aria-pressed={r === from} data-cuelume-select onClick={() => setFrom(r)} className="chip">
                  {r}
                </button>
              ))}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
