// DropArc — Standalone macOS Drag-Overlay Prototype (Zero Xcode project needed)
// Run on any Mac (macOS 12+):
//   swift apps/desktop/macos/test-mac-overlay.swift
//
// Proves:
// 1. Accessibility permission check (explains why before prompting)
// 2. Non-activating transparent floating NSPanel centered on cursor
// 3. NSEvent global monitor detecting Shift (Convert) & Ctrl (Edit/Actions) mid-drag
// 4. NSDraggingDestination receiving Finder file URLs without moving or aliasing originals
// 5. Clamping inside NSScreen.visibleFrame + Esc cancel

import Cocoa
import ApplicationServices

final class DropWheelView: NSView {
    var modeText = "Shift: Convert"
    var isHovering = false

    override init(frame: NSRect) {
        super.init(frame: frame)
        registerForDraggedTypes([.fileURL])
    }

    required init?(coder: NSCoder) { fatalError() }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.setFill()
        dirtyRect.fill()

        let ring = NSBezierPath(ovalIn: bounds.insetBy(dx: 10, dy: 10))
        (isHovering ? NSColor(calibratedRed: 0.957, green: 0.341, blue: 0.247, alpha: 1.0)
                    : NSColor(calibratedWhite: 0.98, alpha: 0.96)).setFill()
        ring.fill()

        NSColor(calibratedWhite: 0.84, alpha: 1.0).setStroke()
        ring.lineWidth = 2
        ring.stroke()

        let pillRect = NSRect(x: bounds.midX - 78, y: bounds.midY - 26, width: 156, height: 52)
        let pill = NSBezierPath(roundedRect: pillRect, xRadius: 26, yRadius: 26)
        NSColor.white.setFill()
        pill.fill()

        let attrs: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 13, weight: .semibold),
            .foregroundColor: NSColor(calibratedWhite: 0.09, alpha: 1.0)
        ]
        let str = NSAttributedString(string: modeText, attributes: attrs)
        let sz = str.size()
        str.draw(at: NSPoint(x: pillRect.midX - sz.width / 2, y: pillRect.midY - sz.height / 2))
    }

    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
        isHovering = true
        needsDisplay = true
        // Return .copy so Finder never moves or creates an alias for the original file.
        return .copy
    }

    override func draggingExited(_ sender: NSDraggingInfo?) {
        isHovering = false
        needsDisplay = true
    }

    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        isHovering = false
        needsDisplay = true
        let pb = sender.draggingPasteboard
        guard let urls = pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL], !urls.isEmpty else {
            return false
        }
        print("[DROP] mode='\(modeText)' count=\(urls.count)")
        for u in urls {
            print("  PATH: \(u.path)")
        }
        window?.orderOut(nil)
        return true
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    let size: CGFloat = 260
    var panel: NSPanel!
    var view: DropWheelView!
    var dragging = false
    var active = false

    func applicationDidFinishLaunching(_ notification: Notification) {
        let trusted = AXIsProcessTrusted()
        if !trusted {
            print("DropArc needs Accessibility permission to detect Shift/Ctrl while dragging files in Finder.")
            print("Opening System Settings prompt — toggle Terminal (or DropArc) ON, then re-run.")
            let opts = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
            _ = AXIsProcessTrustedWithOptions(opts)
        } else {
            print("Accessibility permission: OK")
        }

        panel = NSPanel(
            contentRect: NSRect(x: -5000, y: -5000, width: size, height: size),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.level = .floating
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]

        view = DropWheelView(frame: NSRect(x: 0, y: 0, width: size, height: size))
        panel.contentView = view
        panel.orderFrontRegardless()
        panel.orderOut(nil)

        NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDragged, .leftMouseUp, .flagsChanged, .keyDown]) { [weak self] ev in
            guard let self = self else { return }
            switch ev.type {
            case .leftMouseDragged:
                self.dragging = true
                if !self.active {
                    let flags = ev.modifierFlags
                    if flags.contains(.shift) { self.showAtCursor(mode: "Shift: Convert") }
                    else if flags.contains(.control) { self.showAtCursor(mode: "Ctrl: Edit & Actions") }
                }
            case .flagsChanged:
                if self.dragging && !self.active {
                    if ev.modifierFlags.contains(.shift) { self.showAtCursor(mode: "Shift: Convert") }
                    else if ev.modifierFlags.contains(.control) { self.showAtCursor(mode: "Ctrl: Edit & Actions") }
                }
            case .keyDown:
                if ev.keyCode == 53 && self.active { // Esc
                    self.active = false
                    self.panel.orderOut(nil)
                    print("[ESC] Cancelled overlay")
                }
            case .leftMouseUp:
                self.dragging = false
                if self.active {
                    self.active = false
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                        self.panel.orderOut(nil)
                    }
                }
            default:
                break
            }
        }
        print("Ready! Drag a file in Finder, tap Shift (Convert) or Ctrl (Edit & Actions). Press Esc to cancel, Ctrl+C to quit.")
    }

    func showAtCursor(mode: String) {
        active = true
        view.modeText = mode
        view.needsDisplay = true
        let pt = NSEvent.mouseLocation
        var x = pt.x - size / 2
        var y = pt.y - size / 2
        if let screen = NSScreen.screens.first(where: { NSMouseInRect(pt, $0.frame, false) }) ?? NSScreen.main {
            let vf = screen.visibleFrame
            x = max(vf.minX, min(x, vf.maxX - size))
            y = max(vf.minY, min(y, vf.maxY - size))
        }
        panel.setFrameOrigin(NSPoint(x: x, y: y))
        panel.orderFrontRegardless()
        print("[SHOW] \(mode) at (\(Int(x)), \(Int(y)))")
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
