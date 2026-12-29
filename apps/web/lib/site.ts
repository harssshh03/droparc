const env = process.env;

/** The address people see. Set NEXT_PUBLIC_SITE_URL when the site moves to its own domain. */
export const SITE = (env.NEXT_PUBLIC_SITE_URL || "https://droparc.vercel.app").replace(/\/$/, "");
export const STORE_URL = env.NEXT_PUBLIC_STORE_URL || "https://apps.microsoft.com/detail/9P1T49TV1MCH";
export const TITLE = "DropArc: free file converter and PDF tools for Windows";
export const ABOUT = "Convert, crop, compress, sign and share files right in File Explorer. Click a file, tap a key, pick. Free, offline, and nothing is uploaded.";

/** For search engines: what the app is, and the film on the page */
export const DATA = {
  "@context": "https://schema.org",
  "@graph": [
    { "@type": "WebSite", "@id": `${SITE}/#site`, url: SITE, name: "DropArc", description: ABOUT, inLanguage: "en" },
    {
      "@type": "SoftwareApplication",
      "@id": `${SITE}/#app`,
      name: "DropArc",
      description: ABOUT,
      url: SITE,
      image: `${SITE}/logo.png`,
      screenshot: `${SITE}/intro.jpg`,
      applicationCategory: "UtilitiesApplication",
      operatingSystem: "Windows 10, Windows 11",
      downloadUrl: STORE_URL,
      installUrl: STORE_URL,
      isAccessibleForFree: true,
      license: "https://opensource.org/license/mit",
      sameAs: ["https://github.com/harssshh03/droparc", STORE_URL],
      offers: { "@type": "Offer", price: 0, priceCurrency: "USD" },
      featureList: ["Convert pictures, PDF, documents, spreadsheets, video and audio", "Crop, resize and compress pictures", "Sign, merge, split and redact PDF files", "Trim, join and compress video and audio", "Works offline, without an account"],
    },
    {
      "@type": "VideoObject",
      name: "DropArc",
      description: "The DropArc film: click a file, tap a key, then pick.",
      thumbnailUrl: [`${SITE}/intro.jpg`],
      contentUrl: `${SITE}/intro.mp4`,
      uploadDate: "2026-12-30T00:00:00+05:30",
      duration: "PT14S",
    },
  ],
};
