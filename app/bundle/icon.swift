// The app icon: our glowing orb with four sound bars on a rounded plate.
// Usage (from app/): swift bundle/icon.swift && iconutil -c icns <printed folder> -o bundle/AppIcon.icns
// Every size is drawn on its own; small ones are simpler and snapped to whole pixels.
import AppKit

func color(_ hex: Int, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 255) / 255, green: CGFloat((hex >> 8) & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: a)
}
let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
func gradient(_ stops: [(Int, CGFloat, CGFloat)]) -> CGGradient {
    CGGradient(colorsSpace: srgb, colors: stops.map { color($0.0, $0.1) } as CFArray, locations: stops.map { $0.2 })!
}

func draw(_ px: Int) -> Data {
    let c = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0, space: srgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let s = CGFloat(px), k = s / 1024, small = px <= 32, mid = px <= 64
    let centre = CGPoint(x: s / 2, y: s / 2)
    // Plate: Apple's grid is 824 of 1024 with room for the shadow; tiny sizes use a bit more of the canvas.
    let inset = px <= 16 ? 1 : px <= 32 ? (s * 0.07).rounded() : 100 * k
    let plate = CGRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
    let radius = plate.width * 0.2247
    let shape = CGPath(roundedRect: plate, cornerWidth: radius, cornerHeight: radius, transform: nil)
    c.saveGState()
    if !small { c.setShadow(offset: CGSize(width: 0, height: -10 * k), blur: 22 * k, color: color(0x000000, 0.32)) }
    c.addPath(shape); c.setFillColor(color(0x132846)); c.fillPath()
    c.restoreGState()
    c.saveGState(); c.addPath(shape); c.clip()
    c.drawLinearGradient(gradient([(0x24436b, 1, 0), (0x0d1b33, 1, 1)]), start: CGPoint(x: 0, y: plate.maxY), end: CGPoint(x: 0, y: plate.minY), options: [])

    let d = plate.width * (small ? 0.82 : mid ? 0.76 : 0.70)
    let r = d / 2
    let orb = CGRect(x: centre.x - r, y: centre.y - r, width: d, height: d)
    if !small { // glow around the orb
        c.drawRadialGradient(gradient([(0x5eddfb, 0.62, 0), (0x4e78ee, 0.22, 0.45), (0x4e78ee, 0, 1)]), startCenter: centre, startRadius: r * 0.96, endCenter: centre, endRadius: r * 1.34, options: [])
    }
    c.saveGState(); c.addEllipse(in: orb); c.clip()
    let light = CGPoint(x: centre.x + d * 0.08, y: centre.y + d * 0.17)
    c.drawRadialGradient(gradient([(0xc4f7ff, 1, 0), (0x5eddfb, 1, 0.42), (0x4e78ee, 1, 1)]), startCenter: light, startRadius: 0, endCenter: light, endRadius: d * 0.76, options: [.drawsAfterEndLocation])
    c.restoreGState()
    if px > 16 { // rim
        let w = small ? 1 : max(1, d * 0.026)
        c.setStrokeColor(color(0xf4ffff, 0.95)); c.setLineWidth(w); c.strokeEllipse(in: orb.insetBy(dx: w / 2, dy: w / 2))
    }
    // Four bars in ink.
    c.setFillColor(color(0x00305f))
    var width = d * 0.092, gap = d * 0.072
    var heights: [CGFloat] = [0.28, 0.54, 0.42, 0.22].map { $0 * d }
    if px <= 16 { width = 1; gap = 1; heights = [4, 8, 6, 2] }
    else if px <= 32 { width = 2; gap = 2; heights = [8, 14, 12, 6] }
    else if mid { width = (d * 0.10).rounded(); gap = (d * 0.07).rounded() }
    var x = centre.x - (4 * width + 3 * gap) / 2
    if small { x = x.rounded() }
    for h0 in heights {
        let h = mid ? 2 * (h0 / 2).rounded() : h0
        let bar = CGRect(x: x, y: centre.y - h / 2, width: width, height: h)
        let corner = px <= 16 ? 0 : width / 2
        c.addPath(CGPath(roundedRect: bar, cornerWidth: corner, cornerHeight: min(corner, h / 2), transform: nil)); c.fillPath()
        x += width + gap
    }
    c.restoreGState()
    return NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
}

// Optional arguments: output iconset folder, and a path for a 512 px preview.
let args = Array(CommandLine.arguments.dropFirst())
let out = URL(fileURLWithPath: args.first ?? "dist/AppIcon.iconset")
try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    try draw(base).write(to: out.appendingPathComponent("icon_\(base)x\(base).png"))
    try draw(base * 2).write(to: out.appendingPathComponent("icon_\(base)x\(base)@2x.png"))
}
if args.count > 1 { try draw(512).write(to: URL(fileURLWithPath: args[1])) }
print(out.path)
