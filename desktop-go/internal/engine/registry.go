package engine

import (
	"path/filepath"
	"slices"
	"strings"
)

type RegistryEntry struct {
	ID               string   `json:"id"`
	Label            string   `json:"label"`
	Inputs           []string `json:"inputs"`
	Outputs          []string `json:"outputs"`
	Engine           string   `json:"engine"`
	Lossy            bool     `json:"lossy"`
	Note             string   `json:"note"`
	RequiresExternal *string  `json:"requires_external"`
}

// Registry is the single source of truth for wheels, Settings → Formats, and docs.
var Registry = []RegistryEntry{
	{
		ID:      "image",
		Label:   "Images",
		Inputs:  []string{"png", "jpg", "webp", "bmp", "tiff", "gif"},
		Outputs: []string{"PNG", "JPG", "WEBP", "BMP", "TIFF", "GIF", "PDF"},
		Engine:  "image",
		Lossy:   true,
		Note:    "JPG/GIF can be lossy; transparency flattens onto white for JPG/PDF. Pure Go (no CGo, no external tools).",
	},
	{
		ID:      "pdf",
		Label:   "PDF",
		Inputs:  []string{"pdf"},
		Outputs: []string{"TXT", "MD", "PNG", "JPG"},
		Engine:  "pdf",
		Lossy:   true,
		Note:    "Uses PDFium WebAssembly (wazero) + pdfcpu (Apache-2.0). Pure Go, zero CGo, offline.",
	},
	{
		ID:      "doc",
		Label:   "Documents",
		Inputs:  []string{"md", "txt", "html"},
		Outputs: []string{"TXT", "MD", "HTML"},
		Engine:  "doc",
		Lossy:   true,
		Note:    "Pure-Go shared document IR. Complex DOCX/RTF/EPUB layouts can be added incrementally.",
	},
	{
		ID:      "sheet",
		Label:   "Spreadsheets",
		Inputs:  []string{"xlsx", "xlsm", "csv", "tsv"},
		Outputs: []string{"XLSX", "CSV", "TSV"},
		Engine:  "sheet",
		Lossy:   false,
		Note:    "Pure-Go via excelize/v2 (BSD-3) + encoding/csv. One CSV/TSV file per sheet.",
	},
	{
		ID:      "subtitle_srt",
		Label:   "Subtitles (SRT)",
		Inputs:  []string{"srt"},
		Outputs: []string{"VTT", "TXT"},
		Engine:  "subtitle",
		Lossy:   false,
		Note:    "TXT export drops timestamps.",
	},
	{
		ID:      "subtitle_vtt",
		Label:   "Subtitles (VTT)",
		Inputs:  []string{"vtt"},
		Outputs: []string{"SRT", "TXT"},
		Engine:  "subtitle",
		Lossy:   false,
		Note:    "TXT export drops timestamps.",
	},
	{
		ID:      "archive",
		Label:   "Archives",
		Inputs:  []string{"zip", "tar", "gz"},
		Outputs: []string{"ZIP", "TAR", "GZ"},
		Engine:  "archive",
		Lossy:   false,
		Note:    "Blocks path traversal (absolute paths, drive letters, ..) and caps uncompressed size at 1 GiB.",
	},
}

func CanonExt(ext string) string {
	switch strings.ToLower(strings.TrimPrefix(ext, ".")) {
	case "jpeg":
		return "jpg"
	case "tif":
		return "tiff"
	case "markdown", "mdown", "mkd":
		return "md"
	case "htm", "xhtml":
		return "html"
	case "text":
		return "txt"
	case "tgz":
		return "gz"
	default:
		return strings.ToLower(strings.TrimPrefix(ext, "."))
	}
}

func ExtOf(path string) string {
	return CanonExt(filepath.Ext(path))
}

func EntryFor(ext string) *RegistryEntry {
	for i := range Registry {
		if slices.Contains(Registry[i].Inputs, ext) {
			return &Registry[i]
		}
	}
	return nil
}

func Targets(path string) []string {
	ext := ExtOf(path)
	e := EntryFor(ext)
	if e == nil {
		return []string{}
	}
	out := make([]string, 0, len(e.Outputs))
	for _, o := range e.Outputs {
		if strings.ToLower(o) != ext {
			out = append(out, o)
		}
	}
	return out
}

func SharedTargets(paths []string) []string {
	if len(paths) == 0 {
		return []string{}
	}
	common := Targets(paths[0])
	for _, p := range paths[1:] {
		ts := Targets(p)
		filtered := common[:0]
		for _, c := range common {
			if slices.Contains(ts, c) {
				filtered = append(filtered, c)
			}
		}
		common = filtered
		if len(common) == 0 {
			break
		}
	}
	return common
}

func IsImagePath(path string) bool {
	return slices.Contains([]string{"png", "jpg", "webp", "bmp", "tiff", "gif"}, ExtOf(path))
}

func IsLossyConversion(input, target string) bool {
	t := strings.ToLower(target)
	ext := ExtOf(input)
	return t == "jpg" || t == "gif" ||
		(ext == "pdf" && (t == "txt" || t == "md")) ||
		((ext == "srt" || ext == "vtt") && t == "txt")
}
