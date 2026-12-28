"use client";
import { useEffect, useState } from "react";
import { bind, setEnabled, setVolume, unlock } from "cuelume";
import { Volume2, VolumeX } from "lucide-react";

export function Sound() {
  useEffect(() => {
    setVolume(0.6);
    const unbind = bind();
    // Focus rings are for people using the keyboard, so they only show after Tab.
    const root = document.documentElement;
    const key = (e: KeyboardEvent) => e.key === "Tab" && root.setAttribute("data-keys", "");
    const point = () => root.removeAttribute("data-keys");
    addEventListener("keydown", key, true);
    addEventListener("pointerdown", point, true);
    return () => {
      unbind();
      removeEventListener("keydown", key, true);
      removeEventListener("pointerdown", point, true);
    };
  }, []);
  return null;
}

export function SoundToggle() {
  const [on, setOn] = useState(true);
  useEffect(() => {
    try {
      if (localStorage.getItem("droparc-sound") === "0") {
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
      localStorage.setItem("droparc-sound", n ? "1" : "0");
    } catch {}
  };
  return (
    <button
      onClick={flip}
      aria-pressed={on}
      aria-label={on ? "Mute interface sounds" : "Enable interface sounds"}
      className="rounded-md p-2 hover:text-ink"
    >
      {on ? <Volume2 size={16} /> : <VolumeX size={16} />}
    </button>
  );
}
