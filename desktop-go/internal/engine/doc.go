package engine

import (
	"context"
	"errors"
	"fmt"
	"html"
	"os"
	"path/filepath"
	"regexp"
	"strings"
)

var (
	reHTMLTag    = regexp.MustCompile(`(?s)<script.*?</script>|<style.*?</style>|<[^>]+>`)
	reMultiBlank = regexp.MustCompile(`\n{3,}`)
	reMDHeading  = regexp.MustCompile(`^(#{1,6})\s+(.*)$`)
)

// ConvertDoc converts between TXT, MD, and HTML purely offline with safe local path validation.
func ConvertDoc(input, target string) (string, error) {
	inExt := ExtOf(input)
	outExt := CanonExt(target)
	if inExt == outExt {
		return "", errors.New("input and target format are the same")
	}
	raw, err := os.ReadFile(input)
	if err != nil {
		return "", fmt.Errorf("read doc: %w", err)
	}
	if len(raw) == 0 {
		return "", errors.New("document is empty")
	}
	text := strings.TrimPrefix(string(raw), "\uFEFF")
	text = strings.ReplaceAll(text, "\r\n", "\n")

	var out string
	switch inExt + "->" + outExt {
	case "txt->md":
		out = text
	case "txt->html":
		out = wrapHTML(filepath.Base(input), "<pre>"+html.EscapeString(text)+"</pre>")
	case "md->txt":
		out = stripMarkdown(text)
	case "md->html":
		out = wrapHTML(filepath.Base(input), markdownToHTML(text))
	case "html->txt", "html->md":
		out = htmlToText(text)
	default:
		return "", fmt.Errorf("unsupported document conversion: %s -> %s", inExt, outExt)
	}

	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "", outExt, []byte(out))
}

func wrapHTML(title, body string) string {
	return fmt.Sprintf(`<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>%s</title>
<style>
body { font-family: system-ui, -apple-system, sans-serif; max-width: 72ch; margin: 2rem auto; padding: 0 1rem; line-height: 1.6; color: #171717; background: #fff; }
pre { background: #f6f6f5; padding: 1rem; border-radius: 8px; overflow-x: auto; }
h1, h2, h3 { line-height: 1.25; }
</style>
</head>
<body>
%s
</body>
</html>
`, html.EscapeString(title), body)
}

func markdownToHTML(md string) string {
	var sb strings.Builder
	lines := strings.Split(md, "\n")
	for _, line := range lines {
		trim := strings.TrimSpace(line)
		if trim == "" {
			sb.WriteByte('\n')
			continue
		}
		if m := reMDHeading.FindStringSubmatch(trim); m != nil {
			lvl := len(m[1])
			fmt.Fprintf(&sb, "<h%d>%s</h%d>\n", lvl, html.EscapeString(m[2]), lvl)
			continue
		}
		if strings.HasPrefix(trim, "- ") || strings.HasPrefix(trim, "* ") {
			fmt.Fprintf(&sb, "<p>&bull; %s</p>\n", html.EscapeString(trim[2:]))
			continue
		}
		fmt.Fprintf(&sb, "<p>%s</p>\n", html.EscapeString(trim))
	}
	return sb.String()
}

func stripMarkdown(md string) string {
	lines := strings.Split(md, "\n")
	for i, l := range lines {
		if m := reMDHeading.FindStringSubmatch(strings.TrimSpace(l)); m != nil {
			lines[i] = m[2]
		}
	}
	return reMultiBlank.ReplaceAllString(strings.Join(lines, "\n"), "\n\n")
}

func htmlToText(src string) string {
	s := reHTMLTag.ReplaceAllString(src, "\n")
	s = html.UnescapeString(s)
	return strings.TrimSpace(reMultiBlank.ReplaceAllString(s, "\n\n"))
}

// ConvertFile routes a single file to the matching pure-Go converter (zero Rust, zero external tools).
func ConvertFile(ctx context.Context, input, target string) ([]string, error) {
	inExt := ExtOf(input)
	outExt := CanonExt(target)
	if inExt == "" || outExt == "" {
		return nil, fmt.Errorf("invalid input (%q) or target (%q)", input, target)
	}
	entry := EntryFor(inExt)
	if entry == nil {
		return nil, fmt.Errorf("unsupported file type: .%s", inExt)
	}
	var out []string
	err := RunSafe(ctx, func(ctx context.Context) error {
		switch entry.Engine {
		case "image":
			if outExt == "pdf" {
				p, e := ImageToPDF(input)
				if e != nil {
					return e
				}
				out = []string{p}
				return nil
			}
			img, _, e := DecodeImage(input)
			if e != nil {
				return e
			}
			b, finalExt, e := EncodeImage(img, outExt, 90)
			if e != nil {
				return e
			}
			stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
			p, e := WriteAtomicNoOverwrite(input, stem, "", finalExt, b)
			if e != nil {
				return e
			}
			out = []string{p}
			return nil
		case "pdf":
			if outExt == "txt" || outExt == "md" {
				p, e := PdfExtractText(ctx, input, outExt)
				if e != nil {
					return e
				}
				out = []string{p}
				return nil
			}
			ps, e := PdfToImages(ctx, input, outExt, defaultPDFDPI)
			out = ps
			return e
		case "doc":
			p, e := ConvertDoc(input, outExt)
			if e != nil {
				return e
			}
			out = []string{p}
			return nil
		case "sheet":
			ps, e := ConvertSheet(input, outExt)
			out = ps
			return e
		case "subtitle":
			p, e := ConvertSubtitle(input, outExt)
			if e != nil {
				return e
			}
			out = []string{p}
			return nil
		case "archive":
			p, e := ConvertArchive(input, outExt)
			if e != nil {
				return e
			}
			out = []string{p}
			return nil
		default:
			return fmt.Errorf("no pure-Go converter for engine %q", entry.Engine)
		}
	})
	return out, err
}
