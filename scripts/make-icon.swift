// Draws assets/AppIcon.icns: a white cup with steam on a coffee-brown tile.
// Run from the repo root: swift scripts/make-icon.swift
// Drawn by hand on purpose: SF Symbols may not be used in app icons.
import AppKit

func draw(_ size: CGFloat) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size), pixelsHigh: Int(size),
                               bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let s = size / 1024

    // macOS icon grid: 824 pt tile centred in 1024, corner radius ~185.
    let tile = NSBezierPath(roundedRect: NSRect(x: 100 * s, y: 100 * s, width: 824 * s, height: 824 * s),
                            xRadius: 185 * s, yRadius: 185 * s)
    NSGradient(starting: NSColor(red: 0.56, green: 0.34, blue: 0.20, alpha: 1),
               ending: NSColor(red: 0.33, green: 0.19, blue: 0.11, alpha: 1))!.draw(in: tile, angle: -90)

    NSColor.white.setFill()
    NSColor.white.setStroke()

    // Saucer.
    NSBezierPath(roundedRect: NSRect(x: 250 * s, y: 250 * s, width: 524 * s, height: 44 * s),
                 xRadius: 22 * s, yRadius: 22 * s).fill()

    // Cup body: flat top, rounded bottom.
    let cup = NSBezierPath()
    cup.move(to: NSPoint(x: 300 * s, y: 600 * s))
    cup.line(to: NSPoint(x: 660 * s, y: 600 * s))
    cup.curve(to: NSPoint(x: 540 * s, y: 320 * s), controlPoint1: NSPoint(x: 660 * s, y: 420 * s),
              controlPoint2: NSPoint(x: 620 * s, y: 320 * s))
    cup.line(to: NSPoint(x: 420 * s, y: 320 * s))
    cup.curve(to: NSPoint(x: 300 * s, y: 600 * s), controlPoint1: NSPoint(x: 340 * s, y: 320 * s),
              controlPoint2: NSPoint(x: 300 * s, y: 420 * s))
    cup.fill()

    // Handle.
    let handle = NSBezierPath(ovalIn: NSRect(x: 600 * s, y: 400 * s, width: 170 * s, height: 160 * s))
    handle.lineWidth = 42 * s
    handle.stroke()

    // Steam.
    for x in [390.0, 480.0, 570.0] {
        let steam = NSBezierPath()
        steam.move(to: NSPoint(x: x * s, y: 660 * s))
        steam.curve(to: NSPoint(x: x * s, y: 800 * s), controlPoint1: NSPoint(x: (x - 45) * s, y: 710 * s),
                    controlPoint2: NSPoint(x: (x + 45) * s, y: 750 * s))
        steam.lineWidth = 30 * s
        steam.lineCapStyle = .round
        steam.stroke()
    }

    NSGraphicsContext.restoreGraphicsState()
    return rep
}

let fm = FileManager.default
let iconset = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("AppIcon.iconset")
try? fm.removeItem(at: iconset)
try! fm.createDirectory(at: iconset, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let name = scale == 1 ? "icon_\(base)x\(base).png" : "icon_\(base)x\(base)@2x.png"
        let png = draw(CGFloat(base * scale)).representation(using: .png, properties: [:])!
        try! png.write(to: iconset.appendingPathComponent(name))
    }
}
let task = Process()
task.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
task.arguments = ["-c", "icns", iconset.path, "-o", "assets/AppIcon.icns"]
try! task.run()
task.waitUntilExit()
exit(task.terminationStatus)
