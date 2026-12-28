import Cocoa
setbuf(stdout,nil)
// Takes a copy of a real mouse move, turns it into a click for the shop, and posts it. What do taps say about who sent it?
let target = pid_t(CommandLine.arguments[1])!, pt = CGPoint(x: Double(CommandLine.arguments[2])!, y: Double(CommandLine.arguments[3])!)
var real: CGEvent?
let TAG: Int64 = 777
let grab: CGEventTapCallBack = { _,t,e,_ in if real == nil, e.getIntegerValueField(.eventSourceUnixProcessID) == Int64(getpid()) { real = e.copy(); print("got a real event") }; return Unmanaged.passUnretained(e) }
let see: CGEventTapCallBack = { _,t,e,i in
  if e.location == pt || e.getIntegerValueField(.eventTargetUnixProcessID) == Int64(target) && t == .leftMouseDown {
    print("   tap \(Int(bitPattern: i)): type=\(t.rawValue) pid=\(e.getIntegerValueField(.eventSourceUnixProcessID)) uid=\(e.getIntegerValueField(.eventSourceUserID)) state=\(e.getIntegerValueField(.eventSourceStateID)) "); return CommandLine.arguments.contains("let") ? Unmanaged.passUnretained(e) : nil }
  return Unmanaged.passUnretained(e) }
func add(_ l: CGEventTapLocation, _ m: CGEventMask, _ cb: @escaping CGEventTapCallBack, _ i: Int, _ o: CGEventTapOptions) {
  let t = CGEvent.tapCreate(tap:l, place:.headInsertEventTap, options:o, eventsOfInterest:m, callback:cb, userInfo:UnsafeMutableRawPointer(bitPattern:i))!; CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil,t,0), .commonModes) }
add(.cgSessionEventTap, 1<<5, grab, 9, .listenOnly)
for (i,l) in [CGEventTapLocation.cghidEventTap,.cgSessionEventTap,.cgAnnotatedSessionEventTap].enumerated() { add(l, (1<<1)|(1<<2), see, i+1, .defaultTap) }
CGEvent(mouseEventSource:nil,mouseType:.mouseMoved,mouseCursorPosition:CGEvent(source:nil)!.location,mouseButton:.left)!.post(tap:.cghidEventTap)
let t0 = Date(); while real == nil, Date().timeIntervalSince(t0) < 90 { CFRunLoopRunInMode(.defaultMode, 0.1, true) }
guard let r = real else { print("nobody moved the mouse"); exit(1) }
func cnt(_ s: CGEventSourceStateID) -> UInt32 { CGEventSource.counterForEventType(s, eventType: .leftMouseDown) }
for how in ["copy","data","fresh"] { for (n,post) in [("pid",{ (e:CGEvent) in e.postToPid(target) }),("hid",{ $0.post(tap:.cghidEventTap) }),("session",{ $0.post(tap:.cgSessionEventTap) })] as [(String,(CGEvent)->Void)] {
  let e: CGEvent = how == "copy" ? r.copy()! : how == "data" ? CGEvent(withDataAllocator:nil,data:r.data!)! : CGEvent(mouseEventSource:nil,mouseType:.leftMouseDown,mouseCursorPosition:pt,mouseButton:.left)!
  e.type = .leftMouseDown; e.location = pt; e.setIntegerValueField(.mouseEventClickState, value:1)
  if how != "fresh" { e.setIntegerValueField(.eventSourceUnixProcessID, value:0); e.setIntegerValueField(.eventSourceUserID, value:0); e.setIntegerValueField(.eventSourceStateID, value:1) }
  print("\(how) via \(n)"); let a = cnt(.hidSystemState), b = cnt(.combinedSessionState); post(e); CFRunLoopRunInMode(.defaultMode, 0.3, false); print("   hardware counter +\(cnt(.hidSystemState)-a), session counter +\(cnt(.combinedSessionState)-b)")
  } }
CGWarpMouseCursorPosition(r.location)
