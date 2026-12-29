export const metadata = {
  title: "Privacy",
  description: "The DropArc app collects nothing. This website counts visits, without cookies.",
  alternates: { canonical: "/privacy" },
};

const out = { className: "text-ink underline underline-offset-2", target: "_blank", rel: "noreferrer" };

export default function Privacy() {
  return (
    <>
      <header className="mx-auto flex h-14 max-w-[960px] items-center px-5">
        <a href="/" className="flex items-center gap-2 font-semibold tracking-tight" data-cuelume-navigate>
          <img src="/logo.svg" alt="" width={24} height={24} />
          DropArc
        </a>
      </header>

      <main className="mx-auto max-w-[640px] px-5 pt-14 pb-20 md:pt-18">
        <h1>Privacy</h1>
        <p className="mt-3 text-base text-mute">The app collects nothing. This website counts visits, without cookies.</p>

        <div className="mt-12 flex flex-col gap-9 text-mute [&_p+p]:mt-3 [&_h2]:mb-2 [&_h2]:text-ink">
          <section>
            <h2>The app</h2>
            <p>DropArc works on your PC. Your files are never uploaded, there is no account, and the app sends nothing about you or what you do with it.</p>
            <p>It only needs the internet if you choose to add a free helper, such as ffmpeg for video. Windows then downloads that helper from its maker.</p>
          </section>

          <section>
            <h2>This website</h2>
            <p>To see how many people visit and what doesn't work, this website uses Databuddy and Vercel Web Analytics. They record:</p>
            <ul className="mt-3 list-disc space-y-1 pl-5">
              <li>the page you open, when, and the page that sent you here</li>
              <li>links you click that leave this website, and how much you click and scroll</li>
              <li>your browser, device, screen size, language and time zone</li>
              <li>your rough location, such as the city, worked out from your internet address</li>
              <li>how fast the page loads, and errors on it</li>
            </ul>
            <p className="mt-3">There are no ads here.</p>
          </section>

          <section>
            <h2>What is stored</h2>
            <p>Neither service sets cookies here. Databuddy keeps a random visitor number in your browser, which you can delete with your browsing data. It stores its records in the EU for as long as we use it, and leaves your internet address out of them.</p>
            <p>Vercel, which also hosts this website, recognises a visit by a code made from the request and discards it after 24 hours.</p>
            <p>
              More in the privacy pages of <a href="https://www.databuddy.cc/privacy" {...out}>Databuddy</a> and <a href="https://vercel.com/docs/analytics/privacy-policy" {...out}>Vercel</a>.
            </p>
          </section>

          <section>
            <h2>Don't want to be counted?</h2>
            <p>Neither service counts you when your browser sends the Global Privacy Control signal. Brave and DuckDuckGo send it by themselves, and in Firefox you can turn it on in the privacy settings. The website works the same either way.</p>
          </section>

          <section>
            <h2>Questions</h2>
            <p>
              Ask on <a href="https://github.com/harssshh03/droparc/issues" {...out}>GitHub</a>. Everyone can read what you write there, so leave out anything private.
            </p>
          </section>

          <p className="text-[13px]">Last changed on 30 December 2026.</p>
        </div>
      </main>
    </>
  );
}
