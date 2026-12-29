"use client";
import { useEffect, useRef, useState } from "react";
import { Volume2, VolumeX } from "lucide-react";

/** The intro film. It starts without sound, as browsers ask; the button turns the music on from the start. */
export default function HeroVideo() {
  const ref = useRef<HTMLVideoElement>(null);
  const [muted, setMuted] = useState(true);
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) ref.current?.pause();
  }, []);
  const toggle = () => {
    const v = ref.current;
    if (!v) return;
    v.muted = !v.muted;
    setMuted(v.muted);
    if (!v.muted) v.currentTime = 0;
    void v.play().catch(() => {});
  };
  return (
    <div className="relative mx-auto overflow-hidden rounded-[18px] [box-shadow:var(--lift-3)]">
      <video ref={ref} className="block aspect-video w-full" src="/intro.mp4" poster="/intro.jpg" autoPlay muted loop playsInline preload="metadata" disablePictureInPicture aria-label="The DropArc film: the logo stays in the middle while the world around it changes, then it shows the wheel, crop, compress, sign and more" />
      <button type="button" onClick={toggle} data-cuelume-tap className="absolute right-3 bottom-3 flex h-8 items-center gap-1.5 rounded-full bg-white px-3 text-[12.5px] font-medium text-ink [box-shadow:var(--lift-1)]">
        {muted ? <VolumeX size={14} /> : <Volume2 size={14} />}
        {muted ? "Play with sound" : "Sound on"}
      </button>
    </div>
  );
}
