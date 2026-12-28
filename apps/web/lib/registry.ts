export type Cat = {
  id: string;
  name: string;
  reads: string;
  outputs: string[];
  note: string;
  cards: [string, string, string, string][];
};

/** Honest feature catalog matching DropArc's actual desktop engine & tools. */
export const CATS: Cat[] = [
  {
    id: "images",
    name: "Images & Tools",
    reads: "PNG JPG WEBP SVG TIFF BMP GIF ICO (HEIC and AVIF with Microsoft's codec)",
    outputs: ["PNG", "JPG", "WEBP", "TIFF", "BMP", "GIF", "ICO", "PDF", "DOCX"],
    note: "Tap Ctrl for tools: compress, crop, resize, annotate, stickers, backgrounds, redact and share safely.",
    cards: [
      ["Annotate and stickers", "Pen, arrows, text and hand-drawn stickers.", "PNG", "PNG"],
      ["Compress to a size", "Under 500 KB, 1 MB or any size you type.", "JPG", "JPG"],
      ["Images to PDF / DOCX", "Save as a clean PDF or embedded Word document.", "PNG", "DOCX"],
    ],
  },
  {
    id: "pdf",
    name: "PDF & PDF Tools",
    reads: "PDF",
    outputs: ["DOCX", "PPTX", "PNG", "JPG", "TXT", "MD", "EPUB"],
    note: "Tap Ctrl for tools: merge, split, organize, sign, redact, compress and passwords.",
    cards: [
      ["PDF to images", "One PNG or JPG per page.", "PDF", "PNG"],
      ["Extract text", "Plain text, Markdown, DOCX, or EPUB.", "PDF", "TXT"],
      ["Sign and fill", "Signature, text and ticks on any page.", "PDF", "PDF"],
    ],
  },
  {
    id: "video",
    name: "Video",
    reads: "MP4 MOV MKV AVI WEBM M4V WMV (uses ffmpeg)",
    outputs: ["MP4", "MOV", "GIF", "MP3", "M4A", "WAV"],
    note: "Tools: compress to a size, trim, split, join, crop, speed and save frames.",
    cards: [
      ["Video to GIF", "Pick the seconds you want.", "MP4", "GIF"],
      ["Pull out the sound", "Keep only the audio.", "MP4", "MP3"],
      ["Compress to a size", "Under 10 MB for chat, 25 MB for email.", "MOV", "MP4"],
    ],
  },
  {
    id: "audio",
    name: "Audio",
    reads: "M4A MP3 WAV AIFF FLAC OGG OPUS AAC WMA (uses ffmpeg)",
    outputs: ["MP3", "M4A", "WAV", "AIFF", "FLAC"],
    note: "Tools: trim, split, join, speed and compress to a size.",
    cards: [
      ["Lossless to MP3", "Smaller files that play anywhere.", "FLAC", "MP3"],
      ["Voice notes", "Turn recordings into a common format.", "OPUS", "M4A"],
      ["Trim and join", "Cut the silence, combine the parts.", "WAV", "WAV"],
    ],
  },
  {
    id: "documents",
    name: "Documents",
    reads: "DOCX RTF MD TXT HTML EPUB",
    outputs: ["PDF", "DOCX", "TXT", "MD", "HTML", "EPUB", "PNG", "JPG"],
    note: "Keeps headings, lists, tables and pictures.",
    cards: [
      ["Docs to PDF & Images", "Export Word, Markdown, or HTML to PDF, JPG, or PNG.", "DOCX", "PDF"],
      ["Clean Markdown", "Convert DOCX, HTML, or EPUB into clean Markdown.", "HTML", "MD"],
      ["Rich text import", "Convert RTF into editable DOCX or plain text.", "RTF", "DOCX"],
    ],
  },
  {
    id: "slides",
    name: "Slides",
    reads: "PPT PPTX (uses LibreOffice)",
    outputs: ["PDF", "JPG", "PNG"],
    note: "Automatically shown when LibreOffice is installed locally (never bundled).",
    cards: [
      ["Slides to PDF", "Every slide, in order.", "PPTX", "PDF"],
      ["Slides to images", "One JPG or PNG per slide.", "PPTX", "PNG"],
      ["Offline only", "Runs via your local LibreOffice install.", "PPT", "PDF"],
    ],
  },
  {
    id: "sheets",
    name: "Spreadsheets",
    reads: "XLSX XLSM XLS ODS CSV TSV",
    outputs: ["PDF", "CSV", "TSV", "XLSX", "ODS"],
    note: "XLS is input-only. CSV/TSV export creates one file per worksheet.",
    cards: [
      ["Sheets to PDF", "Clean table pages with automatic landscape.", "XLSX", "PDF"],
      ["CSV & TSV", "UTF-8 output preserving numbers and dates.", "XLSX", "CSV"],
      ["XLSX ↔ ODS", "Convert spreadsheets both ways offline.", "ODS", "XLSX"],
    ],
  },
  {
    id: "subs",
    name: "Subtitles",
    reads: "SRT VTT",
    outputs: ["SRT", "VTT", "TXT"],
    note: "TXT export drops timestamps.",
    cards: [
      ["SRT to VTT", "Timestamps and text preserved.", "SRT", "VTT"],
      ["VTT to SRT", "Malformed files are rejected cleanly.", "VTT", "SRT"],
      ["Plain transcript", "Dialogue text only.", "SRT", "TXT"],
    ],
  },
  {
    id: "archives",
    name: "Archives",
    reads: "ZIP TAR GZ",
    outputs: ["ZIP", "TAR", "GZ"],
    note: "Blocks path traversal (absolute paths, drive letters, ..) and caps uncompressed size at 1 GiB.",
    cards: [
      ["Repack safely", "Switch between ZIP, TAR, and TAR.GZ.", "ZIP", "TAR"],
      ["Traversal guard", "Refuses unsafe paths automatically.", "TAR", "ZIP"],
      ["Never overwrites", "Adds (1), (2) on name clashes.", "GZ", "ZIP"],
    ],
  },
];
