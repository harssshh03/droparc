package engine

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

type subtitleCue struct {
	start, end string
	text       []string
}

func parseCues(s string) ([]subtitleCue, error) {
	s = strings.TrimPrefix(s, "\uFEFF")
	s = strings.ReplaceAll(s, "\r\n", "\n")
	var cues []subtitleCue
	for _, block := range strings.Split(s, "\n\n") {
		lines := strings.Split(strings.Trim(block, "\n"), "\n")
		pos := -1
		for i, l := range lines {
			if strings.Contains(l, "-->") {
				pos = i
				break
			}
		}
		if pos == -1 {
			continue
		}
		parts := strings.SplitN(lines[pos], "-->", 2)
		start := strings.TrimSpace(parts[0])
		endFields := strings.Fields(parts[1])
		end := ""
		if len(endFields) > 0 {
			end = endFields[0]
		}
		if start == "" || end == "" {
			return nil, fmt.Errorf("malformed timestamp line: %s", lines[pos])
		}
		cues = append(cues, subtitleCue{start: start, end: end, text: lines[pos+1:]})
	}
	if len(cues) == 0 {
		return nil, errors.New("no subtitle cues found (expected lines like 00:00:01,000 --> 00:00:02,000)")
	}
	return cues, nil
}

func normTime(t, sep string) string {
	t = strings.ReplaceAll(t, ",", sep)
	t = strings.ReplaceAll(t, ".", sep)
	if strings.Count(t, ":") == 1 {
		return "00:" + t
	}
	return t
}

func ConvertSubtitle(input, target string) (string, error) {
	b, err := os.ReadFile(input)
	if err != nil {
		return "", fmt.Errorf("read subtitle: %w", err)
	}
	cues, err := parseCues(string(b))
	if err != nil {
		return "", err
	}
	t := strings.ToLower(target)
	var out string
	switch t {
	case "vtt":
		blocks := make([]string, 0, len(cues))
		for _, c := range cues {
			blocks = append(blocks, fmt.Sprintf("%s --> %s\n%s", normTime(c.start, "."), normTime(c.end, "."), strings.Join(c.text, "\n")))
		}
		out = "WEBVTT\n\n" + strings.Join(blocks, "\n\n") + "\n"
	case "srt":
		blocks := make([]string, 0, len(cues))
		for i, c := range cues {
			blocks = append(blocks, fmt.Sprintf("%d\n%s --> %s\n%s", i+1, normTime(c.start, ","), normTime(c.end, ","), strings.Join(c.text, "\n")))
		}
		out = strings.Join(blocks, "\n\n") + "\n"
	case "txt":
		lines := make([]string, 0, len(cues))
		for _, c := range cues {
			lines = append(lines, strings.Join(c.text, "\n"))
		}
		out = strings.Join(lines, "\n") + "\n"
	default:
		return "", fmt.Errorf("unsupported subtitle format: %s", target)
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "", t, []byte(out))
}
