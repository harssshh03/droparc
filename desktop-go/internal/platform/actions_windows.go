//go:build windows

package platform

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

func AccessibilityOK() bool            { return true }
func OpenAccessibilitySettings() error { return nil }

func OpenTerminal(dir string) error {
	if dir == "" {
		dir, _ = os.UserHomeDir()
	}
	fi, err := os.Stat(dir)
	if err != nil {
		return err
	}
	if !fi.IsDir() {
		dir = filepath.Dir(dir)
	}
	cmd := exec.Command("cmd.exe", "/C", "start", "", "cmd.exe", "/K", "cd", "/D", dir)
	return cmd.Start()
}

func OpenStartupSettings() error {
	return exec.Command("explorer.exe", "ms-settings:startupapps").Start()
}

func CopyText(text string) error {
	cmd := exec.Command("powershell.exe", "-NoProfile", "-Command", "Set-Clipboard -Value ([Console]::In.ReadToEnd())")
	cmd.Stdin = strings.NewReader(text)
	return cmd.Run()
}

func CopyFiles(paths []string) error {
	if len(paths) == 0 {
		return nil
	}
	quoted := make([]string, len(paths))
	for i, p := range paths {
		quoted[i] = "'" + strings.ReplaceAll(p, "'", "''") + "'"
	}
	script := fmt.Sprintf("Set-Clipboard -Path @(%s)", strings.Join(quoted, ","))
	return exec.Command("powershell.exe", "-NoProfile", "-Command", script).Run()
}

func ShareFiles(paths []string) error {
	// Zero-CGo fallback: copy paths/files and reveal in Explorer.
	if len(paths) == 0 {
		return nil
	}
	return exec.Command("explorer.exe", "/select,"+paths[0]).Start()
}

func MoveFiles(paths []string, destDir string) ([]string, error) {
	if err := os.MkdirAll(destDir, 0o755); err != nil {
		return nil, err
	}
	var moved []string
	for _, src := range paths {
		base := filepath.Base(src)
		ext := filepath.Ext(base)
		stem := strings.TrimSuffix(base, ext)
		dst := filepath.Join(destDir, base)
		for n := 1; ; n++ {
			if _, err := os.Stat(dst); os.IsNotExist(err) {
				break
			}
			dst = filepath.Join(destDir, fmt.Sprintf("%s (%d)%s", stem, n, ext))
		}
		if err := os.Rename(src, dst); err != nil {
			return moved, fmt.Errorf("move %s: %w", base, err)
		}
		moved = append(moved, dst)
	}
	return moved, nil
}
