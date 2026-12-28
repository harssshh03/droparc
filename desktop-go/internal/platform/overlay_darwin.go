//go:build darwin

package platform

// OverlayEvent mirrors overlay_windows.go on macOS.
type OverlayEvent struct {
	Kind string
	Mode string
	X    int
	Y    int
}

func Nudge() {}

func Park(hwnd uintptr) {}

// StartOverlayHooks on macOS requires Accessibility permission for CGEventTap.
// Safe no-op stub keeps pure-Go builds green until AppKit/CGEventTap integration is wired.
func StartOverlayHooks(out chan<- OverlayEvent) {
	_ = out
}

func AccessibilityOK() bool {
	return false
}

func OpenAccessibilitySettings() error {
	return openURL("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
}
