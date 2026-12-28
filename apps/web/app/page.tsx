import { CATS } from "../lib/registry";
import { ActionsSection, Formats } from "./wheel";
import { SoundToggle } from "./sound";
import HeroVideo from "./hero-video";

const env = process.env;
const STORE_URL =
  env.NEXT_PUBLIC_STORE_URL || "https://apps.microsoft.com/detail/9P1T49TV1MCH";
const DOWNLOAD_URL = env.NEXT_PUBLIC_DOWNLOAD_URL;
const GET_URL = STORE_URL || DOWNLOAD_URL || "#download";

const faq: [string, string][] = [
  ["Is DropArc free?", "Yes. No account, no subscription and no paid API."],
  [
    "Does conversion work offline?",
    "Yes. Files are converted on your PC and the conversion needs no internet connection.",
  ],
  [
    "Does it upload files?",
    "No. There is no cloud upload. Your files never leave your computer.",
  ],
  [
    "How do I use it?",
    "Open DropArc once and press Start. It then runs quietly in the system tray. In File Explorer, drag a file and tap Shift to convert it, Ctrl for tools or Alt for file actions.",
  ],
  [
    "Which formats are supported?",
    "See the table above. Most work right away. Video and audio use ffmpeg, slides use LibreOffice, and HEIC or AVIF use Microsoft's codec. All are free, and DropArc helps you install them.",
  ],
];

function GetButton({ className = "" }: { className?: string }) {
  const base = "inline-block rounded-lg px-5 py-2.5 " + className;
  if (STORE_URL) {
    return (
      <a
        href={STORE_URL}
        data-cuelume-tap
        aria-label="Get DropArc from Microsoft Store"
        className="inline-flex items-center gap-3 rounded-xl border border-white/20 bg-black px-5 py-2.5 text-left text-white shadow-[0_1px_2px_rgba(0,0,0,0.1),0_8px_20px_-8px_rgba(0,0,0,0.35)] transition-transform hover:-translate-y-0.5 active:scale-[0.98]"
      >
        <svg width="26" height="26" viewBox="0 0 23 23" aria-hidden="true">
          <path fill="#F25022" d="M1 1h10v10H1z" />
          <path fill="#7FBA00" d="M12 1h10v10H12z" />
          <path fill="#00A4EF" d="M1 12h10v10H1z" />
          <path fill="#FFB900" d="M12 12h10v10H12z" />
        </svg>
        <span className="flex flex-col leading-tight">
          <span className="text-[11px] opacity-80">Get it from</span>
          <span className="text-lg font-semibold tracking-tight">
            Microsoft Store
          </span>
        </span>
      </a>
    );
  }
  if (DOWNLOAD_URL) {
    return (
      <a
        href={DOWNLOAD_URL}
        data-cuelume-tap
        className={base + " bg-[var(--ink)] text-[var(--bg)]"}
      >
        Download installer
      </a>
    );
  }
  return (
    <span className={base + " border border-[var(--line)] mute"}>
      Coming soon to Microsoft Store
    </span>
  );
}

export default function Home() {
  return (
    <div>
      <header className="glass sticky top-0 z-10 border-x-0 border-t-0">
        <div className="mx-auto flex max-w-5xl items-center justify-between px-5 py-3">
          <a
            href="#"
            className="flex items-center gap-2 font-semibold"
            data-cuelume-navigate
          >
            <img
              src="/logo.png"
              alt=""
              width={28}
              height={28}
              className="h-7 w-7"
            />
            DropArc
          </a>
          <nav className="flex items-center gap-4 text-sm mute">
            <a
              href="#formats"
              className="hidden hover:text-[var(--ink)] sm:block"
              data-cuelume-navigate
            >
              Formats
            </a>
            <a
              href="#actions"
              className="hidden hover:text-[var(--ink)] sm:block"
              data-cuelume-navigate
            >
              File actions
            </a>
            <a
              href="#faq"
              className="hidden hover:text-[var(--ink)] sm:block"
              data-cuelume-navigate
            >
              FAQ
            </a>
            <SoundToggle />
            <a
              href={GET_URL}
              data-cuelume-tap
              className="inline-flex items-center gap-2 rounded-lg bg-[var(--ink)] px-3.5 py-1.5 font-medium text-[var(--bg)]"
            >
              <svg
                width="15"
                height="15"
                viewBox="0 0 23 23"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M1 1h10v10H1z" />
                <path d="M12 1h10v10H12z" />
                <path d="M1 12h10v10H1z" />
                <path d="M12 12h10v10H12z" />
              </svg>
              Download
            </a>
          </nav>
        </div>
      </header>

      <main className="mx-auto max-w-5xl px-5">
        <section className="pb-16 pt-12 text-center md:pt-14">
          <p className="text-xs font-medium uppercase tracking-[0.18em] mute">
            File converter for Windows
          </p>
          <h1 className="mx-auto mt-3 max-w-xl text-3xl font-medium leading-[1.1] tracking-tight md:text-4xl">
            Convert files right where they are.
          </h1>
          <p className="mx-auto mt-3 max-w-md text-sm mute">
            DropArc lives in your tray. Drag a file in File Explorer, tap Shift,
            and drop it on a format.
          </p>

          <div className="mt-8">
            <HeroVideo />
          </div>
        </section>

        <section id="formats" className="scroll-mt-20 pb-20">
          <Formats />
        </section>

        <section id="actions" className="scroll-mt-20 pb-20">
          <h2 className="text-3xl font-medium tracking-tight">File actions</h2>
          <p className="mt-1 text-sm mute">
            Drag any file or folder, then tap Alt.
          </p>
          <ActionsSection />
          <p className="mt-4 text-xs mute">
            Works with folders, mixed selections, and files that have no
            conversion tools.
          </p>
        </section>

        <section className="pb-20">
          <h2 className="text-3xl font-medium tracking-tight">
            Supported formats
          </h2>
          <p className="mt-1 text-sm mute">
            Everything DropArc can convert today.
          </p>
          <div className="mt-6 border-t border-[var(--line)]">
            {CATS.map((c) => (
              <div
                key={c.id}
                className="grid gap-1 border-b border-[var(--line)] py-4 text-sm md:grid-cols-[160px_1fr_auto]"
              >
                <span className="font-medium">{c.name}</span>
                <span className="mute">{c.outputs.join("  ·  ")}</span>
                <span className="text-xs mute md:text-right">{c.note}</span>
              </div>
            ))}
          </div>
        </section>

        <section id="download" className="scroll-mt-20 pb-20">
          <div className="card p-8 text-center">
            <h2 className="text-3xl font-medium tracking-tight">
              Free for Windows
            </h2>
            <p className="mx-auto mt-2 max-w-md text-sm mute">
              No account and no uploads. Your files are converted on your PC,
              even with no internet.
            </p>
            {env.NEXT_PUBLIC_VERSION && (
              <p className="mt-4 text-xs mute">
                Version {env.NEXT_PUBLIC_VERSION}
                {env.NEXT_PUBLIC_SHA256
                  ? ` · SHA-256: ${env.NEXT_PUBLIC_SHA256}`
                  : ""}
              </p>
            )}
            <div className="mt-5">
              <GetButton />
            </div>
            <p className="mt-3 text-xs mute">Windows 10 and 11 · 64-bit</p>
            {env.NEXT_PUBLIC_REPO_URL && (
              <p className="mt-2 text-xs mute">
                <a
                  href={env.NEXT_PUBLIC_REPO_URL}
                  className="underline hover:text-[var(--ink)]"
                >
                  View on GitHub
                </a>
              </p>
            )}
          </div>
        </section>

        <section id="faq" className="scroll-mt-20 pb-24">
          <h2 className="text-3xl font-medium tracking-tight">FAQ</h2>
          <div className="mt-6 border-t border-[var(--line)]">
            {faq.map(([q, a]) => (
              <details key={q} className="border-b border-[var(--line)] py-4">
                <summary
                  data-cuelume-open
                  className="cursor-pointer font-medium"
                >
                  {q}
                </summary>
                <p className="mt-2 text-sm mute">{a}</p>
              </details>
            ))}
          </div>
        </section>
      </main>
      <footer className="flex flex-wrap items-center justify-center gap-x-4 gap-y-2 border-t border-[var(--line)] py-8 text-center text-sm mute">
        <span>© DropArc · Windows 10/11 · macOS coming soon</span>
        <a
            href={process.env.NEXT_PUBLIC_BUYMEACOFFEE_URL || "https://www.buymeacoffee.com/harssh"}
            target="_blank"
            rel="noreferrer"
            className="font-medium text-[#2563eb] underline underline-offset-4 hover:opacity-80"
          >
            Buy me a coffee
          </a>
      </footer>
    </div>
  );
}
