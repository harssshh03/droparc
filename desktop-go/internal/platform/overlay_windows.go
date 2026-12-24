//go:build windows

package platform

import (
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
)

func isShiftVK(vk uint32) bool { return vk == vkShift || vk == vkLShift || vk == vkRShift }
func isCtrlVK(vk uint32) bool  { return vk == vkControl || vk == vkLControl || vk == vkRControl }

func isExplorerWindow(pt point) bool {
	p := uint64(uint32(pt.X)) | (uint64(uint32(pt.Y)) << 32)
	h, _, _ := procWindowFromPoint.Call(uintptr(p))
	if h == 0 {
		return false
	}
	root, _, _ := procGetAncestor.Call(h, gaRoot)
	var buf [64]uint16
	n, _, _ := procGetClassNameW.Call(root, uintptr(unsafe.Pointer(&buf[0])), 64)
	cls := windows.UTF16ToString(buf[:n])
	switch cls {
	case "CabinetWClass", "ExploreWClass", "Progman", "WorkerW",
		"Microsoft.UI.Content.PopupWindowSiteBridge", "XamlExplorerHostIslandWindow":
		return true
	}
	return false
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
	off := int32(-32000)
	_, _, _ = procSetWindowPos.Call(hwnd, ^uintptr(0), uintptr(off), uintptr(off), 0, 0, swpNoSize|swpNoAct|swpShow)
}

// StartOverlayHooks installs read-only low-level mouse & keyboard hooks (zero disk I/O in hot path).
func StartOverlayHooks(out chan<- OverlayEvent) {
	emit := func(ev OverlayEvent) {
		select {
		case out <- ev:
		default:
		}
	}
	go func() {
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
						srcOK.Store(isExplorerWindow(info.Pt))
					case wmMouseMove:
						lx.Store(info.Pt.X)
						ly.Store(info.Pt.Y)
						if down.Load() && srcOK.Load() && !dragged.Load() {
							dx := info.Pt.X - sx.Load()
							dy := info.Pt.Y - sy.Load()
							if dx*dx+dy*dy > 64 {
								dragged.Store(true)
							}
						}
					case wmLBtnUp:
						was := active.Swap(false)
						down.Store(false)
						dragged.Store(false)
						shiftHeld.Store(false)
						if was {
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
						emit(OverlayEvent{Kind: "cancel"})
					} else if down.Load() && srcOK.Load() {
						if isShiftVK(info.VkCode) {
							wasHeld := shiftHeld.Swap(true)
							if active.Load() && !wasHeld {
								emit(OverlayEvent{Kind: "toggle"})
							} else if !active.Swap(true) && dragged.Load() {
								emit(OverlayEvent{Kind: "show", X: lx.Load(), Y: ly.Load(), Mode: ModeConvert})
							}
						} else if isCtrlVK(info.VkCode) && !active.Swap(true) && dragged.Load() {
							emit(OverlayEvent{Kind: "show", X: lx.Load(), Y: ly.Load(), Mode: ModeActions})
						}
					}
				}
			}
			r, _, _ := procCallNextHook.Call(0, uintptr(code), wp, lp)
			return r
		})
		_, _, _ = procSetWindowsHook.Call(whMouseLL, mouseCB, 0, 0)
		_, _, _ = procSetWindowsHook.Call(whKeyboardLL, keyCB, 0, 0)
		var msg [48]byte
		for {
			r, _, _ := procGetMessageW.Call(uintptr(unsafe.Pointer(&msg[0])), 0, 0, 0)
			if int32(r) <= 0 {
				break
			}
			_, _, _ = procTranslateMsg.Call(uintptr(unsafe.Pointer(&msg[0])))
			_, _, _ = procDispatchMsg.Call(uintptr(unsafe.Pointer(&msg[0])))
		}
	}()
}
