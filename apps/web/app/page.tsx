import { Coffee, Plus } from "lucide-react";
import { Finder } from "./finder";
import HeroVideo from "./hero-video";
import { SoundToggle } from "./sound";
import { TryIt } from "./try";
import { STORE_URL } from "../lib/site";

export const metadata = { alternates: { canonical: "/" } };

const env = process.env;
const COFFEE_URL = env.NEXT_PUBLIC_BUYMEACOFFEE_URL || "https://www.buymeacoffee.com/harssh";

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

const Windows = ({ size = 14 }: { size?: number }) => (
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
      <header className="top sticky top-0 z-10 bg-bg">
        <div className="mx-auto flex h-14 max-w-[960px] items-center px-5">
          <a href="#" className="flex items-center gap-2 font-semibold tracking-tight" data-cuelume-navigate>
            <img src="/logo.svg" alt="" width={24} height={24} />
            DropArc
          </a>
          <nav className="ml-auto flex items-center gap-5 text-[13.5px] text-mute">
            {[["Wheels", "#wheels"], ["Formats", "#formats"], ["Questions", "#faq"]].map(([name, to]) => (
              <a key={to} href={to} className="hover:text-ink max-sm:hidden" data-cuelume-navigate>
                {name}
              </a>
            ))}
            <SoundToggle />
          </nav>
        </div>
      </header>

      <main className="mx-auto max-w-[960px] px-5">
        <section className="pt-14 pb-20 text-center md:pt-18">
          <h1>Click a file. Tap a key. Pick.</h1>
          <p className="mx-auto mt-3 max-w-md text-base text-mute text-balance">Convert, crop, compress, sign and share files, right where they are.</p>
          <div className="mt-6 mb-12 flex flex-col items-center gap-2.5">
            <Get>Get it for Windows</Get>
            <span className="text-[13px] text-mute">Free, for Windows 10 and 11</span>
          </div>
          <HeroVideo />
        </section>

        <section id="wheels" className="scroll-mt-18 pb-20">
          <h2>Three keys, three wheels</h2>
          <p className="sub">Click a file in File Explorer and tap a key. Or tap it while you drag.</p>
          <TryIt />
          <div className="mt-8 grid gap-x-10 gap-y-6 md:grid-cols-3">
            {extras.map(([t, d]) => (
              <div key={t}>
                <h3 className="text-sm font-semibold">{t}</h3>
                <p className="mt-1 text-sm text-mute">{d}</p>
              </div>
            ))}
          </div>
        </section>

        <section id="formats" className="scroll-mt-18 pb-20">
          <h2>Formats</h2>
          <p className="sub">Pick the file you have. See what it can become.</p>
          <Finder />
        </section>

        <section id="faq" className="grid scroll-mt-18 gap-x-12 gap-y-3 pb-20 md:grid-cols-[250px_1fr]">
          <h2 className="md:pt-3">Questions</h2>
          <div>
            {faq.map(([q, a]) => (
              <details key={q} className="ask">
                <summary data-cuelume-open className="flex cursor-pointer items-center justify-between gap-4 py-3.5 font-medium">
                  {q}
                  <Plus size={16} strokeWidth={1.8} className="shrink-0 text-mute" />
                </summary>
                <p className="max-w-xl pb-4 text-sm text-mute">{a}</p>
              </details>
            ))}
          </div>
        </section>

        <section id="download" className="panel flex scroll-mt-18 flex-wrap items-center gap-x-4 gap-y-5 p-6 md:px-9 md:py-8">
          <img src="/logo.svg" alt="" width={44} height={44} />
          <div className="mr-auto">
            <h2>DropArc is free</h2>
            <p className="text-sm text-mute">{env.NEXT_PUBLIC_VERSION ? `Version ${env.NEXT_PUBLIC_VERSION}. ` : ""}If it saves you time, you can buy its developer a coffee.</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <a href={COFFEE_URL} target="_blank" rel="noreferrer" data-cuelume-tap className="get soft">
              <Coffee size={16} strokeWidth={1.8} />
              Buy me a coffee
            </a>
            <Get>Get it for Windows</Get>
          </div>
        </section>
      </main>

      <footer className="flex flex-wrap items-center justify-center gap-x-6 gap-y-2 px-5 py-10 text-[13px] text-mute">
        <span>DropArc for Windows. macOS is coming later.</span>
        <a href="/privacy" className="hover:text-ink" data-cuelume-navigate>
          Privacy
        </a>
        {env.NEXT_PUBLIC_REPO_URL && <a href={env.NEXT_PUBLIC_REPO_URL}>GitHub</a>}
      </footer>
    </>
  );
}
