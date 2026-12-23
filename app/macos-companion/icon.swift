// Puts the square app artwork into the shape and margins of a Mac icon.
// usage: swift icon.swift INPUT.png OUTPUT.png
import AppKit

let paths = CommandLine.arguments
guard paths.count == 3, let art = NSImage(contentsOfFile: paths[1]),
  let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: 1024, pixelsHigh: 1024, bitsPerSample: 8, samplesPerPixel: 4,
    hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
  let context = NSGraphicsContext(bitmapImageRep: bitmap)
else { exit(1) }
NSGraphicsContext.current = context
context.imageInterpolation = .high
// Apple’s grid: 824 of 1024 points, with room for the shadow.
let tile = NSRect(x: 100, y: 100, width: 824, height: 824)
let shape = NSBezierPath(roundedRect: tile, xRadius: 185, yRadius: 185)
context.saveGraphicsState()
let shadow = NSShadow()
shadow.shadowColor = .black.withAlphaComponent(0.3)
shadow.shadowOffset = NSSize(width: 0, height: -10)
shadow.shadowBlurRadius = 20
shadow.set()
NSColor.black.setFill()
shape.fill()
context.restoreGraphicsState()
shape.addClip()
// The artwork is a tile on a background. The Mac draws its own tile, so only the inside is needed.
let side = art.size.width
let inside = NSRect(x: side * 0.21, y: side * 0.215, width: side * 0.58, height: side * 0.58)
art.draw(in: tile, from: inside, operation: .sourceOver, fraction: 1)
// A faint edge keeps the dark tile visible on a dark Dock.
NSColor.white.withAlphaComponent(0.14).setStroke()
shape.lineWidth = 6
shape.stroke()
context.flushGraphics()
guard let data = bitmap.representation(using: .png, properties: [:]) else { exit(1) }
try data.write(to: URL(fileURLWithPath: paths[2]))
