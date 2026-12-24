export default function NotFound() {
  return (
    <main className="grid min-h-screen place-items-center text-center">
      <div>
        <h1 className="text-5xl font-semibold grad-text">404</h1>
        <p className="mt-3 text-[var(--mute)]">That page drifted away.</p>
        <a className="mt-6 inline-block underline" href="/">
          Back home
        </a>
      </div>
    </main>
  );
}
