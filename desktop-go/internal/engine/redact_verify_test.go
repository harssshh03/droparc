package engine_test

import (
	"bytes"
	"context"
	"encoding/json"
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
	"testing"
	"time"

	"droparc/desktop-go/internal/bridge"
)

// TestImageRedactionDestroysPixels verifies that solid-box redaction via droparc-engine
// permanently overwrites pixel values to opaque black and leaves the original untouched.
func TestImageRedactionDestroysPixels(t *testing.T) {
	bin, err := bridge.LocateBinary()
	if err != nil {
		t.Skipf("droparc-engine not present (%v); run fetch-engine first", err)
	}
	dir := t.TempDir()
	src := filepath.Join(dir, "secret_é.png")
	img := image.NewNRGBA(image.Rect(0, 0, 80, 60))
	for y := 0; y < 60; y++ {
		for x := 0; x < 80; x++ {
			img.SetNRGBA(x, y, color.NRGBA{R: 220, G: 40, B: 80, A: 255})
		}
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(src, buf.Bytes(), 0o600); err != nil {
		t.Fatal(err)
	}

	cli := bridge.New(bin)
	defer cli.Close()

	x, y, w, h := 0, 0, 40, 30
	raw, err := cli.Call(context.Background(), bridge.Request{
		Op: "img_redact", Input: src, Mode: "solid", X: &x, Y: &y, W: &w, H: &h,
	}, 30*time.Second, nil)
	if err != nil {
		t.Fatalf("img_redact failed: %v", err)
	}
	var outPath string
	if err := json.Unmarshal(raw, &outPath); err != nil {
		t.Fatalf("decode outPath: %v", err)
	}

	outFile, err := os.Open(outPath)
	if err != nil {
		t.Fatal(err)
	}
	defer outFile.Close()
	outImg, err := png.Decode(outFile)
	if err != nil {
		t.Fatal(err)
	}

	// Redacted region must be pure opaque black (pixel data permanently destroyed)
	r, g, b, _ := outImg.At(10, 10).RGBA()
	if r != 0 || g != 0 || b != 0 {
		t.Fatalf("redacted pixel not destroyed: got RGB (%d,%d,%d)", r, g, b)
	}
	// Outside region must be preserved
	r2, _, _, _ := outImg.At(60, 45).RGBA()
	if r2 == 0 {
		t.Fatalf("unredacted pixel unexpectedly zeroed")
	}
	// Original file must remain intact
	if _, err := os.Stat(src); err != nil {
		t.Fatalf("original file missing: %v", err)
	}
}
