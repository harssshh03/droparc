package engine

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"
)

const maxArchiveTotal = 1 << 30 // 1 GiB uncompressed cap

type arcEntry struct {
	path string
	data []byte
	dir  bool
}

func cleanArchivePath(name string) (string, bool) {
	n := strings.ReplaceAll(name, "\\", "/")
	n = strings.TrimPrefix(n, "./")
	if strings.HasPrefix(n, "/") || strings.Contains(n, ":") || strings.ContainsRune(n, 0) {
		return "", false
	}
	var parts []string
	for _, p := range strings.Split(n, "/") {
		if p == "" || p == "." {
			continue
		}
		if p == ".." {
			return "", false
		}
		parts = append(parts, p)
	}
	if len(parts) == 0 {
		return "", false
	}
	return strings.Join(parts, "/"), true
}

func ConvertArchive(input, target string) (string, error) {
	ext := ExtOf(input)
	t := strings.ToLower(target)
	raw, err := os.ReadFile(input)
	if err != nil {
		return "", fmt.Errorf("read archive: %w", err)
	}
	var ents []arcEntry
	switch ext {
	case "zip":
		ents, err = readZip(raw)
	case "tar":
		ents, err = readTar(raw)
	case "gz":
		gr, gerr := gzip.NewReader(bytes.NewReader(raw))
		if gerr != nil {
			return "", fmt.Errorf("not a valid .gz file: %w", gerr)
		}
		defer gr.Close()
		unpacked, rerr := io.ReadAll(io.LimitReader(gr, maxArchiveTotal+1))
		if rerr != nil {
			return "", fmt.Errorf("read .gz stream: %w", rerr)
		}
		if int64(len(unpacked)) > maxArchiveTotal {
			return "", errors.New("archive is too large to repack (over 1 GB)")
		}
		if len(unpacked) > 262 && string(unpacked[257:262]) == "ustar" {
			ents, err = readTar(unpacked)
		} else {
			stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
			ents = []arcEntry{{path: stem, data: unpacked}}
		}
	default:
		return "", fmt.Errorf("not an archive: .%s", ext)
	}
	if err != nil {
		return "", err
	}
	if len(ents) == 0 {
		return "", errors.New("the archive is empty")
	}

	var outBytes []byte
	outExt := t
	switch t {
	case "zip":
		outBytes, err = writeZip(ents)
	case "tar":
		outBytes, err = writeTar(ents)
	case "gz":
		var tb []byte
		tb, err = writeTar(ents)
		if err == nil {
			var buf bytes.Buffer
			gw := gzip.NewWriter(&buf)
			if _, err = gw.Write(tb); err == nil {
				err = gw.Close()
			}
			outBytes = buf.Bytes()
		}
		outExt = "tar.gz"
	default:
		return "", fmt.Errorf("unsupported archive format: %s", target)
	}
	if err != nil {
		return "", err
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	if ext == "gz" {
		stem = strings.TrimSuffix(stem, ".tar")
	}
	return WriteAtomicNoOverwrite(input, stem, "", outExt, outBytes)
}

func readZip(data []byte) ([]arcEntry, error) {
	zr, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		return nil, fmt.Errorf("not a valid zip file: %w", err)
	}
	var total int64
	out := make([]arcEntry, 0, len(zr.File))
	for _, f := range zr.File {
		clean, ok := cleanArchivePath(f.Name)
		if !ok {
			return nil, fmt.Errorf("unsafe path in archive: %s", f.Name)
		}
		if f.FileInfo().IsDir() {
			out = append(out, arcEntry{path: clean, dir: true})
			continue
		}
		rc, err := f.Open()
		if err != nil {
			return nil, fmt.Errorf("open zip entry %s: %w", clean, err)
		}
		b, err := io.ReadAll(io.LimitReader(rc, maxArchiveTotal-total+1))
		_ = rc.Close()
		if err != nil {
			return nil, fmt.Errorf("read zip entry %s: %w", clean, err)
		}
		total += int64(len(b))
		if total > maxArchiveTotal {
			return nil, errors.New("archive is too large to repack (over 1 GB)")
		}
		out = append(out, arcEntry{path: clean, data: b})
	}
	return out, nil
}

func readTar(data []byte) ([]arcEntry, error) {
	tr := tar.NewReader(bytes.NewReader(data))
	var total int64
	var out []arcEntry
	for {
		h, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("not a valid tar file: %w", err)
		}
		if h.Typeflag != tar.TypeReg && h.Typeflag != tar.TypeDir {
			continue // skip symlinks, devices, etc.
		}
		clean, ok := cleanArchivePath(h.Name)
		if !ok {
			return nil, fmt.Errorf("unsafe path in archive: %s", h.Name)
		}
		if h.Typeflag == tar.TypeDir {
			out = append(out, arcEntry{path: clean, dir: true})
			continue
		}
		b, err := io.ReadAll(io.LimitReader(tr, maxArchiveTotal-total+1))
		if err != nil {
			return nil, fmt.Errorf("read tar entry %s: %w", clean, err)
		}
		total += int64(len(b))
		if total > maxArchiveTotal {
			return nil, errors.New("archive is too large to repack (over 1 GB)")
		}
		out = append(out, arcEntry{path: clean, data: b})
	}
	return out, nil
}

func writeZip(ents []arcEntry) ([]byte, error) {
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, e := range ents {
		if e.dir {
			if _, err := zw.Create(e.path + "/"); err != nil {
				return nil, err
			}
			continue
		}
		w, err := zw.Create(e.path)
		if err != nil {
			return nil, err
		}
		if _, err := w.Write(e.data); err != nil {
			return nil, err
		}
	}
	if err := zw.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

func writeTar(ents []arcEntry) ([]byte, error) {
	var buf bytes.Buffer
	tw := tar.NewWriter(&buf)
	for _, e := range ents {
		if e.dir {
			h := &tar.Header{Name: e.path + "/", Mode: 0o755, Typeflag: tar.TypeDir}
			if err := tw.WriteHeader(h); err != nil {
				return nil, err
			}
			continue
		}
		h := &tar.Header{Name: e.path, Mode: 0o644, Size: int64(len(e.data)), Typeflag: tar.TypeReg}
		if err := tw.WriteHeader(h); err != nil {
			return nil, err
		}
		if _, err := tw.Write(e.data); err != nil {
			return nil, err
		}
	}
	if err := tw.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}
