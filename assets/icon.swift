import Cocoa
// Draws the icon: the bar that comes down over your lap on a ride, with its red pad.
//   swift assets/icon.swift out.png
let n = 1024.0
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(n), pixelsHigh: Int(n), bitsPerSample: 8, samplesPerPixel: 4,
                           hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
func c(_ h: Int) -> NSColor { NSColor(srgbRed: Double(h >> 16) / 255, green: Double(h >> 8 & 255) / 255, blue: Double(h & 255) / 255, alpha: 1) }
let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 186, yRadius: 186)
c(0x17191C).setFill(); tile.fill(); tile.addClip()
let bar = NSBezierPath(); bar.lineWidth = 88
bar.move(to: NSPoint(x: 268, y: 40)); bar.line(to: NSPoint(x: 268, y: 440))
bar.curve(to: NSPoint(x: 428, y: 600), controlPoint1: NSPoint(x: 268, y: 528), controlPoint2: NSPoint(x: 340, y: 600))
bar.line(to: NSPoint(x: 596, y: 600))
bar.curve(to: NSPoint(x: 756, y: 440), controlPoint1: NSPoint(x: 684, y: 600), controlPoint2: NSPoint(x: 756, y: 528))
bar.line(to: NSPoint(x: 756, y: 40))
c(0xF0F1F3).setStroke(); bar.stroke()
c(0xE5484D).setFill(); NSBezierPath(roundedRect: NSRect(x: 352, y: 500, width: 320, height: 200), xRadius: 72, yRadius: 72).fill()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
