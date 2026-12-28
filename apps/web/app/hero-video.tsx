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
    <div className="relative mx-auto max-w-5xl overflow-hidden rounded-[24px] shadow-[0_40px_80px_-30px_rgb(24_24_27/0.45),0_0_0_1px_rgb(24_24_27/0.08)]">
      <video ref={ref} className="block aspect-video w-full" src="/intro.mp4" poster="/intro.jpg" autoPlay muted loop playsInline preload="metadata" disablePictureInPicture aria-label="DropArc intro: drag a picture, tap Shift to convert it, crop it, give it a background and drop the results in an email" />
      <button type="button" onClick={toggle} data-cuelume-tap className="absolute right-4 bottom-4 flex h-10 items-center gap-2 rounded-full bg-white/85 px-4 text-sm font-medium shadow-lg backdrop-blur-md transition-transform active:scale-95">
        {muted ? <VolumeX size={17} /> : <Volume2 size={17} />}
        {muted ? "Play with sound" : "Sound on"}
      </button>
    </div>
  );
}
