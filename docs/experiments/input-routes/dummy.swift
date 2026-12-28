import Cocoa
// Harmless target: logs every press with how it arrived.
setbuf(stdout, nil)
class D: NSObject, NSApplicationDelegate {
  var p: NSPanel!; var f: NSTextField!
  func applicationDidFinishLaunching(_ n: Notification) {
    p = NSPanel(contentRect: NSRect(x: 20, y: 100, width: 300, height: 110), styleMask: [.titled, .nonactivatingPanel], backing: .buffered, defer: false)
    p.title = "Guard experiment dummy"; p.level = .floating; p.hidesOnDeactivate = false
    let b = NSButton(title: "Pay $49.00", target: self, action: #selector(pay)); b.frame = NSRect(x: 20, y: 20, width: 120, height: 32)
    f = NSTextField(frame: NSRect(x: 160, y: 24, width: 120, height: 24)); f.stringValue = ""
    p.contentView!.addSubview(b); p.contentView!.addSubview(f); p.orderFrontRegardless()
    NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown,.keyDown]) { e in
      print("RECV \(e.type == .keyDown ? "key" : "mouse") pid=\(e.cgEvent?.getIntegerValueField(.eventSourceUnixProcessID) ?? -1)"); return e }
    let r = p.convertToScreen(b.convert(b.bounds, to: nil)); let H = NSScreen.screens[0].frame.height
    print("READY pid=\(getpid()) x=\(Int(r.midX)) y=\(Int(H - r.midY))")
  }
  @objc func pay() { print("PRESSED event=\(NSApp.currentEvent?.type.rawValue ?? 0)") }
}
let a = NSApplication.shared; a.setActivationPolicy(.accessory); let d = D(); a.delegate = d; a.run()
