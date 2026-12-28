import {
  AudioLines, Archive, Captions, Combine, Copy, Crop, Eraser, EyeOff, FileImage, FileOutput, FileText, FolderInput, FolderOutput, Gauge, Image, Layers2, LayoutGrid, Link, Lock, Paperclip,
  PenLine, FileArchive, Presentation, Scaling, Scissors, Share2, ShieldCheck, Shrink, Signature, SquareTerminal, Table, Type, Video, VolumeX, type LucideIcon,
} from "lucide-react";

export type Slice = { label: string; hint: string; icon?: LucideIcon };
export type Kind = { id: string; name: string; icon: LucideIcon; file: string; reads: string[]; to: string[]; tools: Slice[]; needs?: string; needsFor?: string[] };

const compress: Slice = { label: "Compress", hint: "Make it smaller, or fit an exact size", icon: Shrink };
const crop: Slice = { label: "Crop", hint: "Keep only the part you need", icon: Crop };
const redact: Slice = { label: "Redact", hint: "Hide private parts for good", icon: EyeOff };
const trim: Slice = { label: "Trim", hint: "Cut the start and the end", icon: Scissors };
const speed: Slice = { label: "Speed", hint: "From half to double", icon: Gauge };
const split: Slice = { label: "Split", hint: "One file into several", icon: FileOutput };
const join: Slice = { label: "Join", hint: "Several clips, one after another", icon: Combine };

/** What the app really does. Keep in step with the README and the app's own lists. */
export const KINDS: Kind[] = [
  {
    id: "pictures", name: "Pictures", icon: Image, file: "Holiday.png",
    reads: ["PNG", "JPG", "WEBP", "HEIC", "AVIF", "SVG", "BMP", "TIFF", "GIF", "ICO"],
    to: ["JPG", "PNG", "WEBP", "PDF", "GIF", "ICO", "BMP", "TIFF", "DOCX"],
    tools: [
      compress, crop,
      { label: "Annotate", hint: "Pen, arrows, shapes and text", icon: PenLine },
      { label: "Cut out", hint: "Clears a plain background", icon: Eraser },
      { label: "Background", hint: "Colour, picture, soft shadow", icon: Layers2 },
      { label: "Resize", hint: "Size, rotation, light and colour", icon: Scaling },
      redact,
      { label: "Clean", hint: "Removes location and camera details", icon: ShieldCheck },
    ],
    needs: "Needs Microsoft's free codec",
    needsFor: ["HEIC", "AVIF"],
  },
  {
    id: "pdf", name: "PDF", icon: FileText, file: "Contract.pdf",
    reads: ["PDF"],
    to: ["DOCX", "PPTX", "JPG", "PNG", "TXT", "MD", "EPUB"],
    tools: [
      compress, crop, redact, split,
      { label: "Sign", hint: "Signature, text, ticks and drawings", icon: Signature },
      { label: "Pages", hint: "Reorder, rotate and remove pages", icon: LayoutGrid },
      { label: "Merge", hint: "Several files, one PDF", icon: Combine },
      { label: "Lock", hint: "Add a password", icon: Lock },
    ],
  },
  {
    id: "video", name: "Video", icon: Video, file: "Clip.mp4",
    reads: ["MP4", "MOV", "MKV", "AVI", "WEBM", "M4V", "WMV"],
    to: ["MP4", "MOV", "GIF", "MP3", "M4A", "WAV"],
    tools: [compress, crop, trim, { label: "GIF", hint: "A short loop for any chat", icon: FileImage }, speed, split, join, { label: "Mute", hint: "The picture stays untouched", icon: VolumeX }],
    needs: "Needs ffmpeg, free",
  },
  {
    id: "audio", name: "Audio", icon: AudioLines, file: "Interview.wav",
    reads: ["M4A", "MP3", "WAV", "AIFF", "FLAC", "OGG", "OPUS", "AAC", "WMA"],
    to: ["MP3", "M4A", "WAV", "AIFF", "FLAC"],
    tools: [compress, trim, speed, split, join],
    needs: "Needs ffmpeg, free",
  },
  { id: "documents", name: "Documents", icon: Type, file: "Report.docx", reads: ["DOCX", "RTF", "MD", "TXT", "HTML", "EPUB"], to: ["PDF", "DOCX", "TXT", "MD", "HTML", "EPUB", "PNG", "JPG"], tools: [] },
  { id: "sheets", name: "Spreadsheets", icon: Table, file: "Budget.xlsx", reads: ["XLSX", "XLSM", "XLS", "ODS", "CSV", "TSV"], to: ["PDF", "XLSX", "ODS", "CSV", "TSV"], tools: [] },
  { id: "slides", name: "Slides", icon: Presentation, file: "Pitch.pptx", reads: ["PPT", "PPTX"], to: ["PDF", "PNG", "JPG"], tools: [], needs: "Needs LibreOffice, free" },
  { id: "subtitles", name: "Subtitles", icon: Captions, file: "Film.srt", reads: ["SRT", "VTT"], to: ["SRT", "VTT", "TXT"], tools: [] },
  { id: "archives", name: "Archives", icon: Archive, file: "Backup.zip", reads: ["ZIP", "TAR", "GZ"], to: ["ZIP", "TAR", "GZ"], tools: [] },
];

/** The app never offers a file its own format. */
export const targetsOf = (kind: Kind, from: string) => kind.to.filter((t) => t !== from);

export const FILE_ACTIONS: Slice[] = [
  { label: "Share", hint: "Opens the Windows share window", icon: Share2 },
  { label: "Float", hint: "Holds files on top of everything until you need them", icon: Paperclip },
  { label: "Copy", hint: "Ready to paste anywhere", icon: Copy },
  { label: "Copy path", hint: "Where the file is, as text", icon: Link },
  { label: "Move to", hint: "Into another folder", icon: FolderInput },
  { label: "Copy to", hint: "A copy in another folder", icon: FolderOutput },
  { label: "Zip", hint: "Everything in one archive", icon: FileArchive },
  { label: "Terminal", hint: "Opens a terminal in that folder", icon: SquareTerminal },
];
