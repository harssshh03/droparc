package engine

import (
	"context"
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync"
)

// SafeLocalPath resolves a relative local asset path strictly inside baseDir.
// Blocks URLs, data URIs, NUL bytes, absolute paths, drive letters, `..` traversal
// (including percent-encoded), and symlinks escaping baseDir.
func SafeLocalPath(baseDir, raw string) (string, bool) {
	if raw == "" || strings.Contains(raw, "://") || strings.HasPrefix(raw, "data:") {
		return "", false
	}
	trimmed := strings.SplitN(strings.SplitN(raw, "#", 2)[0], "?", 2)[0]
	rel, err := url.PathUnescape(trimmed)
	if err != nil || rel == "" || strings.ContainsRune(rel, 0) || strings.Contains(rel, "://") ||
		strings.HasPrefix(rel, "/") || strings.HasPrefix(rel, "\\") || strings.Contains(rel, ":") {
		return "", false
	}
	for _, seg := range strings.FieldsFunc(rel, func(r rune) bool { return r == '/' || r == '\\' }) {
		if seg == ".." {
			return "", false
		}
	}
	baseAbs, err := filepath.EvalSymlinks(baseDir)
	if err != nil {
		return "", false
	}
	targetAbs, err := filepath.EvalSymlinks(filepath.Join(baseAbs, rel))
	if err != nil {
		return "", false
	}
	check, err := filepath.Rel(baseAbs, targetAbs)
	if err != nil || check == ".." || strings.HasPrefix(check, ".."+string(os.PathSeparator)) {
		return "", false
	}
	info, err := os.Stat(targetAbs)
	if err != nil || !info.Mode().IsRegular() {
		return "", false
	}
	return targetAbs, true
}

// ReserveOutput atomically creates a free file path beside input (`name.ext`, `name (1).ext`, ...).
// Never overwrites an existing file or deletes the original.
func ReserveOutput(input, stem, suffix, ext string) (string, error) {
	dir := filepath.Dir(input)
	base := stem + suffix
	ext = strings.TrimPrefix(strings.ToLower(ext), ".")
	for n := 0; n < 1000; n++ {
		name := fmt.Sprintf("%s.%s", base, ext)
		if n > 0 {
			name = fmt.Sprintf("%s (%d).%s", base, n, ext)
		}
		candidate := filepath.Join(dir, name)
		f, err := os.OpenFile(candidate, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o644)
		if err == nil {
			_ = f.Close()
			return candidate, nil
		}
		if errors.Is(err, os.ErrExist) {
			continue
		}
		return "", fmt.Errorf("cannot create output in %s: %w", dir, err)
	}
	return "", errors.New("too many files with that name already exist")
}

// WriteAtomicNoOverwrite writes bytes into a freshly reserved sibling file; removes partial output on error.
func WriteAtomicNoOverwrite(input, stem, suffix, ext string, data []byte) (string, error) {
	out, err := ReserveOutput(input, stem, suffix, ext)
	if err != nil {
		return "", err
	}
	if err := os.WriteFile(out, data, 0o644); err != nil {
		_ = os.Remove(out)
		return "", fmt.Errorf("write output %s: %w", out, err)
	}
	return out, nil
}

// RunSafe runs a worker function with bounded concurrency and panic recovery.
var workerSem = make(chan struct{}, 3)

func RunSafe(ctx context.Context, fn func(context.Context) error) (err error) {
	select {
	case workerSem <- struct{}{}:
		defer func() { <-workerSem }()
	case <-ctx.Done():
		return ctx.Err()
	}
	var wg sync.WaitGroup
	wg.Add(1)
	go func() {
		defer wg.Done()
		defer func() {
			if r := recover(); r != nil {
				err = fmt.Errorf("worker recovered from panic: %v", r)
			}
		}()
		err = fn(ctx)
	}()
	wg.Wait()
	return err
}
