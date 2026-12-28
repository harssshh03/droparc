package engine

import (
	"bytes"
	"context"
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func writeTempFile(t *testing.T, dir, name string, data []byte) string {
	t.Helper()
	p := filepath.Join(dir, name)
	if err := os.WriteFile(p, data, 0o644); err != nil {
		t.Fatalf("write %s: %v", p, err)
	}
	return p
}

func makeSamplePNG(t *testing.T, w, h int, c color.NRGBA) []byte {
	t.Helper()
	img := image.NewNRGBA(image.Rect(0, 0, w, h))
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			img.SetNRGBA(x, y, c)
		}
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		t.Fatalf("encode png: %v", err)
	}
	return buf.Bytes()
}

func TestSafeLocalPathBlocksTraversal(t *testing.T) {
	dir := t.TempDir()
	ok := writeTempFile(t, dir, "ok.png", []byte("x"))
	if got, valid := SafeLocalPath(dir, "ok.png"); !valid || got != ok {
		t.Fatalf("expected valid path %q, got %q (%v)", ok, got, valid)
	}
	badInputs := []string{
		"../secret.txt",
		"..%2Fsecret.txt",
		"/etc/passwd",
		"C:\\Windows\\win.ini",
		"https://example.com/a.png",
		"data:image/png;base64,AAA",
		"foo\x00bar.png",
	}
	for _, raw := range badInputs {
		if got, valid := SafeLocalPath(dir, raw); valid {
			t.Fatalf("expected traversal rejection for %q, got %q", raw, got)
		}
	}
}

func TestArchiveGoodEmptyCorruptUnicode(t *testing.T) {
	dir := t.TempDir()
	// Empty file fails cleanly
	empty := writeTempFile(t, dir, "empty.zip", nil)
	if _, err := ConvertArchive(empty, "tar"); err == nil {
		t.Fatal("expected error for empty zip")
	}
	// Corrupt file fails cleanly
	corrupt := writeTempFile(t, dir, "bad.zip", []byte("not a zip archive"))
	if _, err := ConvertArchive(corrupt, "tar"); err == nil {
		t.Fatal("expected error for corrupt zip")
	}
	// Unicode filename round-trip through tar -> zip
	srcTar, err := writeTar([]arcEntry{{path: "नमस्ते.txt", data: []byte("hello world")}})
	if err != nil {
		t.Fatalf("writeTar: %v", err)
	}
	pTar := writeTempFile(t, dir, "आर्काइव_test.tar", srcTar)
	outZip, err := ConvertArchive(pTar, "zip")
	if err != nil {
		t.Fatalf("tar->zip failed: %v", err)
	}
	fi, err := os.Stat(outZip)
	if err != nil || fi.Size() == 0 {
		t.Fatalf("expected non-empty output zip, got err=%v", err)
	}
}

func TestSubtitleGoodEmptyCorrupt(t *testing.T) {
	dir := t.TempDir()
	empty := writeTempFile(t, dir, "empty.srt", nil)
	if _, err := ConvertSubtitle(empty, "vtt"); err == nil {
		t.Fatal("expected error for empty srt")
	}
	corrupt := writeTempFile(t, dir, "corrupt.srt", []byte("just garbage text"))
	if _, err := ConvertSubtitle(corrupt, "vtt"); err == nil {
		t.Fatal("expected error for corrupt srt")
	}
	good := writeTempFile(t, dir, "सब्स्क्रिप्शन.srt", []byte("1\n00:00:01,000 --> 00:00:03,500\nHello DropArc\n"))
	outVTT, err := ConvertSubtitle(good, "vtt")
	if err != nil {
		t.Fatalf("srt->vtt failed: %v", err)
	}
	b, _ := os.ReadFile(outVTT)
	if !strings.HasPrefix(string(b), "WEBVTT") || !strings.Contains(string(b), "00:00:01.000") {
		t.Fatalf("unexpected vtt output:\n%s", string(b))
	}
}

func TestSheetCSVToXLSXAndBack(t *testing.T) {
	dir := t.TempDir()
	csvPath := writeTempFile(t, dir, "डेटा.csv", []byte("name,value\nDropArc,42\nGo,100\n"))
	xlsxOuts, err := ConvertSheet(csvPath, "xlsx")
	if err != nil || len(xlsxOuts) != 1 {
		t.Fatalf("csv->xlsx failed: outs=%v err=%v", xlsxOuts, err)
	}
	tsvOuts, err := ConvertSheet(xlsxOuts[0], "tsv")
	if err != nil || len(tsvOuts) != 1 {
		t.Fatalf("xlsx->tsv failed: outs=%v err=%v", tsvOuts, err)
	}
	b, _ := os.ReadFile(tsvOuts[0])
	if !strings.Contains(string(b), "DropArc\t42") {
		t.Fatalf("unexpected tsv:\n%s", string(b))
	}
}

func TestDocConversionsAndEmptyReject(t *testing.T) {
	dir := t.TempDir()
	empty := writeTempFile(t, dir, "empty.md", nil)
	if _, err := ConvertDoc(empty, "html"); err == nil {
		t.Fatal("expected error for empty md")
	}
	md := writeTempFile(t, dir, "notes.md", []byte("# Title\n\n- item one\n"))
	htmlOut, err := ConvertDoc(md, "html")
	if err != nil {
		t.Fatalf("md->html failed: %v", err)
	}
	b, _ := os.ReadFile(htmlOut)
	if !strings.Contains(string(b), "<h1>Title</h1>") {
		t.Fatalf("unexpected html:\n%s", string(b))
	}
}

func TestImageToolsNeverOverwriteAndLargeImage(t *testing.T) {
	dir := t.TempDir()
	p := writeTempFile(t, dir, "sample.png", makeSamplePNG(t, 1200, 800, color.NRGBA{244, 87, 63, 255}))
	out1, err := CropImage(p, 10, 10, 400, 300)
	if err != nil {
		t.Fatalf("crop 1: %v", err)
	}
	out2, err := CropImage(p, 10, 10, 400, 300)
	if err != nil {
		t.Fatalf("crop 2: %v", err)
	}
	if out1 == out2 {
		t.Fatalf("ReserveOutput overwrote existing file: %q", out1)
	}
	pdfOut, err := ImageToPDF(p)
	if err != nil {
		t.Fatalf("ImageToPDF: %v", err)
	}
	b, _ := os.ReadFile(pdfOut)
	if !bytes.HasPrefix(b, []byte("%PDF-1.4")) {
		t.Fatalf("invalid PDF header")
	}
}

func TestPdfRedactionRemovesExtractableText(t *testing.T) {
	// Build a minimal real PDF containing searchable plain text "SECRET-TOKEN-9876".
	secret := "SECRET-TOKEN-9876"
	stream := "BT /F1 18 Tf 72 720 Td (" + secret + ") Tj ET\n"
	var pdf bytes.Buffer
	pdf.WriteString("%PDF-1.4\n")
	offsets := []int{0}
	obj := func(s string) {
		offsets = append(offsets, pdf.Len())
		pdf.WriteString(s)
	}
	obj("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")
	obj("2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n")
	obj("3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n")
	obj("4 0 obj\n<< /Length " + itoa(len(stream)) + " >>\nstream\n" + stream + "endstream\nendobj\n")
	obj("5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n")
	xref := pdf.Len()
	pdf.WriteString("xref\n0 6\n0000000000 65535 f \n")
	for i := 1; i < len(offsets); i++ {
		pdf.WriteString(pad10(offsets[i]) + " 00000 n \n")
	}
	pdf.WriteString("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n" + itoa(xref) + "\n%%EOF\n")

	dir := t.TempDir()
	inPDF := writeTempFile(t, dir, "secret_doc.pdf", pdf.Bytes())
	ctx := context.Background()

	before, err := PdfExtractRawText(ctx, inPDF)
	if err != nil {
		t.Fatalf("PdfExtractRawText before redact: %v", err)
	}
	if !strings.Contains(before, secret) {
		t.Fatalf("expected secret text before redaction, got %q", before)
	}

	outPDF, err := PdfRedact(ctx, inPDF, []PdfRedactRect{{Page: 0, X: 0.05, Y: 0.05, W: 0.9, H: 0.2}})
	if err != nil {
		t.Fatalf("PdfRedact failed: %v", err)
	}

	after, err := PdfExtractRawText(ctx, outPDF)
	if err != nil {
		t.Fatalf("PdfExtractRawText after redact: %v", err)
	}
	if strings.Contains(after, secret) {
		t.Fatalf("CRITICAL: redacted secret still extractable from %s: %q", outPDF, after)
	}
	rawBytes, _ := os.ReadFile(outPDF)
	if bytes.Contains(rawBytes, []byte(secret)) {
		t.Fatalf("CRITICAL: redacted secret still present in raw PDF bytes of %s", outPDF)
	}
}

func itoa(n int) string {
	if n == 0 {
		return "0"
	}
	var buf [20]byte
	i := len(buf)
	for n > 0 {
		i--
		buf[i] = byte('0' + n%10)
		n /= 10
	}
	return string(buf[i:])
}

func pad10(n int) string {
	s := itoa(n)
	for len(s) < 10 {
		s = "0" + s
	}
	return s
}
