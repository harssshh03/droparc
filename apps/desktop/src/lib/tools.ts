import {
  AudioLines, LayoutGrid, Combine, Copy, Crop, Eraser, EyeOff, FileArchive, FileImage, FileOutput, FolderInput, FolderOutput, Gauge, Grid2x2, Hash, Image, Images, Layers2,
  Link, Lock, LockOpen, PenLine, QrCode, Scaling, ScanText, Scissors, Share2, ShieldCheck, Shrink, Signature, SquareTerminal, Paperclip, TextCursorInput, VolumeX,
  type LucideIcon,
} from "lucide-react";
import type { Kind, Op } from "./ipc";

export type Tool = {
  id: string;
  label: string;
  /** Short name for the wheel */
  short?: string;
  /** Short name for the tiles in the main window, when the wheel has none */
  tile?: string;
  hint: string;
  icon: LucideIcon;
  kinds: Kind[];
  /** Needs at least this many files */
  min?: number;
  /** Runs straight away, without options */
  instant?: (paths: string[]) => Op;
  /** Shown on the wheel */
  wheel?: boolean;
};

const img: Kind[] = ["image"];
const vid: Kind[] = ["video"];
const av: Kind[] = ["video", "audio"];
const pdf: Kind[] = ["pdf"];

/** Every tool, in the order it is shown. The wheel and the panels both read this list. */
export const TOOLS: Tool[] = [
  { id: "compress", label: "Compress", hint: "Make it smaller, or fit an exact size", icon: Shrink, kinds: ["image", "video", "audio", "pdf"], wheel: true },
  { id: "crop", label: "Crop", hint: "Keep only the part you need", icon: Crop, kinds: ["image", "video", "pdf"], wheel: true },
  { id: "draw", label: "Annotate and stickers", short: "Annotate", hint: "Pen, arrows, text and stickers", icon: PenLine, kinds: img, wheel: true },
  { id: "cutout", label: "Remove background", short: "Cut out", hint: "Clears a plain background", icon: Eraser, kinds: img, wheel: true },
  { id: "background", label: "Add a background", short: "Background", hint: "Colour, picture, soft shadow", icon: Layers2, kinds: img, wheel: true },
  { id: "adjust", label: "Resize and adjust", short: "Resize", hint: "Size, rotation, light and colour", icon: Scaling, kinds: img, wheel: true },
  { id: "redact", label: "Redact", hint: "Hide private parts for good", icon: EyeOff, kinds: ["image", "pdf"], wheel: true },
  { id: "clean", label: "Share safely", short: "Clean", hint: "Removes location and camera details", icon: ShieldCheck, kinds: img, wheel: true, instant: (paths) => ({ op: "image_clean", paths }) },
  { id: "collage", label: "Collage", hint: "Several pictures on one sheet", icon: Grid2x2, kinds: img, min: 2 },
  { id: "topdf", label: "Pictures to one PDF", tile: "One PDF", hint: "One picture per page", icon: Images, kinds: img, min: 2, instant: (paths) => ({ op: "pictures_to_pdf", paths }) },
  { id: "text", label: "Copy text", hint: "Reads the text in a picture or PDF", icon: ScanText, kinds: ["image", "pdf"], instant: ([path]) => ({ op: "image_text", path }) },
  { id: "qr", label: "Read a QR code", tile: "Read QR", hint: "Shows what the code says", icon: QrCode, kinds: img, instant: ([path]) => ({ op: "image_qr", path }) },

  { id: "trim", label: "Trim", hint: "Cut the start and the end", icon: Scissors, kinds: av, wheel: true },
  { id: "gif", label: "Video to GIF", short: "GIF", hint: "A short loop for any chat", icon: FileImage, kinds: vid, wheel: true },
  { id: "speed", label: "Change speed", short: "Speed", hint: "From half to double", icon: Gauge, kinds: av, wheel: true },
  { id: "split", label: "Split", hint: "One file into several", icon: FileOutput, kinds: ["video", "audio", "pdf"], wheel: true },
  { id: "join", label: "Join clips", short: "Join", hint: "Several clips, one after another", icon: Combine, kinds: av, min: 2, wheel: true },
  { id: "frames", label: "Save a frame", tile: "Frame", hint: "A still picture from the video", icon: Image, kinds: vid },
  { id: "mute", label: "Remove the sound", short: "Mute", hint: "The picture stays untouched", icon: VolumeX, kinds: vid, wheel: true, instant: ([path]) => ({ op: "media_mute", path }) },
  { id: "sound", label: "Save the sound", tile: "Get sound", hint: "The audio as an MP3", icon: AudioLines, kinds: vid, instant: (paths) => ({ op: "convert", paths, target: "MP3" }) },

  { id: "sign", label: "Sign and fill", short: "Sign", hint: "Signature, text, ticks and drawings", icon: Signature, kinds: pdf, wheel: true },
  { id: "organize", label: "Organize pages", short: "Pages", hint: "Reorder, rotate and remove pages", icon: LayoutGrid, kinds: pdf, wheel: true },
  { id: "merge", label: "Merge PDFs", short: "Merge", hint: "Several files, one PDF", icon: Combine, kinds: pdf, min: 2, wheel: true },
  { id: "lock", label: "Add a password", short: "Lock", hint: "Encrypts the PDF", icon: Lock, kinds: pdf, wheel: true },
  { id: "unlock", label: "Remove password", tile: "Unlock", hint: "When you know the password", icon: LockOpen, kinds: pdf },
  { id: "numbers", label: "Page numbers", tile: "Numbers", hint: "Adds 1 / 12 at the bottom", icon: Hash, kinds: pdf, instant: ([path]) => ({ op: "pdf_numbers", path }) },
  { id: "searchable", label: "Make searchable", tile: "Searchable", hint: "Adds readable text to a scan", icon: TextCursorInput, kinds: pdf, instant: ([path]) => ({ op: "pdf_searchable", path }) },
];

export const instantOp = (t: Tool, kind: Kind, paths: string[]): Op | null =>
  !t.instant ? null : t.id === "text" && kind === "pdf" ? { op: "pdf_text", path: paths[0] } : t.instant(paths);

/** Tools for this kind of file. Tools that need more files are left out unless `all`. */
export const toolsFor = (kind: Kind, count: number, all = false) => TOOLS.filter((t) => t.kinds.includes(kind) && (all || count >= (t.min ?? 1)));

export const FILE_ACTIONS: { id: string; label: string; icon: LucideIcon }[] = [
  { id: "share", label: "Share", icon: Share2 },
  { id: "float", label: "Float", icon: Paperclip },
  { id: "copy", label: "Copy", icon: Copy },
  { id: "path", label: "Copy path", icon: Link },
  { id: "move", label: "Move to", icon: FolderInput },
  { id: "copyto", label: "Copy to", icon: FolderOutput },
  { id: "zip", label: "Zip", icon: FileArchive },
  { id: "terminal", label: "Terminal", icon: SquareTerminal },
];
