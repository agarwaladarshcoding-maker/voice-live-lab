// The app icon: the Plum logo mark (three rounded bars + teal dot) on a dark night-sky plate.
// Usage (from app/): swift bundle/icon.swift && iconutil -c icns <printed folder> -o bundle/AppIcon.icns
// Every size is drawn on its own; small ones are snapped to whole pixels.
import AppKit

func color(_ hex: Int, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 255) / 255, green: CGFloat((hex >> 8) & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: a)
}
let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
func gradient(_ stops: [(Int, CGFloat, CGFloat)]) -> CGGradient {
    CGGradient(colorsSpace: srgb, colors: stops.map { color($0.0, $0.1) } as CFArray, locations: stops.map { $0.2 })!
}

// Plum tokens (app/DESIGN.md Section 2).
let NIGHT = 0x1b1438
let SIDEBAR = 0x191219
let NEB1 = 0x765384
let NEB2 = 0x542a69
let EDGE = 0x5a5461
let HAIRLINE = 0x332d39
let TEXT = 0xe2e1e5
let LINK = 0x4aa49e

func draw(_ px: Int) -> Data {
    let c = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0, space: srgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let s = CGFloat(px), k = s / 1024, small = px <= 32, mid = px <= 64
    // Plate: Apple's grid is 824 of 1024 with room for the shadow; tiny sizes use more of the canvas.
    let inset = px <= 16 ? 1 : px <= 32 ? (s * 0.0625).rounded() : 100 * k
    let plate = CGRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
    let radius = plate.width * 0.2247
    let shape = CGPath(roundedRect: plate, cornerWidth: radius, cornerHeight: radius, transform: nil)

    c.saveGState()
    if !small {
        c.setShadow(offset: CGSize(width: 0, height: -10 * k), blur: 22 * k, color: color(0x000000, 0.36))
    }
    c.addPath(shape)
    c.setFillColor(color(SIDEBAR))
    c.fillPath()
    c.restoreGState()

    c.saveGState()
    c.addPath(shape)
    c.clip()

    // Base Plum night → sidebar vertical gradient.
    c.drawLinearGradient(
        gradient([(NIGHT, 1, 0), (0x1b152a, 1, 0.55), (SIDEBAR, 1, 1)]),
        start: CGPoint(x: plate.midX, y: plate.maxY),
        end: CGPoint(x: plate.midX, y: plate.minY),
        options: []
    )

    // Subtle nebula glow inspired by app/DESIGN.md Section 9 (.night-sky).
    let ne1 = CGPoint(x: plate.minX + plate.width * 0.80, y: plate.minY + plate.height * 0.84)
    c.drawRadialGradient(
        gradient([(NEB2, small ? 0.55 : 0.72, 0), (NEB2, 0.22, 0.5), (NEB2, 0, 1)]),
        startCenter: ne1, startRadius: 0, endCenter: ne1, endRadius: plate.width * 0.72, options: []
    )
    let ne2 = CGPoint(x: plate.minX + plate.width * 0.74, y: plate.minY + plate.height * 0.88)
    c.drawRadialGradient(
        gradient([(NEB1, small ? 0.34 : 0.46, 0), (NEB1, 0.12, 0.55), (NEB1, 0, 1)]),
        startCenter: ne2, startRadius: 0, endCenter: ne2, endRadius: plate.width * 0.48, options: []
    )
    if !small {
        let sw = CGPoint(x: plate.minX + plate.width * 0.22, y: plate.minY + plate.height * 0.18)
        c.drawRadialGradient(
            gradient([(NEB1, 0.26, 0), (NEB2, 0.08, 0.55), (NEB2, 0, 1)]),
            startCenter: sw, startRadius: 0, endCenter: sw, endRadius: plate.width * 0.46, options: []
        )
        // Very soft glow behind the teal dot so the accent feels anchored to the sky.
        let dotGlow = CGPoint(x: plate.minX + plate.width * 0.72, y: plate.minY + plate.height * 0.71)
        c.drawRadialGradient(
            gradient([(LINK, 0.16, 0), (LINK, 0, 1)]),
            startCenter: dotGlow, startRadius: 0, endCenter: dotGlow, endRadius: plate.width * 0.26, options: []
        )
    }

    // Delicate inner edge so the dark plate holds cleanly against dark wallpapers and the Dock.
    if px >= 16 {
        let edgeW = small ? 1 : max(1, (plate.width * 0.008).rounded())
        let edgeRect = plate.insetBy(dx: edgeW / 2, dy: edgeW / 2)
        let edgePath = CGPath(roundedRect: edgeRect, cornerWidth: max(0, radius - edgeW / 2), cornerHeight: max(0, radius - edgeW / 2), transform: nil)
        c.addPath(edgePath)
        c.setStrokeColor(color(px <= 32 ? HAIRLINE : EDGE, px <= 32 ? 0.9 : 0.45))
        c.setLineWidth(edgeW)
        c.strokePath()
    }

    // Plum Logo Mark (app/DESIGN.md Section 5 "Logo Mark", app/ui/app.html ICONS.logo).
    // 24x24 SVG coordinates (top-left origin):
    //   Bar 1: (2, 9), 4x8, r=2, fill #e2e1e5
    //   Bar 2: (8, 4), 4x16, r=2, fill #e2e1e5
    //   Bar 3: (14, 8), 4x10, r=2, fill #e2e1e5
    //   Dot:   (18, 3), 5x5 circle, fill #4aa49e
    if px <= 16 {
        // Whole-pixel snap for 16x16.
        c.setFillColor(color(TEXT))
        c.fill(CGRect(x: 3, y: 5, width: 2, height: 4))
        c.fill(CGRect(x: 6, y: 3, width: 2, height: 8))
        c.fill(CGRect(x: 9, y: 4, width: 2, height: 5))
        c.setFillColor(color(LINK))
        c.fillEllipse(in: CGRect(x: 11, y: 10, width: 2, height: 2))
    } else if px <= 32 {
        // Crisp rounded whole-pixel geometry for 32x32.
        let bars: [CGRect] = [
            CGRect(x: 6, y: 11, width: 4, height: 8),
            CGRect(x: 12, y: 6, width: 4, height: 16),
            CGRect(x: 18, y: 10, width: 4, height: 10),
        ]
        c.setFillColor(color(TEXT))
        for b in bars {
            c.addPath(CGPath(roundedRect: b, cornerWidth: 2, cornerHeight: 2, transform: nil))
            c.fillPath()
        }
        c.setFillColor(color(LINK))
        c.fillEllipse(in: CGRect(x: 22, y: 20, width: 5, height: 5))
    } else {
        // Exact 24x24 vector coordinates centered optically on bounding box (x: 2..23, y: 3..20).
        let unit = (plate.width * (mid ? 0.68 : 0.64)) / 21.0
        let cx = plate.midX
        let cy = plate.midY
        let boxMidX: CGFloat = 12.5
        let boxMidY: CGFloat = 11.5
        func svgRect(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> CGRect {
            let rx = cx + (x - boxMidX) * unit
            let ry = cy - (y + h - boxMidY) * unit
            return CGRect(x: rx, y: ry, width: w * unit, height: h * unit)
        }

        let bars: [(CGFloat, CGFloat, CGFloat, CGFloat)] = [
            (2, 9, 4, 8),
            (8, 4, 4, 16),
            (14, 8, 4, 10),
        ]
        let r = 2.0 * unit
        c.setFillColor(color(TEXT))
        for (x, y, w, h) in bars {
            c.addPath(CGPath(roundedRect: svgRect(x, y, w, h), cornerWidth: r, cornerHeight: r, transform: nil))
            c.fillPath()
        }
        c.setFillColor(color(LINK))
        c.fillEllipse(in: svgRect(18, 3, 5, 5))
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
