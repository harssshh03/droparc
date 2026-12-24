import type { Metadata } from "next";
import { GeistSans } from "geist/font/sans";
import { Sound } from "./sound";
import "./globals.css";
export const metadata: Metadata = {
  title: "DropArc – local file tools for Windows",
  description:
    "Convert, organize and share files on Windows with fast, local tools. Free and offline-first. In development.",
  openGraph: {
    title: "DropArc",
    description: "Free, offline-first file utility for Windows.",
    type: "website",
  },
  icons: { icon: "/logo.png" },
};
export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en" className={GeistSans.variable}>
      <body>
        <Sound />
        {children}
      </body>
    </html>
  );
}
