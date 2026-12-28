package engine

import (
	"encoding/base64"
	"errors"
	"fmt"
	"image"
	"image/color"
	"math"
	"path/filepath"
	"strconv"
	"strings"
)

// AddBgImage composites an image onto a solid hex background color (e.g. "#FFFFFF") with optional padding.
func AddBgImage(input, hexColor string, padding int) (string, error) {
	if padding < 0 {
		padding = 0
	}
	if padding > 2000 {
		return "", errors.New("padding exceeds 2000px limit")
	}
	bg, err := parseHexColor(hexColor)
	if err != nil {
		return "", err
	}
	src, ext, err := DecodeImage(input)
	if err != nil {
		return "", err
	}
	s := toNRGBA(src)
	sb := s.Bounds()
	w, h := sb.Dx()+padding*2, sb.Dy()+padding*2
	dst := image.NewNRGBA(image.Rect(0, 0, w, h))
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			dst.SetNRGBA(x, y, bg)
		}
	}
	for y := 0; y < sb.Dy(); y++ {
		for x := 0; x < sb.Dx(); x++ {
			c := s.NRGBAAt(sb.Min.X+x, sb.Min.Y+y)
			a := float64(c.A) / 255.0
			dst.SetNRGBA(padding+x, padding+y, color.NRGBA{
				R: uint8(math.Round(float64(c.R)*a + float64(bg.R)*(1-a))),
				G: uint8(math.Round(float64(c.G)*a + float64(bg.G)*(1-a))),
				B: uint8(math.Round(float64(c.B)*a + float64(bg.B)*(1-a))),
				A: 255,
			})
		}
	}
	b, finalExt, err := EncodeImage(dst, ext, 92)
	if err != nil {
		return "", err
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "_bg", finalExt, b)
}

// EditImage applies basic pure-Go rotation (90/180/270), horizontal/vertical flip, and resize.
func EditImage(input string, rotateDeg int, flipH, flipV bool, maxW, maxH int) (string, error) {
	src, ext, err := DecodeImage(input)
	if err != nil {
		return "", err
	}
	img := toNRGBA(src)
	switch ((rotateDeg % 360) + 360) % 360 {
	case 90:
		img = rotate90(img)
	case 180:
		img = rotate90(rotate90(img))
	case 270:
		img = rotate90(rotate90(rotate90(img)))
	case 0:
	default:
		return "", fmt.Errorf("unsupported rotate angle %d (use 0, 90, 180, 270)", rotateDeg)
	}
	if flipH {
		b := img.Bounds()
		out := image.NewNRGBA(b)
		for y := 0; y < b.Dy(); y++ {
			for x := 0; x < b.Dx(); x++ {
				out.SetNRGBA(b.Dx()-1-x, y, img.NRGBAAt(x, y))
			}
		}
		img = out
	}
	if flipV {
		b := img.Bounds()
		out := image.NewNRGBA(b)
		for y := 0; y < b.Dy(); y++ {
			for x := 0; x < b.Dx(); x++ {
				out.SetNRGBA(x, b.Dy()-1-y, img.NRGBAAt(x, y))
			}
		}
		img = out
	}
	if maxW > 0 || maxH > 0 {
		img = resizeNearest(img, maxW, maxH)
	}
	b, finalExt, err := EncodeImage(img, ext, 92)
	if err != nil {
		return "", err
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "_edited", finalExt, b)
}

// StripMetadata re-encodes the image pixels cleanly without copying EXIF/IPTC/tEXt/XMP chunks.
func StripMetadata(input string) (string, error) {
	src, ext, err := DecodeImage(input)
	if err != nil {
		return "", err
	}
	b, finalExt, err := EncodeImage(toNRGBA(src), ext, 92)
	if err != nil {
		return "", err
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "_clean", finalExt, b)
}

// SaveAnnotated decodes a data URL (PNG/JPG/WebP) produced by the Annotate canvas and writes it safely.
func SaveAnnotated(input, dataURL string) (string, error) {
	idx := strings.Index(dataURL, ",")
	if idx < 0 {
		return "", errors.New("invalid data URL")
	}
	raw, err := base64.StdEncoding.DecodeString(dataURL[idx+1:])
	if err != nil {
		return "", fmt.Errorf("decode annotated image: %w", err)
	}
	ext := "png"
	if strings.Contains(dataURL[:idx], "image/jpeg") {
		ext = "jpg"
	} else if strings.Contains(dataURL[:idx], "image/webp") {
		ext = "webp"
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "_annotated", ext, raw)
}

func parseHexColor(s string) (color.NRGBA, error) {
	h := strings.TrimPrefix(strings.TrimSpace(s), "#")
	if len(h) == 3 {
		h = string([]byte{h[0], h[0], h[1], h[1], h[2], h[2]})
	}
	if len(h) != 6 {
		return color.NRGBA{}, fmt.Errorf("invalid hex color %q", s)
	}
	v, err := strconv.ParseUint(h, 16, 32)
	if err != nil {
		return color.NRGBA{}, fmt.Errorf("invalid hex color %q: %w", s, err)
	}
	return color.NRGBA{R: uint8(v >> 16), G: uint8(v >> 8), B: uint8(v), A: 255}, nil
}

func rotate90(src *image.NRGBA) *image.NRGBA {
	b := src.Bounds()
	dst := image.NewNRGBA(image.Rect(0, 0, b.Dy(), b.Dx()))
	for y := 0; y < b.Dy(); y++ {
		for x := 0; x < b.Dx(); x++ {
			dst.SetNRGBA(b.Dy()-1-y, x, src.NRGBAAt(x, y))
		}
	}
	return dst
}

func resizeNearest(src *image.NRGBA, maxW, maxH int) *image.NRGBA {
	b := src.Bounds()
	w, h := b.Dx(), b.Dy()
	scale := 1.0
	if maxW > 0 && float64(maxW)/float64(w) < scale {
		scale = float64(maxW) / float64(w)
	}
	if maxH > 0 && float64(maxH)/float64(h) < scale {
		scale = float64(maxH) / float64(h)
	}
	if scale >= 1.0 {
		return src
	}
	nw := int(math.Max(1, math.Round(float64(w)*scale)))
	nh := int(math.Max(1, math.Round(float64(h)*scale)))
	dst := image.NewNRGBA(image.Rect(0, 0, nw, nh))
	for y := 0; y < nh; y++ {
		sy := int(float64(y) / scale)
		if sy >= h {
			sy = h - 1
		}
		for x := 0; x < nw; x++ {
			sx := int(float64(x) / scale)
			if sx >= w {
				sx = w - 1
			}
			dst.SetNRGBA(x, y, src.NRGBAAt(sx, sy))
		}
	}
	return dst
}
