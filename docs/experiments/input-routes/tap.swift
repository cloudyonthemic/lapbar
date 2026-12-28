import Cocoa
setbuf(stdout, nil)
// tap <where: hid|session|pid> <dummyPid> <drop|watch>  : logs only simulated events (plus a count of hardware ones); drops them if asked
let A = CommandLine.arguments, dp = pid_t(A[2])!; let drop = A[3] == "drop"
var hw = [String:Int]()
let mask: CGEventMask = [CGEventType.leftMouseDown,.leftMouseUp,.keyDown,.keyUp,.mouseMoved,.scrollWheel].reduce(0) { $0 | (1 << $1.rawValue) }
let cb: CGEventTapCallBack = { _, t, e, _ in
  if t.rawValue > 100 { print("TAP DISABLED \(t.rawValue)"); return nil }
  let p = e.getIntegerValueField(.eventSourceUnixProcessID), st = e.getIntegerValueField(.eventSourceStateID), u = e.getIntegerValueField(.eventSourceUserID)
  if p == 0 && !(t == .keyDown || t == .keyUp) || p == 0 && e.getIntegerValueField(.keyboardEventKeycode) != 90 { hw["type\(t.rawValue) state=\(st) uid=\(u)", default: 0] += 1; return Unmanaged.passUnretained(e) }
  let mine = t != .mouseMoved
  print("TAP(\(A[1])) type=\(t.rawValue) pid=\(p) state=\(st) uid=\(u) tgt=\(e.getIntegerValueField(.eventTargetUnixProcessID)) \(drop && mine && isAgent(pid_t(p)) ? "DROPPED" : "passed")")
  return drop && mine && isAgent(pid_t(p)) ? nil : Unmanaged.passUnretained(e) }
func isAgent(_ p: pid_t) -> Bool { if p == 0 { return true /* only F20 gets here */ }; var b = [CChar](repeating: 0, count: 4096); proc_pidpath(p, &b, 4096); return String(cString: b).hasSuffix("/exp/agent") }
let opt: CGEventTapOptions = drop ? .defaultTap : .listenOnly
let tap = A[1] == "pid" ? CGEvent.tapCreateForPid(pid: dp, place: .headInsertEventTap, options: opt, eventsOfInterest: mask, callback: cb, userInfo: nil)
 : CGEvent.tapCreate(tap: A[1] == "hid" ? .cghidEventTap : A[1] == "annot" ? .cgAnnotatedSessionEventTap : .cgSessionEventTap, place: .headInsertEventTap, options: opt, eventsOfInterest: mask, callback: cb, userInfo: nil)
guard let tap else { print("NO TAP \(A[1])"); exit(1) }
CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, tap, 0), .commonModes)
print("TAP READY \(A[1])")
signal(SIGTERM) { _ in print("HARDWARE(\(A[1]))", hw); exit(0) }
CFRunLoopRun()
