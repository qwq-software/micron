// Run from the workspace root with swift scripts/icon.swift.
import AppKit
let fm = FileManager.default
let root = URL(fileURLWithPath: fm.currentDirectoryPath).appendingPathComponent("apps/desktop/icons")
let output = fm.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".iconset")
try fm.createDirectory(at: output, withIntermediateDirectories: false)
defer { try? fm.removeItem(at: output) }
// Render the same vector artwork used by the editor at each output size.
let source = try Data(contentsOf: root.appendingPathComponent("brand-micron.svg"))
guard let mark = NSImage(data: source)?.representations.first else { fatalError("Invalid Micron SVG") }

func png(_ n: Int) -> Data {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: n, pixelsHigh: n,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.current = context
    let scale = CGFloat(n) / 1024
    context.cgContext.scaleBy(x: scale, y: scale)
    let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 188, yRadius: 188)
    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowBlurRadius = 23 * scale
    shadow.shadowOffset = NSSize(width: 0, height: -12 * scale)
    shadow.shadowColor = NSColor.black.withAlphaComponent(0.29)
    shadow.set()
    NSColor.black.setFill()
    tile.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSColor(srgbRed: 0.10, green: 0.10, blue: 0.12, alpha: 1).setFill()
    tile.fill()
    let side: CGFloat = n <= 32 ? 670 : 576
    let inset = (1024 - side) / 2
    mark.draw(in: NSRect(x: inset, y: inset, width: side, height: side))
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.representation(using: .png, properties: [:])!
}
for size in [16,32,128,256,512] {
    for factor in [1,2] {
        let file = "icon_\(size)x\(size)" + (factor == 2 ? "@2x" : "") + ".png"
        let data = png(size * factor)
        try data.write(to: output.appendingPathComponent(file))
        if size * factor == 1024 { try data.write(to: root.appendingPathComponent("Micron.png")) }
    }
}
// Windows ICO directory with one PNG at each shell and taskbar scale.
let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
var ico = Data([0, 0, 1, 0, UInt8(sizes.count), 0])
var payload = Data()
for n in sizes {
    let image = png(n)
    let side = UInt8(n == 256 ? 0 : n)
    ico.append(contentsOf: [side, side, 0, 0, 1, 0, 32, 0])
    for value in [image.count, 6 + 16 * sizes.count + payload.count] {
        withUnsafeBytes(of: UInt32(value).littleEndian) { ico.append(contentsOf: $0) }
    }
    payload.append(image)
}
ico.append(payload)
try ico.write(to: root.appendingPathComponent("Micron.ico"), options: .atomic)

let process = Process()
process.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
process.arguments = ["-c","icns","-o",root.appendingPathComponent("Micron.icns").path,output.path]
try process.run()
process.waitUntilExit()
exit(process.terminationStatus)
