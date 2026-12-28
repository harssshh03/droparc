import { Heart, Plus } from "lucide-react";
import { Finder } from "./finder";
import HeroVideo from "./hero-video";
import { SoundToggle } from "./sound";
import { TryIt } from "./try";

const env = process.env;
const STORE_URL = env.NEXT_PUBLIC_STORE_URL || "https://apps.microsoft.com/detail/9P1T49TV1MCH";

const SUPPORT_URL = env.NEXT_PUBLIC_SUPPORT_URL || "https://checkout.dodopayments.com/buy/pdt_0NsLblHXHb81Wuu1Rjo2r?quantity=1";

const faq: [string, string][] = [
  ["Is it free?", "Yes. No account and no subscription."],
  ["Are my files uploaded?", "No. Everything happens on your PC and works without internet."],
  ["What happens to the original?", "It stays as it is. The new file is saved next to it, or in a folder you choose, and you can undo it."],
  ["Do I need anything else?", "Not for most files. Video and audio use ffmpeg, slides use LibreOffice, and HEIC photos use Microsoft's codec. All are free, and DropArc offers to install them the first time you need them."],
  ["Can I change the keys?", "Yes, in Settings."],
  ["Is there a Mac version?", "Not yet. It is coming later."],
];
const extras: [string, string][] = [
  ["Float", "A paperclip holds your files on top of everything. Open the right folder or email, then drop them in."],
  ["Quick panel", "Press Ctrl + Shift + Space for clipboard history, screenshots, a colour picker, keep awake and more."],
  ["Private", "No account, no upload. Redacted parts are really gone, and location details can be removed before you share."],
];

const Windows = ({ size = 16 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 23 23" fill="currentColor" aria-hidden="true">
    <path d="M1 1h10v10H1zM12 1h10v10H12zM1 12h10v10H1zM12 12h10v10H12z" />
  </svg>
);
const Get = ({ children }: { children: string }) => (
  <a href={STORE_URL} data-cuelume-tap className="get">
    <Windows />
    {children}
  </a>
);

export default function Home() {
  return (
    <>
      <header className="sticky top-0 z-10 bg-bg/80 backdrop-blur-xl">
        <div className="mx-auto flex h-16 max-w-5xl items-center gap-6 px-5">
          <a href="#" className="flex items-center gap-2.5 text-lg font-semibold tracking-tight" data-cuelume-navigate>
            <img src="/logo.svg" alt="" width={32} height={32} />
            DropArc
          </a>
          <nav className="ml-auto flex items-center gap-5 text-sm text-mute">
            {[["Wheels", "#wheels"], ["Formats", "#formats"], ["FAQ", "#faq"], ["Support", "#support"]].map(([name, to]) => (
              <a key={to} href={to} className="hover:text-ink max-sm:hidden" data-cuelume-navigate>
                {name}
              </a>
            ))}
            <SoundToggle />
          </nav>
        </div>
      </header>

      <main className="mx-auto max-w-5xl px-5">
        <section className="pt-12 pb-24 text-center md:pt-16">
          <h1 className="text-[clamp(2.4rem,7vw,4.6rem)] leading-[1.02] font-semibold tracking-[-0.045em] text-balance">Drag a file. Tap a key. Drop.</h1>
          <p className="mx-auto mt-5 max-w-lg text-lg text-mute text-balance">Convert, crop, compress, sign and share, right where your files are.</p>
          <div className="mt-8 mb-14 flex flex-col items-center gap-3">
            <Get>Get it for Windows</Get>
            <span className="text-sm text-mute">Free. Windows 10 and 11.</span>
          </div>
          <HeroVideo />
        </section>

        <section id="wheels" className="scroll-mt-20 pb-24">
          <h2>Three keys, three wheels</h2>
          <p className="sub">Tap one while you drag. Pick a kind of file to see what it can do.</p>
          <TryIt />
          <div className="mt-10 grid gap-x-10 gap-y-7 md:grid-cols-3">
            {extras.map(([t, d]) => (
              <div key={t}>
                <h3 className="font-semibold">{t}</h3>
                <p className="mt-1.5 text-[15px] leading-relaxed text-mute">{d}</p>
              </div>
            ))}
          </div>
        </section>

        <section id="formats" className="scroll-mt-20 pb-24">
          <h2>Formats</h2>
          <p className="sub">Pick the file you have. See what it can become.</p>
          <Finder />
        </section>

        <section id="faq" className="scroll-mt-20 pb-24">
          <h2 className="mb-6">Questions</h2>
          <div className="space-y-2.5">
            {faq.map(([q, a]) => (
              <details key={q} className="ask">
                <summary data-cuelume-open className="flex cursor-pointer items-center justify-between gap-4 px-5 py-4 font-medium">
                  {q}
                  <Plus size={18} strokeWidth={1.8} className="shrink-0 text-mute" />
                </summary>
                <p className="max-w-2xl px-5 pb-5 text-[15px] leading-relaxed text-mute">{a}</p>
              </details>
            ))}
          </div>
        </section>

        <section id="download" className="scene flex scroll-mt-20 flex-col items-center rounded-[28px] px-6 py-16 text-center">
          <img src="/logo.svg" alt="" width={96} height={96} className="drop-shadow-[0_10px_14px_rgb(24_24_27/0.18)]" />
          <h2 className="mt-6 mb-7">Try it on your next file</h2>
          <Get>Get it for Windows</Get>
          {env.NEXT_PUBLIC_VERSION && <p className="mt-4 text-sm text-mute">Version {env.NEXT_PUBLIC_VERSION}</p>}
        </section>

        <section id="support" className="card my-16 flex scroll-mt-24 flex-wrap items-center justify-between gap-x-8 gap-y-5 p-7 md:p-9">
          <div>
            <h3 className="text-xl font-semibold tracking-tight">DropArc is free</h3>
            <p className="mt-1.5 text-[15px] text-mute">If DropArc saves you time, you can support its developer. One time, any amount.</p>
          </div>
          <a href={SUPPORT_URL} target="_blank" rel="noreferrer" data-cuelume-tap className="get soft">
            <Heart size={17} strokeWidth={2} />
            Support
          </a>
        </section>
      </main>

      <footer className="flex flex-wrap items-center justify-center gap-x-6 gap-y-2 px-5 pb-10 text-sm text-mute">
        <span>DropArc for Windows. macOS is coming later.</span>
        {env.NEXT_PUBLIC_REPO_URL && <a href={env.NEXT_PUBLIC_REPO_URL}>GitHub</a>}
        <a href={env.NEXT_PUBLIC_BUYMEACOFFEE_URL || "https://www.buymeacoffee.com/harssh"} target="_blank" rel="noreferrer" className="hover:text-ink">
          Buy me a coffee
        </a>
      </footer>
    </>
  );
}
