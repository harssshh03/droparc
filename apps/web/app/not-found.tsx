export const metadata = { title: "Page not found" };

export default function NotFound() {
  return (
    <main className="grid min-h-screen place-items-center text-center">
      <div>
        <h1 className="text-5xl font-semibold tracking-tight">404</h1>
        <p className="mt-3 text-mute">That page drifted away.</p>
        <a className="get mt-6" href="/">
          Back home
        </a>
      </div>
    </main>
  );
}
