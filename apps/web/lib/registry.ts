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
    reads: "PNG JPG WEBP TIFF BMP GIF ICO (HEIC/AVIF via OS codec · SVG coming soon)",
    outputs: ["PNG", "JPG", "WEBP", "TIFF", "BMP", "GIF", "ICO", "PDF", "DOCX"],
    note: "Press Ctrl while dragging an image to open Edit / Crop, Add BG, Redact, Annotate, Compress, Metadata, and Edit.",
    cards: [
      ["Crop & Add BG", "8-handle live crop plus solid or custom backgrounds.", "PNG", "PNG"],
      ["Redact & Metadata", "Permanent pixel redaction and EXIF/chunk removal.", "JPG", "JPG"],
      ["Images to PDF / DOCX", "Save as a clean PDF or embedded Word document.", "PNG", "DOCX"],
    ],
  },
  {
    id: "pdf",
    name: "PDF & PDF Tools",
    reads: "PDF",
    outputs: ["PNG", "JPG", "TXT", "MD", "DOCX", "EPUB"],
    note: "Press Ctrl on a PDF for PDF Tools: crop (A4/Letter/ratios), rotate, split, delete, merge, and true pixel redaction.",
    cards: [
      ["PDF to images", "One PNG or JPG per page.", "PDF", "PNG"],
      ["Extract text", "Plain text, Markdown, DOCX, or EPUB.", "PDF", "TXT"],
      ["PDF Tools", "Crop, rotate, split, delete pages, and redact.", "PDF", "PDF"],
    ],
  },
  {
    id: "documents",
    name: "Documents",
    reads: "DOCX RTF MD TXT HTML EPUB (PAGES/RTFD with LibreOffice)",
    outputs: ["PDF", "DOCX", "TXT", "MD", "HTML", "EPUB", "PNG", "JPG"],
    note: "Round trips use a clean shared document model; PAGES and RTFD require user-installed LibreOffice.",
    cards: [
      ["Docs to PDF & Images", "Export Word, Markdown, or HTML to PDF, JPG, or PNG.", "DOCX", "PDF"],
      ["Clean Markdown", "Convert DOCX, HTML, or EPUB into clean Markdown.", "HTML", "MD"],
      ["Rich text import", "Convert RTF into editable DOCX or plain text.", "RTF", "DOCX"],
    ],
  },
  {
    id: "slides",
    name: "Slides",
    reads: "PPT PPTX (requires LibreOffice)",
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
