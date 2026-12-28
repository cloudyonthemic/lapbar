import Cocoa
// Clicks and types like computer-use agents do, but only into the test shop.
//   fake-agent <hid|pid|skylight|axpress|key|type|windows> <pid of the target> <x> <y> [key code]
// `hid` moves the real pointer. It waits until nobody is using the Mac, and does nothing if another
// window is on top at that point.
setbuf(stdout, nil)
let A = CommandLine.arguments, how = A[1], pid = pid_t(A[2])!
let pt = CGPoint(x: Double(A[3])!, y: Double(A[4])!)
/// Clicks that skip the window server have to say which window they are for, and where in it. Agents
/// such as agent-desktop use these fields and this private call.
func aim(_ e: CGEvent) {
    let (id, frame) = window()
    for (field, value) in [(1, 3), (7, 3), (51, id), (58, group), (91, id), (92, id)] as [(UInt32, Int64)] {
        e.setIntegerValueField(CGEventField(rawValue: field)!, value: value)
    }
    typealias SetLocation = @convention(c) (OpaquePointer, CGPoint) -> Void
    if let symbol = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGEventSetWindowLocation") {
        unsafeBitCast(symbol, to: SetLocation.self)(OpaquePointer(Unmanaged.passUnretained(e).toOpaque()),
                                                    CGPoint(x: pt.x - frame.minX, y: pt.y - frame.minY))
    }
}
let group = Int64(getpid())
func window() -> (Int64, CGRect) {
    for w in CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]] {
        let r = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
        if w[kCGWindowOwnerPID as String] as! pid_t == pid, r.contains(pt) { return ((w[kCGWindowNumber as String] as! NSNumber).int64Value, r) }
    }
    return (0, .zero)
}
func topWindow() -> pid_t {
    let dock = NSWorkspace.shared.runningApplications.first { $0.bundleIdentifier == "com.apple.dock" }?.processIdentifier
    for w in CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]] {
        let r = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
        if (w[kCGWindowAlpha as String] as? Double ?? 1) > 0, r.contains(pt), (w[kCGWindowOwnerPID as String] as? pid_t) != dock, (w[kCGWindowLayer as String] as! Int) < 200 {
            return w[kCGWindowOwnerPID as String] as! pid_t }
    }
    return 0
}
func idle() -> Double { CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: CGEventType(rawValue: ~0)!) }
func click(_ post: (CGEvent) -> Void) {
    for t in [CGEventType.leftMouseDown, .leftMouseUp] {
        let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: pt, mouseButton: .left)!
        e.setIntegerValueField(.mouseEventClickState, value: 1)
        if how != "hid" { aim(e) }
        post(e); usleep(40_000)
    }
}
switch how {
case "windows":
    for w in CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]] where w[kCGWindowOwnerPID as String] as! pid_t == pid {
        let r = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
        print(w[kCGWindowLayer as String]!, Int(r.minX), Int(r.minY), Int(r.width), Int(r.height)) }
    exit(0)
case "hid":
    var tries = 0
    while idle() < 2 { usleep(100_000); tries += 1; if tries > 900 { print("SKIPPED someone is using this Mac"); exit(3) } }
    guard topWindow() == pid else { print("SKIPPED another window is on top (\(topWindow()))"); exit(4) }
    let old = CGEvent(source: nil)!.location
    click { $0.post(tap: .cghidEventTap) }; usleep(100_000); CGWarpMouseCursorPosition(old)
case "pid": click { $0.postToPid(pid) }
case "skylight":
    let lib = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW)
    typealias Post = @convention(c) (pid_t, OpaquePointer) -> Void
    guard let symbol = dlsym(lib, "SLEventPostToPid") else { print("SKIPPED no such call"); exit(5) }
    let post = unsafeBitCast(symbol, to: Post.self)
    click { post(pid, OpaquePointer(Unmanaged.passUnretained($0).toOpaque())) }
case "axpress":
    var e: AXUIElement?
    AXUIElementCopyElementAtPosition(AXUIElementCreateApplication(pid), Float(pt.x), Float(pt.y), &e)
    print("AX \(AXUIElementPerformAction(e!, "AXPress" as CFString).rawValue)")
case "key":
    for d in [true, false] { CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(A[5])!, keyDown: d)!.postToPid(pid) }
case "type":
    for _ in 0..<8 { for d in [true, false] { CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: d)!.postToPid(pid) }; usleep(20_000) }
default: print("SKIPPED what?")
}
if A.contains("stay") { print("STAYING"); while true { print("tick"); usleep(100_000) } }
usleep(60_000)
print("SENT pid=\(getpid())")
