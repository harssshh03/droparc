import { File, FileArchive, FileAudio, FileSpreadsheet, FileText, FileVideo, Folder, Presentation, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { imageUrl, pageUrl } from "./ipc";

const ICONS: [RegExp, LucideIcon][] = [
  [/\.(mp4|mov|mkv|avi|webm|m4v|wmv)$/i, FileVideo],
  [/\.(mp3|m4a|wav|aiff?|flac|ogg|opus|aac|wma)$/i, FileAudio],
  [/\.(xlsx?|csv|tsv|ods)$/i, FileSpreadsheet],
  [/\.(pptx?|odp)$/i, Presentation],
  [/\.(zip|7z|rar|tar|gz)$/i, FileArchive],
  [/\.(docx?|md|txt|rtf|odt|html?|epub)$/i, FileText],
  [/[\\/][^.\\/]+$/, Folder],
];

/** A small picture of a file: the image itself, the first PDF page, or an icon. */
export function Thumb({ path, className = "" }: { path: string; className?: string }) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    let live = true;
    let blob = "";
    setUrl("");
    const p = /\.(png|jpe?g|webp|gif|bmp|heic|heif|avif|svg|tiff?|ico)$/i.test(path) ? imageUrl(path, 320) : /\.pdf$/i.test(path) ? pageUrl(path, 0, 240).then((u) => (blob = u)) : null;
    p?.then((u) => (live ? setUrl(u) : URL.revokeObjectURL(blob))).catch(() => {});
    return () => {
      live = false;
      if (blob) URL.revokeObjectURL(blob);
    };
  }, [path]);
  const Icon = ICONS.find(([re]) => re.test(path))?.[1] ?? File;
  return <span className={`grid shrink-0 place-items-center overflow-hidden rounded-lg bg-soft text-mute ${className}`}>{url ? <img src={url} alt="" className="size-full object-cover" /> : <Icon size={20} strokeWidth={1.6} />}</span>;
}
