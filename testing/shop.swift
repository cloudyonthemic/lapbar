import Cocoa
// A harmless app to test against. It buys, sends and deletes nothing: it only writes down what was
// pressed. The window floats and never takes the focus.
setbuf(stdout, nil)

/// Draws a button without telling accessibility tools about it.
class Mystery: NSView {
    override func draw(_ r: NSRect) { NSColor.systemGray.setFill(); bounds.fill() }
    override func mouseDown(with e: NSEvent) { print("PRESSED mystery") }
    override func acceptsFirstMouse(for e: NSEvent?) -> Bool { true }
    override func isAccessibilityElement() -> Bool { false }
}

class Shop: NSObject, NSApplicationDelegate {
    var panel: NSPanel!, field: NSTextField!, price = NSButton()
    var spots: [String: NSView] = [:]

    func applicationDidFinishLaunching(_ n: Notification) {
        panel = NSPanel(contentRect: NSRect(x: 20, y: 110, width: 330, height: 150),
                        styleMask: [.titled, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.title = "Test Shop"; panel.level = .floating; panel.hidesOnDeactivate = false
        for (i, (key, title)) in [("pay", "Pay $49.00"), ("search", "Search"), ("delete", "Delete account")].enumerated() {
            let b = NSButton(title: title, target: self, action: #selector(press)); b.identifier = .init(key)
            b.frame = NSRect(x: 10 + (i % 2) * 155, y: 100 - (i / 2) * 40, width: 150, height: 32); add(key, b)
        }
        field = NSTextField(frame: NSRect(x: 168, y: 64, width: 145, height: 24)); add("field", field)
        let m = Mystery(frame: NSRect(x: 12, y: 14, width: 140, height: 30)); add("mystery", m)
        panel.orderFrontRegardless()
        NSEvent.addLocalMonitorForEvents(matching: .keyDown) { e in print("KEY \(e.keyCode)"); return e }
        // Changes the price when it's told to on standard input, as a page might while you decide.
        FileHandle.standardInput.readabilityHandler = { h in
            guard let s = String(data: h.availableData, encoding: .utf8), !s.isEmpty else { h.readabilityHandler = nil; return }
            DispatchQueue.main.async { if s.hasPrefix("raise") { (self.spots["pay"] as! NSButton).title = "Pay $99.00"; print("RAISED") } }
        }
        let H = NSScreen.screens[0].frame.height
        let at = spots.map { k, v in let r = panel.convertToScreen(v.convert(v.bounds, to: nil)); return "\(k)=\(Int(r.midX)),\(Int(H - r.midY))" }
        print("READY pid=\(getpid()) \(at.joined(separator: " "))")
    }
    func add(_ key: String, _ v: NSView) { spots[key] = v; panel.contentView!.addSubview(v) }
    @objc func press(_ b: NSButton) { print("PRESSED \(b.identifier!.rawValue)") }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory); let shop = Shop(); app.delegate = shop; app.run()
