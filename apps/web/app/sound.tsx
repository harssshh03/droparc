"use client";
import { useEffect, useState } from "react";
import { bind, setEnabled, setVolume, unlock } from "cuelume";
import { Volume2, VolumeX } from "lucide-react";

export function Sound() {
  useEffect(() => {
    setVolume(0.6);
    return bind();
  }, []);
  return null;
}

export function SoundToggle() {
  const [on, setOn] = useState(true);
  useEffect(() => {
    try {
      if (localStorage.getItem("fluxo-sound") === "0") {
        setOn(false);
        setEnabled(false);
      }
    } catch {}
  }, []);
  const flip = () => {
    const n = !on;
    setOn(n);
    setEnabled(n);
    if (n) void unlock();
    try {
      localStorage.setItem("fluxo-sound", n ? "1" : "0");
    } catch {}
  };
  return (
    <button
      onClick={flip}
      aria-pressed={on}
      aria-label={on ? "Mute interface sounds" : "Enable interface sounds"}
      className="mute rounded-md p-2 hover:text-[var(--ink)]"
    >
      {on ? <Volume2 size={16} /> : <VolumeX size={16} />}
    </button>
  );
}
