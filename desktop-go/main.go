package main

import (
	"embed"
	"fmt"
	"log"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	"droparc/desktop-go/internal/app"
	"droparc/desktop-go/internal/platform"
	"droparc/desktop-go/internal/store"
)

//go:embed all:frontend/dist
var assets embed.FS

type wailsEmitter struct {
	app     *application.App
	windows map[string]*application.WebviewWindow
}

func (w *wailsEmitter) Emit(name string, payload any) {
	w.app.Event.Emit(name, payload)
}

func (w *wailsEmitter) ShowWindow(name string) {
	if win, ok := w.windows[name]; ok && win != nil {
		win.Show()
		win.Focus()
	}
}

func (w *wailsEmitter) HideWindow(name string) {
	if win, ok := w.windows[name]; ok && win != nil {
		win.Hide()
	}
}

func (w *wailsEmitter) PickFile(filter string) (string, error) {
	dlg := w.app.Dialog.OpenFile().SetTitle("Choose a file for DropArc")
	switch filter {
	case "image":
		dlg.AddFilter("Images", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.tif;*.tiff;*.gif")
	case "pdf":
		dlg.AddFilter("PDF", "*.pdf")
	}
	return dlg.PromptForSingleSelection()
}

func main() {
	store.Log("=== DropArc (pure Go + Wails v3) starting ===")
	platform.SetHookLogger(store.Log)

	svc := app.NewService()
	defer svc.Shutdown()

	wailsApp := application.New(application.Options{
		Name:        "DropArc",
		Description: "Offline radial drag-and-drop file converter and toolkit",
		Services: []application.Service{
			application.NewService(svc),
		},
		Assets: application.AssetOptions{
			Handler: application.AssetFileServerFS(assets),
		},
		SingleInstance: &application.SingleInstanceOptions{
			UniqueID: "com.droparc.desktop",
		},
		Mac: application.MacOptions{
			ApplicationShouldTerminateAfterLastWindowClosed: false,
		},
	})

	mainWin := wailsApp.Window.NewWithOptions(application.WebviewWindowOptions{
		Title:          "DropArc",
		Width:          920,
		Height:         680,
		MinWidth:       720,
		MinHeight:      520,
		EnableFileDrop: true,
		URL:            "/",
	})

	const overlayW, overlayH = 520, 520
	overlayWin := wailsApp.Window.NewWithOptions(application.WebviewWindowOptions{
		Title:          "DropArc Overlay",
		Width:          overlayW,
		Height:         overlayH,
		Frameless:      true,
		AlwaysOnTop:    true,
		Hidden:         true,
		EnableFileDrop: true,
		URL:            "/?window=overlay#overlay",
	})

	toolWin := wailsApp.Window.NewWithOptions(application.WebviewWindowOptions{
		Title:          "DropArc Tool",
		Width:          980,
		Height:         700,
		Hidden:         true,
		EnableFileDrop: true,
		URL:            "/?window=tool#tool",
	})

	shelfWin := wailsApp.Window.NewWithOptions(application.WebviewWindowOptions{
		Title:          "DropArc Shelf",
		Width:          320,
		Height:         380,
		AlwaysOnTop:    true,
		Hidden:         true,
		EnableFileDrop: true,
		URL:            "/?window=shelf#shelf",
	})

	wins := map[string]*application.WebviewWindow{
		"main":    mainWin,
		"overlay": overlayWin,
		"tool":    toolWin,
		"shelf":   shelfWin,
	}
	svc.SetEmitter(&wailsEmitter{app: wailsApp, windows: wins})

	// System tray menu
	tray := wailsApp.SystemTray.New()
	menu := wailsApp.NewMenu()
	menu.Add("Open DropArc").OnClick(func(ctx *application.Context) {
		mainWin.Show()
		mainWin.Focus()
	})
	menu.Add("Float Shelf").OnClick(func(ctx *application.Context) {
		shelfWin.Show()
		shelfWin.Focus()
	})
	menu.Add("Test Radial Wheel").OnClick(func(ctx *application.Context) {
		svc.ShowTestWheel()
	})
	menu.AddSeparator()
	menu.Add("Quit").OnClick(func(ctx *application.Context) {
		wailsApp.Quit()
	})
	tray.SetMenu(menu)

	// Bridge global Shift / Ctrl drag hooks (zero CGo on Windows, locked OS thread).
	hookCh := make(chan platform.OverlayEvent, 32)
	go platform.StartOverlayHooks(hookCh)
	go func() {
		for ev := range hookCh {
			switch ev.Kind {
			case "show":
				x := int(ev.X) - overlayW/2
				y := int(ev.Y) - overlayH/2
				store.Log(fmt.Sprintf("[main] overlay show mode=%s at (%d,%d)", ev.Mode, x, y))
				overlayWin.SetPosition(x, y)
				overlayWin.Show()
				wailsApp.Event.Emit("overlay-reset", string(ev.Mode))
				platform.Nudge()
			case "toggle":
				store.Log("[main] overlay toggle mode")
				wailsApp.Event.Emit("overlay-toggle-mode", nil)
			case "cancel", "release":
				store.Log("[main] overlay " + ev.Kind)
				overlayWin.Hide()
				wailsApp.Event.Emit("overlay-reset", "convert")
			}
		}
	}()

	// Handle OS file drops into Shelf window
	shelfWin.OnWindowEvent(events.Common.WindowFilesDropped, func(e *application.WindowEvent) {
		paths := e.Context().DroppedFiles()
		store.Log(fmt.Sprintf("[shelf] WindowFilesDropped count=%d", len(paths)))
		if len(paths) > 0 {
			svc.ShelfAdd(paths)
		}
	})

	// Handle OS file drops into Overlay window
	overlayWin.OnWindowEvent(events.Common.WindowFilesDropped, func(e *application.WindowEvent) {
		paths := e.Context().DroppedFiles()
		store.Log(fmt.Sprintf("[overlay] WindowFilesDropped count=%d", len(paths)))
		if len(paths) > 0 {
			wailsApp.Event.Emit("droparc-overlay-drop", paths)
		}
	})

	if err := wailsApp.Run(); err != nil {
		store.Log("FATAL wailsApp.Run: " + err.Error())
		log.Fatal(err)
	}
}
