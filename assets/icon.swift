import Cocoa
// Draws the icon: a belt across the chest, and the red button that lets go of it.
//   swift assets/icon.swift out.png
let n = 1024.0
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(n), pixelsHigh: Int(n), bitsPerSample: 8, samplesPerPixel: 4,
                           hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
func c(_ h: Int) -> NSColor { NSColor(srgbRed: Double(h >> 16) / 255, green: Double(h >> 8 & 255) / 255, blue: Double(h & 255) / 255, alpha: 1) }
let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 186, yRadius: 186)
c(0x17191C).setFill(); tile.fill(); tile.addClip()
let belt = NSBezierPath(); belt.move(to: NSPoint(x: 60, y: 964)); belt.line(to: NSPoint(x: 640, y: 384)); belt.lineWidth = 190
c(0xF0F1F3).setStroke(); belt.stroke()
let turn = NSAffineTransform(); turn.translateX(by: 640, yBy: 384); turn.rotate(byDegrees: -45); turn.concat()
c(0x8A9099).setFill(); NSBezierPath(roundedRect: NSRect(x: -180, y: -165, width: 330, height: 330), xRadius: 56, yRadius: 56).fill()
c(0xE5484D).setFill(); NSBezierPath(roundedRect: NSRect(x: -120, y: -105, width: 210, height: 210), xRadius: 30, yRadius: 30).fill()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
