import type { Metadata } from "next";
import { GeistSans } from "geist/font/sans";
import { Sound } from "./sound";
import "./globals.css";

const about = "Convert, crop, compress, sign and share files on Windows. Drag a file, tap a key, drop. Free, and nothing is uploaded.";
export const metadata: Metadata = {
  title: "DropArc: drag a file, tap a key, drop",
  description: about,
  openGraph: { title: "DropArc", description: about, type: "website" },
  icons: { icon: "/logo.svg", apple: "/logo.png" },
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={GeistSans.variable}>
      <body>
        <Sound />
        {children}
      </body>
    </html>
  );
}
