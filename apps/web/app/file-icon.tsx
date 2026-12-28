import { KINDS } from "../lib/features";

/** Formats with a picture of their own in public/files */
const OWN = ["DOCX", "EPUB", "GZ", "MOV", "ODS", "PDF", "PPTX", "TAR", "TXT", "XLSX", "ZIP"];
const SAME: Record<string, string> = { XLS: "XLSX", XLSM: "XLSX", PPT: "PPTX" };

/** The icon of a file. Formats without a picture get the blank page, with a symbol and the name on it. */
export function FileIcon({ format, className = "" }: { format: string; className?: string }) {
  const own = SAME[format] ?? format;
  if (OWN.includes(own)) return <img src={`/files/${own.toLowerCase()}.png`} alt="" width={192} height={192} draggable={false} className={`h-auto ${className}`} />;
  const Icon = KINDS.find((k) => k.reads.includes(format))!.icon;
  return (
    <svg viewBox="0 0 192 192" aria-hidden="true" className={className}>
      <image href="/files/srt.png" width="192" height="192" />
      <Icon x={64} y={66} size={64} strokeWidth={1.7} color="#b1b1b4" />
      <text x="96" y="164" textAnchor="middle" fontSize={format.length > 4 ? 21 : 24} fill="#a9a9ad">
        {format}
      </text>
    </svg>
  );
}
