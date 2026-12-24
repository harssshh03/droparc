"use client";

import { useRef, useState } from "react";

export default function HeroVideo() {
  const ref = useRef<HTMLVideoElement>(null);
  const [muted, setMuted] = useState(true);

  function toggle() {
    const v = ref.current;
    if (!v) return;
    v.muted = !v.muted;
    setMuted(v.muted);
    if (v.paused) v.play().catch(() => {});
  }

  return (
    <div className="relative mx-auto max-w-4xl overflow-hidden rounded-[22px] border border-[var(--line)] bg-[var(--bg)] shadow-[0_1px_2px_rgba(0,0,0,0.04),0_8px_24px_-6px_rgba(0,0,0,0.08),0_32px_64px_-24px_rgba(0,0,0,0.18)]">
      <video
        ref={ref}
        className="block aspect-video w-full select-none"
        src="/fluxo-intro.mp4"
        autoPlay
        muted
        loop
        playsInline
        preload="auto"
        disablePictureInPicture
        aria-label="Fluxo intro: hold a file, tap Shift, drop it on a format"
      />
      <button
        type="button"
        onClick={toggle}
        data-cuelume-tap
        aria-label={muted ? "Turn sound on" : "Turn sound off"}
        className="glass absolute bottom-3 right-3 flex h-9 w-9 items-center justify-center rounded-full text-[var(--ink)] transition-transform active:scale-95"
      >
        {muted ? (
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M11 5 6 9H2v6h4l5 4V5Z" />
            <path d="m22 9-6 6" />
            <path d="m16 9 6 6" />
          </svg>
        ) : (
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M11 5 6 9H2v6h4l5 4V5Z" />
            <path d="M15.5 8.5a5 5 0 0 1 0 7" />
            <path d="M19 5a10 10 0 0 1 0 14" />
          </svg>
        )}
      </button>
    </div>
  );
}
