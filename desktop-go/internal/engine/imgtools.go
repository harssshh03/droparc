package engine

import (
	"bytes"
	"encoding/binary"
	"errors"
	"fmt"
	"image"
	"image/color"
	"image/draw"
	"image/gif"
	"image/jpeg"
	"image/png"
	"math"
	"os"
	"path/filepath"
	"strings"

	"github.com/gen2brain/webp"
	"golang.org/x/image/bmp"
	"golang.org/x/image/tiff"
)

func DecodeImage(path string) (image.Image, string, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil, "", fmt.Errorf("read image: %w", err)
	}
	ext := ExtOf(path)
	if ext == "webp" {
		img, err := webp.Decode(bytes.NewReader(b))
		return img, "webp", err
	}
	img, fmtName, err := image.Decode(bytes.NewReader(b))
	if err != nil {
		return nil, "", fmt.Errorf("decode image: %w", err)
	}
	return img, fmtName, nil
}

func EncodeImage(img image.Image, ext string, quality int) ([]byte, string, error) {
	var buf bytes.Buffer
	e := CanonExt(ext)
	if quality <= 0 || quality > 100 {
		quality = 90
	}
	switch e {
	case "jpg":
		err := jpeg.Encode(&buf, img, &jpeg.Options{Quality: quality})
		return buf.Bytes(), "jpg", err
	case "webp":
		err := webp.Encode(&buf, img, webp.Options{Quality: quality})
		return buf.Bytes(), "webp", err
	case "bmp":
		err := bmp.Encode(&buf, img)
		return buf.Bytes(), "bmp", err
	case "tiff":
		err := tiff.Encode(&buf, img, nil)
		return buf.Bytes(), "tiff", err
	case "gif":
		err := gif.Encode(&buf, img, nil)
		return buf.Bytes(), "gif", err
	default:
		err := png.Encode(&buf, img)
		return buf.Bytes(), "png", err
	}
}

func toNRGBA(src image.Image) *image.NRGBA {
	b := src.Bounds()
	dst := image.NewNRGBA(image.Rect(0, 0, b.Dx(), b.Dy()))
	draw.Draw(dst, dst.Bounds(), src, b.Min, draw.Src)
	return dst
}

func CropImage(input string, x, y, w, h int) (string, error) {
	img, _, err := DecodeImage(input)
	if err != nil {
		return "", err
	}
	src := toNRGBA(img)
	sb := src.Bounds()
	if x < 0 || y < 0 || x >= sb.Dx() || y >= sb.Dy() || w <= 0 || h <= 0 {
		return "", errors.New("crop rectangle is outside image bounds")
	}
	if x+w > sb.Dx() {
		w = sb.Dx() - x
	}
	if y+h > sb.Dy() {
		h = sb.Dy() - y
	}
	dst := image.NewNRGBA(image.Rect(0, 0, w, h))
	draw.Draw(dst, dst.Bounds(), src, image.Pt(x, y), draw.Src)
	bytesOut, outExt, err := EncodeImage(dst, ExtOf(input), 92)
	if err != nil {
		return "", err
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, " Cropped", outExt, bytesOut)
}

type RedactRect struct {
	X    int    `json:"x"`
	Y    int    `json:"y"`
	W    int    `json:"w"`
	H    int    `json:"h"`
	Mode string `json:"mode"` // "solid" | "pixelate" | "blur"
}

// RedactImage permanently destroys pixels in each rect and re-encodes fresh pixels (no metadata/thumbnails).
func RedactImage(input string, rects []RedactRect) (string, error) {
	if len(rects) == 0 {
		return "", errors.New("no redaction regions provided")
	}
	img, _, err := DecodeImage(input)
	if err != nil {
		return "", err
	}
	dst := toNRGBA(img)
	b := dst.Bounds()
	for _, r := range rects {
		x0 := max(0, min(r.X, b.Dx()))
		y0 := max(0, min(r.Y, b.Dy()))
		x1 := max(x0, min(r.X+r.W, b.Dx()))
		y1 := max(y0, min(r.Y+r.H, b.Dy()))
		if r.Mode == "pixelate" || r.Mode == "blur" {
			block := 14
			if r.Mode == "blur" {
				block = 10
			}
			for by := y0; by < y1; by += block {
				bh := min(block, y1-by)
				for bx := x0; bx < x1; bx += block {
					bw := min(block, x1-bx)
					var sr, sg, sb, sa, cnt uint64
					for yy := by; yy < by+bh; yy++ {
						for xx := bx; xx < bx+bw; xx++ {
							c := dst.NRGBAAt(xx, yy)
							sr += uint64(c.R)
							sg += uint64(c.G)
							sb += uint64(c.B)
							sa += uint64(c.A)
							cnt++
						}
					}
					if cnt == 0 {
						continue
					}
					avg := color.NRGBA{R: uint8(sr / cnt), G: uint8(sg / cnt), B: uint8(sb / cnt), A: uint8(sa / cnt)}
					for yy := by; yy < by+bh; yy++ {
						for xx := bx; xx < bx+bw; xx++ {
							dst.SetNRGBA(xx, yy, avg)
						}
					}
				}
			}
		} else {
			black := color.NRGBA{R: 0, G: 0, B: 0, A: 255}
			for yy := y0; yy < y1; yy++ {
				for xx := x0; xx < x1; xx++ {
					dst.SetNRGBA(xx, yy, black)
				}
			}
		}
	}
	bytesOut, outExt, err := EncodeImage(dst, ExtOf(input), 92)
	if err != nil {
		return "", err
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, " Redacted", outExt, bytesOut)
}

type CompressResult struct {
	Path         string  `json:"path"`
	BeforeBytes  int64   `json:"before_bytes"`
	AfterBytes   int64   `json:"after_bytes"`
	SavedPercent float32 `json:"saved_percent"`
}

func CompressImage(input string, quality int, targetBytes int64) (CompressResult, error) {
	orig, err := os.ReadFile(input)
	if err != nil {
		return CompressResult{}, fmt.Errorf("read image: %w", err)
	}
	before := int64(len(orig))
	img, _, err := DecodeImage(input)
	if err != nil {
		return CompressResult{}, err
	}
	ext := ExtOf(input)
	if ext != "png" && ext != "webp" {
		ext = "jpg"
	}
	var best []byte
	if targetBytes > 0 && (ext == "jpg" || ext == "webp") {
		lo, hi := 15, 95
		for lo <= hi {
			mid := (lo + hi) / 2
			cand, _, err := EncodeImage(img, ext, mid)
			if err != nil {
				return CompressResult{}, err
			}
			if int64(len(cand)) <= targetBytes {
				best = cand
				lo = mid + 1
			} else {
				hi = mid - 1
			}
		}
		if len(best) == 0 {
			best, _, err = EncodeImage(img, ext, 15)
			if err != nil {
				return CompressResult{}, err
			}
		}
	} else {
		best, _, err = EncodeImage(img, ext, quality)
		if err != nil {
			return CompressResult{}, err
		}
	}
	after := int64(len(best))
	if after >= before {
		return CompressResult{}, fmt.Errorf("already compact: %d bytes would not be smaller than %d bytes", after, before)
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	out, err := WriteAtomicNoOverwrite(input, stem, " Compressed", ext, best)
	if err != nil {
		return CompressResult{}, err
	}
	pct := float32(math.Round(float64(before-after)/float64(max(1, before))*1000) / 10)
	return CompressResult{Path: out, BeforeBytes: before, AfterBytes: after, SavedPercent: pct}, nil
}

type MetaEntry struct {
	Key   string `json:"key"`
	Value string `json:"value"`
}

func ReadMetadata(input string) ([]MetaEntry, error) {
	b, err := os.ReadFile(input)
	if err != nil {
		return nil, err
	}
	out := []MetaEntry{{Key: "File size", Value: fmt.Sprintf("%d bytes", len(b))}}
	if img, _, err := image.DecodeConfig(bytes.NewReader(b)); err == nil {
		out = append([]MetaEntry{{Key: "Dimensions", Value: fmt.Sprintf("%d × %d px", img.Width, img.Height)}}, out...)
	}
	// PNG chunks
	if len(b) > 8 && bytes.Equal(b[:8], []byte{0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A}) {
		for i := 8; i+8 <= len(b); {
			n := int(binary.BigEndian.Uint32(b[i : i+4]))
			ctype := string(b[i+4 : i+8])
			if i+12+n > len(b) {
				break
			}
			if ctype == "tEXt" || ctype == "iTXt" || ctype == "zTXt" || ctype == "eXIf" || ctype == "pHYs" {
				out = append(out, MetaEntry{Key: "PNG:" + ctype, Value: fmt.Sprintf("%d bytes", n)})
			}
			i += 12 + n
		}
	}
	return out, nil
}
