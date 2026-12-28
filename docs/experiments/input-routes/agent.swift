import Cocoa
setbuf(stdout, nil)
let A = CommandLine.arguments, mode = A[1], pid = pid_t(A[2])!, pt = CGPoint(x: Double(A[3])!, y: Double(A[4])!)
let spoof = A.contains("spoof"), hidSrc = A.contains("hidsrc")
func topPid() -> pid_t { // the front-most normal window at the point
  let l = CGWindowListCopyWindowInfo([.optionOnScreenOnly,.excludeDesktopElements], kCGNullWindowID) as! [[String:Any]]
  for w in l { let r = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
    if (w[kCGWindowAlpha as String] as? Double ?? 1) > 0, r.contains(pt), (w[kCGWindowLayer as String] as! Int) < 20 { return w[kCGWindowOwnerPID as String] as! pid_t } }
  return 0 }
func idle() -> Double { CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: CGEventType(rawValue: ~0)!) }
let src = hidSrc ? CGEventSource(stateID: .hidSystemState) : nil
func mk(_ t: CGEventType) -> CGEvent { let e = CGEvent(mouseEventSource: src, mouseType: t, mouseCursorPosition: pt, mouseButton: .left)!
  e.setIntegerValueField(.mouseEventClickState, value: 1)
  if spoof { e.setIntegerValueField(.eventSourceUnixProcessID, value: 0); e.setIntegerValueField(.eventSourceStateID, value: 1); e.setIntegerValueField(.eventSourceUserID, value: 0) }
  return e }
let global = ["hid","session","annotated"].contains(mode)
if global { var n = 0; while idle() < 2 { usleep(100_000); n += 1; if n > 600 { print("SKIP user busy"); exit(3) } }
  guard topPid() == pid else { print("SKIP dummy not on top, top=\(topPid())"); exit(4) } }
let old = CGEvent(source: nil)!.location
print("AGENT pid=\(getpid()) mode=\(mode)\(spoof ? " spoof" : "")\(hidSrc ? " hidsrc" : "")")
let app = AXUIElementCreateApplication(pid)
func find(_ e: AXUIElement, _ role: String) -> AXUIElement? { var r: CFTypeRef?; AXUIElementCopyAttributeValue(e, "AXRole" as CFString, &r)
  if r as? String == role { var t: CFTypeRef?; AXUIElementCopyAttributeValue(e, "AXTitle" as CFString, &t); if role != "AXButton" || (t as? String ?? "").hasPrefix("Pay") { return e } }
  var k: CFTypeRef?; AXUIElementCopyAttributeValue(e, "AXChildren" as CFString, &k)
  for c in (k as? [AXUIElement] ?? []) { if let x = find(c, role) { return x } }; return nil }
switch mode {
case "hid","session","annotated": let t: CGEventTapLocation = mode == "hid" ? .cghidEventTap : mode == "session" ? .cgSessionEventTap : .cgAnnotatedSessionEventTap
  mk(.leftMouseDown).post(tap: t); usleep(40_000); mk(.leftMouseUp).post(tap: t); usleep(150_000); CGWarpMouseCursorPosition(old)
case "pid": mk(.leftMouseDown).postToPid(pid); usleep(40_000); mk(.leftMouseUp).postToPid(pid)
case "skylight": let h = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW)!
  typealias F = @convention(c) (pid_t, OpaquePointer) -> Void
  guard let s = dlsym(h, "SLEventPostToPid") else { print("no symbol"); exit(5) }; let f = unsafeBitCast(s, to: F.self)
  for t in [CGEventType.leftMouseDown, .leftMouseUp] { let e = mk(t); f(pid, OpaquePointer(Unmanaged.passUnretained(e).toOpaque())); usleep(40_000) }
case "keyhid": for d in [true,false] { let e = CGEvent(keyboardEventSource: src, virtualKey: 90, keyDown: d)!; if spoof { e.setIntegerValueField(.eventSourceUnixProcessID, value: 0) }; e.post(tap: .cghidEventTap) } // F20
case "keypid": for d in [true,false] { CGEvent(keyboardEventSource: src, virtualKey: 90, keyDown: d)!.postToPid(pid) }
case "axpress": print("AX result", AXUIElementPerformAction(find(app,"AXButton")!, "AXPress" as CFString).rawValue)
case "axvalue": print("AX set", AXUIElementSetAttributeValue(find(app,"AXTextField")!, "AXValue" as CFString, "typed" as CFString).rawValue)
default: break }
usleep(100_000)
