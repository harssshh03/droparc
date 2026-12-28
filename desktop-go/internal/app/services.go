package app

import (
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"

	"droparc/desktop-go/internal/engine"
	"droparc/desktop-go/internal/platform"
	"droparc/desktop-go/internal/store"
)

// PendingTool holds the payload for the single reusable "tool" window.
type PendingTool struct {
	Tool  string   `json:"tool"`
	Paths []string `json:"paths"`
}

// ConvertResult matches the frontend contract for convert_file.
type ConvertResult struct {
	Outputs []string `json:"outputs"`
	Engine  string   `json:"engine"`
	Lossy   bool     `json:"lossy"`
}

// EngineStatus matches apps/desktop/src/App.tsx EngineStatus.
type EngineStatus struct {
	ID          string   `json:"id"`
	Name        string   `json:"name"`
	Installed   bool     `json:"installed"`
	Path        *string  `json:"path"`
	InstallHint string   `json:"install_hint"`
	Unlocks     []string `json:"unlocks"`
}

// TargetsSummary matches apps/desktop/src/Overlay.tsx TargetsSummary.
type TargetsSummary struct {
	Targets    []string `json:"targets"`
	Lossy      []string `json:"lossy"`
	IsImage    bool     `json:"is_image"`
	TotalBytes int64    `json:"total_bytes"`
	Count      int      `json:"count"`
}

// EventEmitter abstracts Wails v3 event emission for headless tests.
type EventEmitter interface {
	Emit(name string, payload any)
	ShowWindow(name string)
	HideWindow(name string)
	PickFile(filter string) (string, error)
}

// Service implements all 50 DropArc commands as a Wails v3 service.
type Service struct {
	mu          sync.Mutex
	emitter     EventEmitter
	shelf       []string
	pendingTool *PendingTool
	ctx         context.Context
	cancel      context.CancelFunc
}

func NewService() *Service {
	ctx, cancel := context.WithCancel(context.Background())
	return &Service{
		ctx:    ctx,
		cancel: cancel,
	}
}

func (s *Service) SetEmitter(e EventEmitter) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.emitter = e
}

func (s *Service) Shutdown() {
	s.cancel()
}

func (s *Service) emit(name string, payload any) {
	s.mu.Lock()
	e := s.emitter
	s.mu.Unlock()
	if e != nil {
		e.Emit(name, payload)
	}
}

// --- 1–6: Registry, engines, conversion, undo ---

func (s *Service) RegistryInfo() []engine.RegistryEntry {
	return engine.Registry
}

func (s *Service) DetectEngines() []EngineStatus {
	builtin := "Built in (Pure Go, offline)"
	return []EngineStatus{
		{ID: "image", Name: "Images (Pure Go + webp)", Installed: true, Path: &builtin, InstallHint: "Zero external tools needed", Unlocks: []string{"PNG", "JPG", "WEBP", "BMP", "TIFF", "GIF", "PDF"}},
		{ID: "pdf", Name: "PDF (PDFium WASM + pdfcpu)", Installed: true, Path: &builtin, InstallHint: "Zero external tools needed", Unlocks: []string{"TXT", "MD", "PNG", "JPG", "Merge", "Split", "Rotate", "Redact"}},
		{ID: "doc", Name: "Documents (TXT / MD / HTML)", Installed: true, Path: &builtin, InstallHint: "Zero external tools needed", Unlocks: []string{"TXT", "MD", "HTML"}},
		{ID: "sheet", Name: "Spreadsheets (excelize v2)", Installed: true, Path: &builtin, InstallHint: "Zero external tools needed", Unlocks: []string{"XLSX", "CSV", "TSV"}},
		{ID: "subtitle", Name: "Subtitles (SRT / VTT / TXT)", Installed: true, Path: &builtin, InstallHint: "Zero external tools needed", Unlocks: []string{"SRT", "VTT", "TXT"}},
		{ID: "archive", Name: "Archives (ZIP / TAR / GZ)", Installed: true, Path: &builtin, InstallHint: "Zero external tools needed", Unlocks: []string{"ZIP", "TAR", "GZ"}},
	}
}

func (s *Service) TargetsFor(path string) []string {
	return engine.Targets(path)
}

func (s *Service) TargetsForMany(paths []string) TargetsSummary {
	targets := engine.SharedTargets(paths)
	lossy := make([]string, 0)
	isImg := len(paths) > 0
	var totalBytes int64
	for _, p := range paths {
		if !engine.IsImagePath(p) {
			isImg = false
		}
		if fi, err := os.Stat(p); err == nil {
			totalBytes += fi.Size()
		}
	}
	if len(paths) > 0 {
		for _, t := range targets {
			if engine.IsLossyConversion(paths[0], t) {
				lossy = append(lossy, t)
			}
		}
	}
	return TargetsSummary{
		Targets:    targets,
		Lossy:      lossy,
		IsImage:    isImg,
		TotalBytes: totalBytes,
		Count:      len(paths),
	}
}

func (s *Service) ConvertFile(path, target string) (res ConvertResult, err error) {
	store.Log(fmt.Sprintf("convert: %s -> %s", filepath.Base(path), target))
	outs, err := engine.ConvertFile(s.ctx, path, target)
	if err != nil {
		store.Log("convert error: " + err.Error())
		return res, err
	}
	entry := engine.EntryFor(engine.ExtOf(path))
	eng := "go"
	if entry != nil {
		eng = entry.Engine
	}
	for _, o := range outs {
		store.RecordHistory(path, "convert:"+target, o)
	}
	return ConvertResult{
		Outputs: outs,
		Engine:  eng,
		Lossy:   engine.IsLossyConversion(path, target),
	}, nil
}

func (s *Service) UndoOutputs(paths []string) (int, error) {
	removed := 0
	for _, p := range paths {
		if p == "" {
			continue
		}
		if err := os.Remove(p); err == nil {
			removed++
		}
	}
	return removed, nil
}

// --- 7–14: Image tools ---

func (s *Service) ToolCrop(input string, x, y, w, h int) (string, error) {
	out, err := engine.CropImage(input, x, y, w, h)
	if err != nil {
		store.Log("tool_crop error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:crop", out)
	}
	return out, err
}

func (s *Service) ToolAddBg(input, hexColor string, padding int) (string, error) {
	out, err := engine.AddBgImage(input, hexColor, padding)
	if err != nil {
		store.Log("tool_add_bg error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:add_bg", out)
	}
	return out, err
}

func (s *Service) ToolCompress(input string, quality int, targetBytes int64) (engine.CompressResult, error) {
	res, err := engine.CompressImage(input, quality, targetBytes)
	if err != nil {
		store.Log("tool_compress error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:compress", res.Path)
	}
	return res, err
}

func (s *Service) ToolReadMetadata(input string) ([]engine.MetaEntry, error) {
	return engine.ReadMetadata(input)
}

func (s *Service) ToolStripMetadata(input string) (string, error) {
	out, err := engine.StripMetadata(input)
	if err != nil {
		store.Log("tool_strip_metadata error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:strip_metadata", out)
	}
	return out, err
}

func (s *Service) ToolRedact(input string, rects []engine.RedactRect) (string, error) {
	out, err := engine.RedactImage(input, rects)
	if err != nil {
		store.Log("tool_redact error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:redact", out)
	}
	return out, err
}

func (s *Service) ToolEdit(input string, rotateDeg int, flipH, flipV bool, maxW, maxH int) (string, error) {
	out, err := engine.EditImage(input, rotateDeg, flipH, flipV, maxW, maxH)
	if err != nil {
		store.Log("tool_edit error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:edit", out)
	}
	return out, err
}

func (s *Service) ToolSaveAnnotated(input, dataURL string) (string, error) {
	out, err := engine.SaveAnnotated(input, dataURL)
	if err != nil {
		store.Log("tool_save_annotated error: " + err.Error())
	} else {
		store.RecordHistory(input, "tool:annotate", out)
	}
	return out, err
}

// --- 15–18: Tool window, file picker, preview ---

func (s *Service) GetPendingTool() *PendingTool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.pendingTool
}

func (s *Service) OpenToolWindow(tool string, paths []string) {
	store.Log(fmt.Sprintf("open_tool_window: tool=%s paths=%v", tool, paths))
	pt := &PendingTool{Tool: tool, Paths: paths}
	s.mu.Lock()
	s.pendingTool = pt
	e := s.emitter
	s.mu.Unlock()
	if e != nil {
		e.ShowWindow("tool")
		e.Emit("tool-load", pt)
	}
}

func (s *Service) PickFile(filter string) (string, error) {
	store.Log("pick_file: filter=" + filter)
	s.mu.Lock()
	e := s.emitter
	s.mu.Unlock()
	if e == nil {
		return "", errors.New("file picker unavailable")
	}
	return e.PickFile(filter)
}

func (s *Service) ReadImageDataURL(path string) (string, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	mime := "image/png"
	switch engine.ExtOf(path) {
	case "jpg", "jpeg":
		mime = "image/jpeg"
	case "webp":
		mime = "image/webp"
	case "gif":
		mime = "image/gif"
	case "bmp":
		mime = "image/bmp"
	case "tiff", "tif":
		mime = "image/tiff"
	}
	return "data:" + mime + ";base64," + base64.StdEncoding.EncodeToString(data), nil
}

// --- 19–26: PDF tools ---

func (s *Service) PdfInfo(path string) (engine.PdfInfo, error) {
	return engine.GetPdfInfo(s.ctx, path)
}

func (s *Service) PdfPreview(path string, pageIdx, dpi int) (string, error) {
	return engine.PdfRenderPageDataURL(s.ctx, path, pageIdx, dpi)
}

func (s *Service) PdfRotate(path string, deg int, pages []string) (string, error) {
	return engine.PdfRotate(path, deg, pages)
}

func (s *Service) PdfCrop(path string, left, top, right, bottom float64) (string, error) {
	return engine.PdfCropRatio(path, left, top, right, bottom)
}

func (s *Service) PdfReorder(path string, order []int) (string, error) {
	return engine.PdfReorder(path, order)
}

func (s *Service) PdfSplit(path string) ([]string, error) {
	return engine.PdfSplit(path)
}

func (s *Service) PdfMerge(paths []string) (string, error) {
	return engine.PdfMerge(paths)
}

func (s *Service) PdfRedact(path string, rects []engine.PdfRedactRect) (string, error) {
	out, err := engine.PdfRedact(s.ctx, path, rects)
	if err != nil {
		store.Log("pdf_redact error: " + err.Error())
	} else {
		store.RecordHistory(path, "pdf:redact", out)
	}
	return out, err
}

// --- 27–31: File actions ---

func (s *Service) OpenTerminal(path string) error {
	return platform.OpenTerminal(path)
}

func (s *Service) ActionCopyPath(paths []string) error {
	return platform.CopyText(strings.Join(paths, "\n"))
}

func (s *Service) ActionCopyFiles(paths []string) error {
	return platform.CopyFiles(paths)
}

func (s *Service) ActionShare(paths []string) error {
	return platform.ShareFiles(paths)
}

func (s *Service) ActionMoveFiles(paths []string, destDir string) ([]string, error) {
	return platform.MoveFiles(paths, destDir)
}

// --- 32–36: Shelf ---

func (s *Service) ShelfAdd(paths []string) []string {
	store.Log(fmt.Sprintf("shelf_add: count=%d", len(paths)))
	s.mu.Lock()
	for _, p := range paths {
		if p != "" && !slices.Contains(s.shelf, p) {
			s.shelf = append(s.shelf, p)
		}
	}
	out := slices.Clone(s.shelf)
	s.mu.Unlock()
	s.emit("shelf-update", out)
	return out
}

func (s *Service) ShelfGet() []string {
	s.mu.Lock()
	defer s.mu.Unlock()
	return slices.Clone(s.shelf)
}

func (s *Service) ShelfRemove(path string) []string {
	s.mu.Lock()
	s.shelf = slices.DeleteFunc(s.shelf, func(p string) bool { return p == path })
	out := slices.Clone(s.shelf)
	s.mu.Unlock()
	s.emit("shelf-update", out)
	return out
}

func (s *Service) ShelfClear() []string {
	s.mu.Lock()
	s.shelf = nil
	s.mu.Unlock()
	s.emit("shelf-update", []string{})
	return []string{}
}

func (s *Service) ShowShelf() {
	store.Log("show_shelf")
	s.mu.Lock()
	e := s.emitter
	s.mu.Unlock()
	if e != nil {
		e.ShowWindow("shelf")
	}
}

// --- 37–42: Settings & platform ---

func (s *Service) GetSettings() store.Settings {
	return store.LoadSettings()
}

func (s *Service) SaveSettings(next store.Settings) error {
	return store.SaveSettings(next)
}

func (s *Service) MacosAccessibilityOk() bool {
	return platform.AccessibilityOK()
}

func (s *Service) OpenAccessibilitySettings() error {
	return platform.OpenAccessibilitySettings()
}

func (s *Service) IsPackaged() bool {
	return true
}

func (s *Service) OpenStartupSettings() error {
	return platform.OpenStartupSettings()
}

// --- 43–50: Overlay & logs ---

func (s *Service) HideMain() {
	store.Log("hide_main")
	s.mu.Lock()
	e := s.emitter
	s.mu.Unlock()
	if e != nil {
		e.HideWindow("main")
	}
}

func (s *Service) OverlayEntered() {
	store.Log("[overlay] pointer entered overlay")
}

func (s *Service) OverlayBusy(busy bool) {
	store.Log(fmt.Sprintf("[overlay] busy=%v", busy))
}

func (s *Service) OverlayLog(msg string) {
	store.Log("[overlay] " + msg)
}

func (s *Service) ReadLogTail(maxLines int) string {
	if maxLines <= 0 {
		maxLines = 80
	}
	return store.ReadLogTail(maxLines)
}

func (s *Service) ShowTestWheel() {
	store.Log("show_test_wheel")
	s.mu.Lock()
	e := s.emitter
	s.mu.Unlock()
	if e != nil {
		e.ShowWindow("overlay")
		e.Emit("overlay-test", "sample.pdf")
	}
}

func (s *Service) LogLocation() string {
	return store.LogPath()
}

func (s *Service) HideOverlay() {
	store.Log("hide_overlay")
	s.mu.Lock()
	e := s.emitter
	s.mu.Unlock()
	if e != nil {
		e.HideWindow("overlay")
		e.Emit("overlay-reset", "convert")
	}
}
