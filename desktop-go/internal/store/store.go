package store

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"time"
)

type HistoryItem struct {
	Input     string `json:"input"`
	Action    string `json:"action"`
	Output    string `json:"output"`
	Timestamp int64  `json:"timestamp"`
}

type Settings struct {
	ConvertKey   string        `json:"convert_key"`
	ActionsKey   string        `json:"actions_key"`
	OutputFolder *string       `json:"output_folder"`
	Quality      uint8         `json:"quality"`
	PdfDPI       uint32        `json:"pdf_dpi"`
	Theme        string        `json:"theme"`
	Sound        bool          `json:"sound"`
	TerminalApp  string        `json:"terminal_app"`
	History      []HistoryItem `json:"history"`
}

func DefaultSettings() Settings {
	return Settings{
		ConvertKey:  "shift",
		ActionsKey:  "ctrl",
		Quality:     85,
		PdfDPI:      144,
		Theme:       "light",
		Sound:       true,
		TerminalApp: "default",
		History:     []HistoryItem{},
	}
}

func DataDir() string {
	switch runtime.GOOS {
	case "windows":
		if d := os.Getenv("LOCALAPPDATA"); d != "" {
			return filepath.Join(d, "DropArc")
		}
	case "darwin":
		if h, err := os.UserHomeDir(); err == nil {
			return filepath.Join(h, "Library", "Application Support", "DropArc")
		}
	default:
		if d := os.Getenv("XDG_DATA_HOME"); d != "" {
			return filepath.Join(d, "droparc")
		}
		if h, err := os.UserHomeDir(); err == nil {
			return filepath.Join(h, ".local", "share", "droparc")
		}
	}
	return filepath.Join(os.TempDir(), "droparc")
}

func LogPath() string      { return filepath.Join(DataDir(), "droparc.log") }
func SettingsPath() string { return filepath.Join(DataDir(), "settings.json") }

var mu sync.Mutex

func LoadSettings() Settings {
	mu.Lock()
	defer mu.Unlock()
	b, err := os.ReadFile(SettingsPath())
	if err != nil {
		return DefaultSettings()
	}
	var s Settings
	if err := json.Unmarshal(b, &s); err != nil {
		return DefaultSettings()
	}
	if s.ConvertKey == "" {
		s.ConvertKey = "shift"
	}
	if s.ActionsKey == "" {
		s.ActionsKey = "ctrl"
	}
	if s.Quality == 0 {
		s.Quality = 85
	}
	if s.PdfDPI == 0 {
		s.PdfDPI = 144
	}
	if s.History == nil {
		s.History = []HistoryItem{}
	}
	return s
}

func SaveSettings(s Settings) error {
	mu.Lock()
	defer mu.Unlock()
	if err := os.MkdirAll(DataDir(), 0o755); err != nil {
		return fmt.Errorf("create data dir: %w", err)
	}
	b, err := json.MarshalIndent(s, "", "  ")
	if err != nil {
		return fmt.Errorf("marshal settings: %w", err)
	}
	tmp := SettingsPath() + ".tmp"
	if err := os.WriteFile(tmp, b, 0o600); err != nil {
		return fmt.Errorf("write temp settings: %w", err)
	}
	if err := os.Rename(tmp, SettingsPath()); err != nil {
		_ = os.Remove(tmp)
		return fmt.Errorf("commit settings: %w", err)
	}
	return nil
}

func RecordHistory(input, action, output string) {
	s := LoadSettings()
	item := HistoryItem{Input: input, Action: action, Output: output, Timestamp: time.Now().Unix()}
	s.History = append([]HistoryItem{item}, s.History...)
	if len(s.History) > 50 {
		s.History = s.History[:50]
	}
	_ = SaveSettings(s)
}

func Log(msg string) {
	mu.Lock()
	defer mu.Unlock()
	p := LogPath()
	_ = os.MkdirAll(filepath.Dir(p), 0o755)
	if info, err := os.Stat(p); err == nil && info.Size() > 256*1024 {
		_ = os.Remove(p)
	}
	f, err := os.OpenFile(p, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
	if err != nil {
		return
	}
	defer f.Close()
	_, _ = fmt.Fprintf(f, "[%d] %s\n", time.Now().Unix(), msg)
}

func ReadLogTail(maxLines int) string {
	b, err := os.ReadFile(LogPath())
	if err != nil {
		return fmt.Sprintf("No log file yet at %s", LogPath())
	}
	lines := strings.Split(strings.TrimSpace(string(b)), "\n")
	if len(lines) > maxLines {
		lines = lines[len(lines)-maxLines:]
	}
	return strings.Join(lines, "\n")
}
