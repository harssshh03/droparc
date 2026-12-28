//go:build windows

package platform

import (
	"fmt"
	"runtime"
	"sync/atomic"
	"syscall"
	"unsafe"

	"golang.org/x/sys/windows"
)

// Unique dwExtraInfo tag on our synthetic SendInput nudge so we NEVER drop
// Precision Touchpad / tap-and-drag events that set LLMHF_INJECTED.
const slingExtraInfo uintptr = 0x534C494E

type Mode string

const (
	ModeConvert Mode = "convert" // Shift
	ModeActions Mode = "actions" // Ctrl (editing + file actions)
)

type OverlayEvent struct {
	Kind string // "show" | "toggle" | "cancel" | "release"
	X, Y int32
	Mode Mode
}

var (
	user32              = windows.NewLazySystemDLL("user32.dll")
	procSetWindowsHook  = user32.NewProc("SetWindowsHookExW")
	procUnhookWindows   = user32.NewProc("UnhookWindowsHookEx")
	procCallNextHook    = user32.NewProc("CallNextHookEx")
	procWindowFromPoint = user32.NewProc("WindowFromPoint")
	procGetAncestor     = user32.NewProc("GetAncestor")
	procGetClassNameW   = user32.NewProc("GetClassNameW")
	procSendInput       = user32.NewProc("SendInput")
	procGetMessageW     = user32.NewProc("GetMessageW")
	procTranslateMsg    = user32.NewProc("TranslateMessage")
	procDispatchMsg     = user32.NewProc("DispatchMessageW")
	procSetWindowPos    = user32.NewProc("SetWindowPos")
)

const (
	whKeyboardLL = 13
	whMouseLL    = 14
	wmKeyDown    = 0x0100
	wmKeyUp      = 0x0101
	wmSysKeyDown = 0x0104
	wmSysKeyUp   = 0x0105
	wmMouseMove  = 0x0200
	wmLBtnDown   = 0x0201
	wmLBtnUp     = 0x0202
	vkShift      = 0x10
	vkLShift     = 0xA0
	vkRShift     = 0xA1
	vkControl    = 0x11
	vkLControl   = 0xA2
	vkRControl   = 0xA3
	vkEscape     = 0x1B
	gaRoot       = 2
	inputMouse   = 0
	mouseMove    = 0x0001
	swpNoSize    = 0x0001
	swpNoAct     = 0x0010
	swpShow      = 0x0040
)

type point struct{ X, Y int32 }
type msllHookStruct struct {
	Pt          point
	MouseData   uint32
	Flags       uint32
	Time        uint32
	DwExtraInfo uintptr
}
type kbdllHookStruct struct {
	VkCode      uint32
	ScanCode    uint32
	Flags       uint32
	Time        uint32
	DwExtraInfo uintptr
}
type mouseInput struct {
	Dx, Dy      int32
	MouseData   uint32
	DwFlags     uint32
	Time        uint32
	DwExtraInfo uintptr
}
type input struct {
	Type uint32
	Mi   mouseInput
}

var (
	down      atomic.Bool
	srcOK     atomic.Bool
	dragged   atomic.Bool
	active    atomic.Bool
	shiftHeld atomic.Bool
	sx, sy    atomic.Int32
	lx, ly    atomic.Int32
	hookLog   func(string)
)

func logHook(msg string) {
	if hookLog != nil {
		hookLog("[hook] " + msg)
	}
}

func isShiftVK(vk uint32) bool { return vk == vkShift || vk == vkLShift || vk == vkRShift }
func isCtrlVK(vk uint32) bool  { return vk == vkControl || vk == vkLControl || vk == vkRControl }

func windowClassAt(pt point) (string, bool) {
	p := uint64(uint32(pt.X)) | (uint64(uint32(pt.Y)) << 32)
	h, _, _ := procWindowFromPoint.Call(uintptr(p))
	if h == 0 {
		return "<none>", false
	}
	root, _, _ := procGetAncestor.Call(h, gaRoot)
	target := root
	if target == 0 {
		target = h
	}
	var buf [128]uint16
	n, _, _ := procGetClassNameW.Call(target, uintptr(unsafe.Pointer(&buf[0])), uintptr(len(buf)))
	cls := windows.UTF16ToString(buf[:n])
	switch cls {
	case "CabinetWClass", "ExploreWClass", "Progman", "WorkerW",
		"Microsoft.UI.Content.PopupWindowSiteBridge", "XamlExplorerHostIslandWindow":
		return cls, true
	}
	return cls, false
}

// Nudge sends a +1/-1px relative mouse move tagged with slingExtraInfo so Windows
// immediately re-evaluates the drop target under the cursor.
func Nudge() {
	in := [2]input{
		{Type: inputMouse, Mi: mouseInput{Dx: 1, DwFlags: mouseMove, DwExtraInfo: slingExtraInfo}},
		{Type: inputMouse, Mi: mouseInput{Dx: -1, DwFlags: mouseMove, DwExtraInfo: slingExtraInfo}},
	}
	_, _, _ = procSendInput.Call(2, uintptr(unsafe.Pointer(&in[0])), unsafe.Sizeof(in[0]))
}

// Park moves the overlay off-screen without destroying its WebView2 host.
func Park(hwnd uintptr) {
	if hwnd == 0 {
		return
	}
	off := int32(-32000)
	_, _, _ = procSetWindowPos.Call(hwnd, ^uintptr(0), uintptr(off), uintptr(off), 0, 0, swpNoSize|swpNoAct|swpShow)
}

// SetHookLogger attaches a logger for hook diagnostics (called outside hot mouse-move path).
func SetHookLogger(fn func(string)) {
	hookLog = fn
}

// StartOverlayHooks installs read-only low-level mouse & keyboard hooks on a locked OS thread
// running its own Win32 message loop (required by Windows for WH_MOUSE_LL and WH_KEYBOARD_LL).
func StartOverlayHooks(out chan<- OverlayEvent) {
	emit := func(ev OverlayEvent) {
		select {
		case out <- ev:
		default:
			logHook(fmt.Sprintf("dropped event %s (channel full)", ev.Kind))
		}
	}
	go func() {
		// CRITICAL: Win32 low-level hooks MUST stay pinned to the OS thread that installed them.
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()

		mouseCB := syscall.NewCallback(func(code int, wp, lp uintptr) uintptr {
			if code >= 0 {
				info := (*msllHookStruct)(unsafe.Pointer(lp))
				if info.DwExtraInfo != slingExtraInfo {
					switch uint32(wp) {
					case wmLBtnDown:
						down.Store(true)
						active.Store(false)
						dragged.Store(false)
						sx.Store(info.Pt.X)
						sy.Store(info.Pt.Y)
						lx.Store(info.Pt.X)
						ly.Store(info.Pt.Y)
						cls, ok := windowClassAt(info.Pt)
						srcOK.Store(ok)
						if ok {
							logHook(fmt.Sprintf("LBUTTONDOWN explorer=%s at (%d,%d)", cls, info.Pt.X, info.Pt.Y))
						}
					case wmMouseMove:
						lx.Store(info.Pt.X)
						ly.Store(info.Pt.Y)
						if down.Load() && srcOK.Load() && !dragged.Load() {
							dx := info.Pt.X - sx.Load()
							dy := info.Pt.Y - sy.Load()
							if dx*dx+dy*dy > 64 {
								dragged.Store(true)
								logHook(fmt.Sprintf("drag threshold crossed at (%d,%d)", info.Pt.X, info.Pt.Y))
							}
						}
					case wmLBtnUp:
						was := active.Swap(false)
						down.Store(false)
						dragged.Store(false)
						shiftHeld.Store(false)
						if was {
							logHook(fmt.Sprintf("LBUTTONUP release at (%d,%d)", info.Pt.X, info.Pt.Y))
							emit(OverlayEvent{Kind: "release", X: info.Pt.X, Y: info.Pt.Y})
						}
					}
				}
			}
			r, _, _ := procCallNextHook.Call(0, uintptr(code), wp, lp)
			return r
		})

		keyCB := syscall.NewCallback(func(code int, wp, lp uintptr) uintptr {
			if code >= 0 {
				info := (*kbdllHookStruct)(unsafe.Pointer(lp))
				msg := uint32(wp)
				if msg == wmKeyUp || msg == wmSysKeyUp {
					if isShiftVK(info.VkCode) {
						shiftHeld.Store(false)
					}
				} else if (msg == wmKeyDown || msg == wmSysKeyDown) && (info.Flags&0x10) == 0 {
					if info.VkCode == vkEscape && active.Swap(false) {
						logHook("ESC cancel")
						emit(OverlayEvent{Kind: "cancel"})
					} else if down.Load() && srcOK.Load() {
						if isShiftVK(info.VkCode) {
							wasHeld := shiftHeld.Swap(true)
							if active.Load() && !wasHeld {
								logHook("SHIFT toggle mode")
								emit(OverlayEvent{Kind: "toggle"})
							} else if dragged.Load() && !active.Swap(true) {
								logHook(fmt.Sprintf("SHIFT show convert at (%d,%d)", lx.Load(), ly.Load()))
								emit(OverlayEvent{Kind: "show", X: lx.Load(), Y: ly.Load(), Mode: ModeConvert})
							}
						} else if isCtrlVK(info.VkCode) && dragged.Load() && !active.Swap(true) {
							logHook(fmt.Sprintf("CTRL show actions at (%d,%d)", lx.Load(), ly.Load()))
							emit(OverlayEvent{Kind: "show", X: lx.Load(), Y: ly.Load(), Mode: ModeActions})
						}
					}
				}
			}
			r, _, _ := procCallNextHook.Call(0, uintptr(code), wp, lp)
			return r
		})

		hMouse, _, mErr := procSetWindowsHook.Call(whMouseLL, mouseCB, 0, 0)
		if hMouse == 0 {
			logHook(fmt.Sprintf("ERROR SetWindowsHookExW(WH_MOUSE_LL) failed: %v", mErr))
			return
		}
		defer procUnhookWindows.Call(hMouse)

		hKey, _, kErr := procSetWindowsHook.Call(whKeyboardLL, keyCB, 0, 0)
		if hKey == 0 {
			logHook(fmt.Sprintf("ERROR SetWindowsHookExW(WH_KEYBOARD_LL) failed: %v", kErr))
			return
		}
		defer procUnhookWindows.Call(hKey)

		logHook(fmt.Sprintf("hooks installed OK (mouse=0x%x key=0x%x, OS thread locked)", hMouse, hKey))

		var msg [48]byte
		for {
			r, _, _ := procGetMessageW.Call(uintptr(unsafe.Pointer(&msg[0])), 0, 0, 0)
			if int32(r) <= 0 {
				logHook(fmt.Sprintf("GetMessageW loop ended r=%d", int32(r)))
				break
			}
			_, _, _ = procTranslateMsg.Call(uintptr(unsafe.Pointer(&msg[0])))
			_, _, _ = procDispatchMsg.Call(uintptr(unsafe.Pointer(&msg[0])))
		}
	}()
}
