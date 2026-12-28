package engine

import (
	"bytes"
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"image/color"
	"image/jpeg"
	"image/png"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/klippa-app/go-pdfium"
	"github.com/klippa-app/go-pdfium/requests"
	"github.com/klippa-app/go-pdfium/webassembly"
	pdfcpuapi "github.com/pdfcpu/pdfcpu/pkg/api"
	"github.com/pdfcpu/pdfcpu/pkg/pdfcpu/model"
	"github.com/pdfcpu/pdfcpu/pkg/pdfcpu/types"
)

const (
	maxPDFBytes   = 256 * 1024 * 1024 // 256 MiB safety cap
	defaultPDFDPI = 150
	redactPDFDPI  = 180
)

type PdfPageSize struct {
	WidthPt  float64 `json:"width_pt"`
	HeightPt float64 `json:"height_pt"`
}

type PdfInfo struct {
	Pages int           `json:"pages"`
	Sizes []PdfPageSize `json:"sizes"`
}

type PdfRedactRect struct {
	Page int     `json:"page"` // 0-based page index
	X    float64 `json:"x"`    // normalized 0..1
	Y    float64 `json:"y"`
	W    float64 `json:"w"`
	H    float64 `json:"h"`
}

var (
	pdfPoolOnce sync.Once
	pdfPool     pdfium.Pool
	pdfPoolErr  error
)

func getPDFiumPool() (pdfium.Pool, error) {
	pdfPoolOnce.Do(func() {
		// Pure-Go WebAssembly backend via wazero: zero CGo, zero Poppler/external tools.
		pdfPool, pdfPoolErr = webassembly.Init(webassembly.Config{
			MinIdle:  1,
			MaxIdle:  1,
			MaxTotal: 2,
		})
	})
	return pdfPool, pdfPoolErr
}

func readPDFBytes(path string) ([]byte, error) {
	fi, err := os.Stat(path)
	if err != nil {
		return nil, fmt.Errorf("stat pdf: %w", err)
	}
	if fi.Size() == 0 {
		return nil, errors.New("pdf file is empty")
	}
	if fi.Size() > maxPDFBytes {
		return nil, fmt.Errorf("pdf exceeds %d MiB safety limit", maxPDFBytes/(1024*1024))
	}
	return os.ReadFile(path)
}

func GetPdfInfo(ctx context.Context, path string) (PdfInfo, error) {
	var info PdfInfo
	pool, err := getPDFiumPool()
	if err != nil {
		return info, fmt.Errorf("init pdfium wasm: %w", err)
	}
	data, err := readPDFBytes(path)
	if err != nil {
		return info, err
	}
	inst, err := pool.GetInstance(30 * time.Second)
	if err != nil {
		return info, fmt.Errorf("get pdfium instance: %w", err)
	}
	defer inst.Close()

	doc, err := inst.OpenDocument(&requests.OpenDocument{File: &data})
	if err != nil {
		return info, fmt.Errorf("open pdf: %w", err)
	}
	defer func() { _, _ = inst.FPDF_CloseDocument(&requests.FPDF_CloseDocument{Document: doc.Document}) }()

	pc, err := inst.FPDF_GetPageCount(&requests.FPDF_GetPageCount{Document: doc.Document})
	if err != nil {
		return info, fmt.Errorf("page count: %w", err)
	}
	info.Pages = pc.PageCount
	info.Sizes = make([]PdfPageSize, 0, pc.PageCount)
	for i := 0; i < pc.PageCount; i++ {
		if ctx.Err() != nil {
			return info, ctx.Err()
		}
		sz, err := inst.GetPageSize(&requests.GetPageSize{
			Page: requests.Page{ByIndex: &requests.PageByIndex{Document: doc.Document, Index: i}},
		})
		if err != nil {
			return info, fmt.Errorf("page %d size: %w", i+1, err)
		}
		info.Sizes = append(info.Sizes, PdfPageSize{WidthPt: sz.Width, HeightPt: sz.Height})
	}
	return info, nil
}

// PdfRenderPageDataURL renders a single 0-based page to a PNG data URL (for tool previews).
func PdfRenderPageDataURL(ctx context.Context, path string, pageIdx, dpi int) (string, error) {
	if dpi <= 0 {
		dpi = defaultPDFDPI
	}
	if dpi > 300 {
		dpi = 300
	}
	data, err := readPDFBytes(path)
	if err != nil {
		return "", err
	}
	pool, err := getPDFiumPool()
	if err != nil {
		return "", fmt.Errorf("init pdfium wasm: %w", err)
	}
	inst, err := pool.GetInstance(30 * time.Second)
	if err != nil {
		return "", fmt.Errorf("get pdfium instance: %w", err)
	}
	defer inst.Close()

	doc, err := inst.OpenDocument(&requests.OpenDocument{File: &data})
	if err != nil {
		return "", fmt.Errorf("open pdf: %w", err)
	}
	defer func() { _, _ = inst.FPDF_CloseDocument(&requests.FPDF_CloseDocument{Document: doc.Document}) }()

	if ctx.Err() != nil {
		return "", ctx.Err()
	}
	res, err := inst.RenderPageInDPI(&requests.RenderPageInDPI{
		DPI: dpi,
		Page: requests.Page{
			ByIndex: &requests.PageByIndex{Document: doc.Document, Index: pageIdx},
		},
	})
	if err != nil {
		return "", fmt.Errorf("render page %d: %w", pageIdx+1, err)
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, res.Result.Image); err != nil {
		return "", fmt.Errorf("encode png: %w", err)
	}
	return "data:image/png;base64," + base64.StdEncoding.EncodeToString(buf.Bytes()), nil
}

// PdfToImages renders every page of a PDF to PNG or JPG files beside the source PDF.
func PdfToImages(ctx context.Context, input, ext string, dpi int) ([]string, error) {
	if dpi <= 0 {
		dpi = defaultPDFDPI
	}
	ext = strings.TrimPrefix(strings.ToLower(ext), ".")
	if ext != "png" && ext != "jpg" && ext != "jpeg" {
		return nil, fmt.Errorf("unsupported pdf image target: %s", ext)
	}
	if ext == "jpeg" {
		ext = "jpg"
	}
	data, err := readPDFBytes(input)
	if err != nil {
		return nil, err
	}
	pool, err := getPDFiumPool()
	if err != nil {
		return nil, fmt.Errorf("init pdfium wasm: %w", err)
	}
	inst, err := pool.GetInstance(60 * time.Second)
	if err != nil {
		return nil, fmt.Errorf("get pdfium instance: %w", err)
	}
	defer inst.Close()

	doc, err := inst.OpenDocument(&requests.OpenDocument{File: &data})
	if err != nil {
		return nil, fmt.Errorf("open pdf: %w", err)
	}
	defer func() { _, _ = inst.FPDF_CloseDocument(&requests.FPDF_CloseDocument{Document: doc.Document}) }()

	pc, err := inst.FPDF_GetPageCount(&requests.FPDF_GetPageCount{Document: doc.Document})
	if err != nil {
		return nil, fmt.Errorf("page count: %w", err)
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	outs := make([]string, 0, pc.PageCount)
	for i := 0; i < pc.PageCount; i++ {
		if ctx.Err() != nil {
			return outs, ctx.Err()
		}
		res, err := inst.RenderPageInDPI(&requests.RenderPageInDPI{
			DPI:  dpi,
			Page: requests.Page{ByIndex: &requests.PageByIndex{Document: doc.Document, Index: i}},
		})
		if err != nil {
			return outs, fmt.Errorf("render page %d: %w", i+1, err)
		}
		b, outExt, err := EncodeImage(res.Result.Image, ext, 90)
		if err != nil {
			return outs, err
		}
		suffix := ""
		if pc.PageCount > 1 {
			suffix = fmt.Sprintf("_p%d", i+1)
		}
		outPath, err := WriteAtomicNoOverwrite(input, stem, suffix, outExt, b)
		if err != nil {
			return outs, err
		}
		outs = append(outs, outPath)
	}
	return outs, nil
}

// PdfExtractText extracts text from every page of a PDF to TXT or MD.
func PdfExtractText(ctx context.Context, input, ext string) (string, error) {
	ext = strings.TrimPrefix(strings.ToLower(ext), ".")
	if ext != "txt" && ext != "md" {
		return "", fmt.Errorf("unsupported pdf text target: %s", ext)
	}
	data, err := readPDFBytes(input)
	if err != nil {
		return "", err
	}
	pool, err := getPDFiumPool()
	if err != nil {
		return "", fmt.Errorf("init pdfium wasm: %w", err)
	}
	inst, err := pool.GetInstance(60 * time.Second)
	if err != nil {
		return "", fmt.Errorf("get pdfium instance: %w", err)
	}
	defer inst.Close()

	doc, err := inst.OpenDocument(&requests.OpenDocument{File: &data})
	if err != nil {
		return "", fmt.Errorf("open pdf: %w", err)
	}
	defer func() { _, _ = inst.FPDF_CloseDocument(&requests.FPDF_CloseDocument{Document: doc.Document}) }()

	pc, err := inst.FPDF_GetPageCount(&requests.FPDF_GetPageCount{Document: doc.Document})
	if err != nil {
		return "", fmt.Errorf("page count: %w", err)
	}
	var sb strings.Builder
	for i := 0; i < pc.PageCount; i++ {
		if ctx.Err() != nil {
			return "", ctx.Err()
		}
		txt, err := inst.GetPageText(&requests.GetPageText{
			Page: requests.Page{ByIndex: &requests.PageByIndex{Document: doc.Document, Index: i}},
		})
		if err != nil {
			return "", fmt.Errorf("extract page %d text: %w", i+1, err)
		}
		if i > 0 {
			if ext == "md" {
				sb.WriteString("\n\n---\n\n")
			} else {
				sb.WriteString("\n\n")
			}
		}
		if ext == "md" && pc.PageCount > 1 {
			fmt.Fprintf(&sb, "## Page %d\n\n", i+1)
		}
		sb.WriteString(strings.TrimSpace(txt.Text))
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "", ext, []byte(sb.String()))
}

// PdfExtractRawText returns concatenated extracted text across all pages (used by redaction verification tests).
func PdfExtractRawText(ctx context.Context, input string) (string, error) {
	data, err := readPDFBytes(input)
	if err != nil {
		return "", err
	}
	pool, err := getPDFiumPool()
	if err != nil {
		return "", fmt.Errorf("init pdfium wasm: %w", err)
	}
	inst, err := pool.GetInstance(60 * time.Second)
	if err != nil {
		return "", fmt.Errorf("get pdfium instance: %w", err)
	}
	defer inst.Close()

	doc, err := inst.OpenDocument(&requests.OpenDocument{File: &data})
	if err != nil {
		return "", fmt.Errorf("open pdf: %w", err)
	}
	defer func() { _, _ = inst.FPDF_CloseDocument(&requests.FPDF_CloseDocument{Document: doc.Document}) }()

	pc, err := inst.FPDF_GetPageCount(&requests.FPDF_GetPageCount{Document: doc.Document})
	if err != nil {
		return "", fmt.Errorf("page count: %w", err)
	}
	var sb strings.Builder
	for i := 0; i < pc.PageCount; i++ {
		if ctx.Err() != nil {
			return "", ctx.Err()
		}
		txt, err := inst.GetPageText(&requests.GetPageText{
			Page: requests.Page{ByIndex: &requests.PageByIndex{Document: doc.Document, Index: i}},
		})
		if err != nil {
			return "", fmt.Errorf("extract page %d text: %w", i+1, err)
		}
		sb.WriteString(txt.Text)
		sb.WriteByte('\n')
	}
	return sb.String(), nil
}

// PdfMerge combines multiple PDFs using pdfcpu (pure Go, Apache-2.0).
func PdfMerge(inputs []string) (string, error) {
	if len(inputs) < 2 {
		return "", errors.New("select at least 2 PDF files to merge")
	}
	stem := strings.TrimSuffix(filepath.Base(inputs[0]), filepath.Ext(inputs[0]))
	outPath, err := ReserveOutput(inputs[0], stem, "_merged", "pdf")
	if err != nil {
		return "", err
	}
	if err := pdfcpuapi.MergeCreateFile(inputs, outPath, false, model.NewDefaultConfiguration()); err != nil {
		_ = os.Remove(outPath)
		return "", fmt.Errorf("pdf merge: %w", err)
	}
	return outPath, nil
}

// PdfSplit splits a PDF into single-page PDFs inside a new folder beside the input.
func PdfSplit(input string) ([]string, error) {
	dir := filepath.Dir(input)
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	outDir := filepath.Join(dir, stem+"_pages")
	for n := 1; ; n++ {
		if _, err := os.Stat(outDir); errors.Is(err, os.ErrNotExist) {
			break
		}
		outDir = filepath.Join(dir, fmt.Sprintf("%s_pages (%d)", stem, n))
	}
	if err := os.MkdirAll(outDir, 0o755); err != nil {
		return nil, err
	}
	if err := pdfcpuapi.SplitFile(input, outDir, 1, model.NewDefaultConfiguration()); err != nil {
		return nil, fmt.Errorf("pdf split: %w", err)
	}
	ents, err := os.ReadDir(outDir)
	if err != nil {
		return nil, err
	}
	var outs []string
	for _, e := range ents {
		if !e.IsDir() && strings.HasSuffix(strings.ToLower(e.Name()), ".pdf") {
			outs = append(outs, filepath.Join(outDir, e.Name()))
		}
	}
	return outs, nil
}

// PdfRotate rotates selected 1-based pages (empty = all pages) by deg (90/180/270/-90).
func PdfRotate(input string, deg int, pages []string) (string, error) {
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	outPath, err := ReserveOutput(input, stem, "_rotated", "pdf")
	if err != nil {
		return "", err
	}
	if err := pdfcpuapi.RotateFile(input, outPath, deg, pages, model.NewDefaultConfiguration()); err != nil {
		_ = os.Remove(outPath)
		return "", fmt.Errorf("pdf rotate: %w", err)
	}
	return outPath, nil
}

// PdfReorder keeps and reorders 1-based pages into a new PDF.
func PdfReorder(input string, order []int) (string, error) {
	if len(order) == 0 {
		return "", errors.New("page order cannot be empty")
	}
	pages := make([]string, len(order))
	for i, p := range order {
		if p < 1 {
			return "", fmt.Errorf("invalid 1-based page index %d", p)
		}
		pages[i] = fmt.Sprintf("%d", p)
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	outPath, err := ReserveOutput(input, stem, "_reordered", "pdf")
	if err != nil {
		return "", err
	}
	if err := pdfcpuapi.CollectFile(input, outPath, pages, model.NewDefaultConfiguration()); err != nil {
		_ = os.Remove(outPath)
		return "", fmt.Errorf("pdf reorder: %w", err)
	}
	return outPath, nil
}

// PdfCropRatio crops every page using normalized left/bottom/right/top margins (0..0.45).
func PdfCropRatio(input string, left, top, right, bottom float64) (string, error) {
	if left < 0 || top < 0 || right < 0 || bottom < 0 || left+right >= 0.9 || top+bottom >= 0.9 {
		return "", errors.New("invalid crop margins")
	}
	// Apply relative crop box percentages via pdfcpu.
	boxDesc := fmt.Sprintf("dim:%d%% %d%%, pos:c", int((1-left-right)*100), int((1-top-bottom)*100))
	box, err := pdfcpuapi.Box(boxDesc, types.POINTS)
	if err != nil {
		return "", fmt.Errorf("crop box: %w", err)
	}
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	outPath, err := ReserveOutput(input, stem, "_cropped", "pdf")
	if err != nil {
		return "", err
	}
	if err := pdfcpuapi.CropFile(input, outPath, nil, box, model.NewDefaultConfiguration()); err != nil {
		_ = os.Remove(outPath)
		return "", fmt.Errorf("pdf crop: %w", err)
	}
	return outPath, nil
}

// PdfRedact permanently destroys redacted regions by rasterizing affected documents
// via PDFium WASM, painting opaque black over the redacted rectangles, and emitting
// a brand-new image-only PDF with zero surviving text objects or hidden streams.
func PdfRedact(ctx context.Context, input string, rects []PdfRedactRect) (string, error) {
	if len(rects) == 0 {
		return "", errors.New("draw at least one redaction box")
	}
	data, err := readPDFBytes(input)
	if err != nil {
		return "", err
	}
	pool, err := getPDFiumPool()
	if err != nil {
		return "", fmt.Errorf("init pdfium wasm: %w", err)
	}
	inst, err := pool.GetInstance(60 * time.Second)
	if err != nil {
		return "", fmt.Errorf("get pdfium instance: %w", err)
	}
	defer inst.Close()

	doc, err := inst.OpenDocument(&requests.OpenDocument{File: &data})
	if err != nil {
		return "", fmt.Errorf("open pdf: %w", err)
	}
	defer func() { _, _ = inst.FPDF_CloseDocument(&requests.FPDF_CloseDocument{Document: doc.Document}) }()

	pc, err := inst.FPDF_GetPageCount(&requests.FPDF_GetPageCount{Document: doc.Document})
	if err != nil {
		return "", fmt.Errorf("page count: %w", err)
	}
	pages := make([]pdfImagePage, 0, pc.PageCount)
	for i := 0; i < pc.PageCount; i++ {
		if ctx.Err() != nil {
			return "", ctx.Err()
		}
		sz, err := inst.GetPageSize(&requests.GetPageSize{
			Page: requests.Page{ByIndex: &requests.PageByIndex{Document: doc.Document, Index: i}},
		})
		if err != nil {
			return "", fmt.Errorf("page %d size: %w", i+1, err)
		}
		res, err := inst.RenderPageInDPI(&requests.RenderPageInDPI{
			DPI:  redactPDFDPI,
			Page: requests.Page{ByIndex: &requests.PageByIndex{Document: doc.Document, Index: i}},
		})
		if err != nil {
			return "", fmt.Errorf("render page %d: %w", i+1, err)
		}
		dst := toNRGBA(res.Result.Image)
		b := dst.Bounds()
		black := color.NRGBA{0, 0, 0, 255}
		for _, r := range rects {
			if r.Page != i {
				continue
			}
			x0 := int(r.X * float64(b.Dx()))
			y0 := int(r.Y * float64(b.Dy()))
			x1 := int((r.X + r.W) * float64(b.Dx()))
			y1 := int((r.Y + r.H) * float64(b.Dy()))
			if x0 < 0 {
				x0 = 0
			}
			if y0 < 0 {
				y0 = 0
			}
			if x1 > b.Dx() {
				x1 = b.Dx()
			}
			if y1 > b.Dy() {
				y1 = b.Dy()
			}
			for y := y0; y < y1; y++ {
				for x := x0; x < x1; x++ {
					dst.SetNRGBA(b.Min.X+x, b.Min.Y+y, black)
				}
			}
		}
		var jpgBuf bytes.Buffer
		if err := jpeg.Encode(&jpgBuf, dst, &jpeg.Options{Quality: 90}); err != nil {
			return "", fmt.Errorf("encode redacted page %d: %w", i+1, err)
		}
		pages = append(pages, pdfImagePage{
			WidthPt:  sz.Width,
			HeightPt: sz.Height,
			PxW:      b.Dx(),
			PxH:      b.Dy(),
			JPEG:     jpgBuf.Bytes(),
		})
	}
	pdfBytes := buildImageOnlyPDF(pages)
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "_redacted", "pdf", pdfBytes)
}

// ImageToPDF wraps a single decoded image into a minimal image-only PDF 1.4 file (zero CGo).
func ImageToPDF(input string) (string, error) {
	img, _, err := DecodeImage(input)
	if err != nil {
		return "", err
	}
	dst := toNRGBA(img)
	b := dst.Bounds()
	// Flatten alpha onto white before JPEG encoding.
	for y := b.Min.Y; y < b.Max.Y; y++ {
		for x := b.Min.X; x < b.Max.X; x++ {
			c := dst.NRGBAAt(x, y)
			if c.A < 255 {
				a := float64(c.A) / 255.0
				dst.SetNRGBA(x, y, color.NRGBA{
					R: uint8(float64(c.R)*a + 255*(1-a)),
					G: uint8(float64(c.G)*a + 255*(1-a)),
					B: uint8(float64(c.B)*a + 255*(1-a)),
					A: 255,
				})
			}
		}
	}
	var jpgBuf bytes.Buffer
	if err := jpeg.Encode(&jpgBuf, dst, &jpeg.Options{Quality: 92}); err != nil {
		return "", fmt.Errorf("jpeg encode for pdf: %w", err)
	}
	wPt := float64(b.Dx()) * 72.0 / 96.0
	hPt := float64(b.Dy()) * 72.0 / 96.0
	pdfBytes := buildImageOnlyPDF([]pdfImagePage{{
		WidthPt:  wPt,
		HeightPt: hPt,
		PxW:      b.Dx(),
		PxH:      b.Dy(),
		JPEG:     jpgBuf.Bytes(),
	}})
	stem := strings.TrimSuffix(filepath.Base(input), filepath.Ext(input))
	return WriteAtomicNoOverwrite(input, stem, "", "pdf", pdfBytes)
}

type pdfImagePage struct {
	WidthPt  float64
	HeightPt float64
	PxW      int
	PxH      int
	JPEG     []byte
}

// buildImageOnlyPDF constructs a valid PDF 1.4 containing only DCTDecode image XObjects
// and zero text objects, annotations, metadata, or JavaScript.
func buildImageOnlyPDF(pages []pdfImagePage) []byte {
	var buf bytes.Buffer
	buf.WriteString("%PDF-1.4\n%\xE2\xE3\xCF\xD3\n")
	offsets := []int{0}
	addObj := func(body []byte) int {
		offsets = append(offsets, buf.Len())
		id := len(offsets) - 1
		fmt.Fprintf(&buf, "%d 0 obj\n", id)
		buf.Write(body)
		if !bytes.HasSuffix(body, []byte("\n")) {
			buf.WriteByte('\n')
		}
		buf.WriteString("endobj\n")
		return id
	}

	// Reserve object IDs: 1=Catalog, 2=Pages; each page adds 3 objects (img, content, page).
	catalogID := 1
	pagesID := 2
	offsets = append(offsets, 0, 0) // placeholders
	pageIDs := make([]int, 0, len(pages))
	nextID := 3
	for _, p := range pages {
		imgID := nextID
		cntID := nextID + 1
		pgID := nextID + 2
		nextID += 3

		offsets = append(offsets, buf.Len())
		fmt.Fprintf(&buf, "%d 0 obj\n<< /Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length %d >>\nstream\n",
			imgID, p.PxW, p.PxH, len(p.JPEG))
		buf.Write(p.JPEG)
		buf.WriteString("\nendstream\nendobj\n")

		content := fmt.Sprintf("q %.2f 0 0 %.2f 0 0 cm /Im0 Do Q\n", p.WidthPt, p.HeightPt)
		offsets = append(offsets, buf.Len())
		fmt.Fprintf(&buf, "%d 0 obj\n<< /Length %d >>\nstream\n%sendstream\nendobj\n",
			cntID, len(content), content)

		offsets = append(offsets, buf.Len())
		fmt.Fprintf(&buf, "%d 0 obj\n<< /Type /Page /Parent %d 0 R /MediaBox [0 0 %.2f %.2f] /Resources << /XObject << /Im0 %d 0 R >> >> /Contents %d 0 R >>\nendobj\n",
			pgID, pagesID, p.WidthPt, p.HeightPt, imgID, cntID)
		pageIDs = append(pageIDs, pgID)
	}
	_ = addObj

	var kids strings.Builder
	for i, id := range pageIDs {
		if i > 0 {
			kids.WriteByte(' ')
		}
		fmt.Fprintf(&kids, "%d 0 R", id)
	}

	offsets[catalogID] = buf.Len()
	fmt.Fprintf(&buf, "%d 0 obj\n<< /Type /Catalog /Pages %d 0 R >>\nendobj\n", catalogID, pagesID)
	offsets[pagesID] = buf.Len()
	fmt.Fprintf(&buf, "%d 0 obj\n<< /Type /Pages /Kids [%s] /Count %d >>\nendobj\n", pagesID, kids.String(), len(pageIDs))

	xrefStart := buf.Len()
	fmt.Fprintf(&buf, "xref\n0 %d\n0000000000 65535 f \n", len(offsets))
	for i := 1; i < len(offsets); i++ {
		fmt.Fprintf(&buf, "%010d 00000 n \n", offsets[i])
	}
	fmt.Fprintf(&buf, "trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n", len(offsets), catalogID, xrefStart)
	return buf.Bytes()
}
