import type { MetadataRoute } from "next";
import { SITE } from "../lib/site";

export default function sitemap(): MetadataRoute.Sitemap {
  return [
    {
      url: SITE,
      lastModified: new Date(),
      videos: [{ title: "DropArc", description: "Click a file, tap a key, then pick.", thumbnail_loc: `${SITE}/intro.jpg`, content_loc: `${SITE}/intro.mp4`, duration: 14 }],
    },
    { url: `${SITE}/privacy`, lastModified: new Date() },
  ];
}
