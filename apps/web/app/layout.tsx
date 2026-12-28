import type { Metadata } from "next";
import { GeistSans } from "geist/font/sans";
import { Sound } from "./sound";
import "./globals.css";

const about = "Convert, crop, compress, sign and share files on Windows. Click a file, tap a key, pick. Free, and nothing is uploaded.";
export const metadata: Metadata = {
  title: "DropArc: click a file, tap a key, pick",
  description: about,
  openGraph: { title: "DropArc", description: about, type: "website" },
  // Raise the number when the logo changes: browsers keep the old tab icon otherwise.
  icons: { icon: "/logo.svg?v=2", apple: "/logo.png?v=2" },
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
