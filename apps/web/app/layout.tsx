import type { Metadata, Viewport } from "next";
import { GeistSans } from "geist/font/sans";
import { ABOUT, DATA, SITE, TITLE } from "../lib/site";
import { Sound } from "./sound";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title: { default: TITLE, template: "%s | DropArc" },
  description: ABOUT,
  applicationName: "DropArc",
  // The picture comes from opengraph-image.jpg, for every app that shows a preview.
  openGraph: { title: "DropArc", description: "Click a file. Tap a key. Pick.", url: "/", siteName: "DropArc", locale: "en_US", type: "website" },
  twitter: { card: "summary_large_image" },
  robots: { "max-image-preview": "large", "max-video-preview": -1, "max-snippet": -1 },
  // Raise the number when the logo changes: browsers keep the old tab icon otherwise.
  icons: { icon: [{ url: "/favicon.ico?v=2", sizes: "48x48" }, { url: "/logo.svg?v=2", type: "image/svg+xml" }], apple: "/logo.png?v=2" },
};
export const viewport: Viewport = { themeColor: "#ffffff" };

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={GeistSans.variable}>
      <body>
        <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(DATA) }} />
        <Sound />
        {children}
      </body>
    </html>
  );
}
