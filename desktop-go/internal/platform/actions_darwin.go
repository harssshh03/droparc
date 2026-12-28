//go:build darwin

package platform

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

func openURL(u string) error {
	return exec.Command("open", u).Start()
}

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
	return exec.Command("open", "-a", "Terminal", dir).Start()
}

func OpenStartupSettings() error {
	return openURL("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
}

func CopyText(text string) error {
	cmd := exec.Command("pbcopy")
	cmd.Stdin = strings.NewReader(text)
	return cmd.Run()
}

func CopyFiles(paths []string) error {
	if len(paths) == 0 {
		return nil
	}
	return CopyText(strings.Join(paths, "\n"))
}

func ShareFiles(paths []string) error {
	if len(paths) == 0 {
		return nil
	}
	return exec.Command("open", "-R", paths[0]).Start()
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
