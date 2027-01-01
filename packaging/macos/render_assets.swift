import AppKit
import CoreGraphics
import Foundation

// Usage: swift render_assets.swift <logo_png_path> <out_dir> <version> [banner_path]
let args = CommandLine.arguments
guard args.count >= 4 else {
    fputs("Usage: swift render_assets.swift <logo.png> <out_dir> <version> [banner.jpg]\n", stderr)
    exit(1)
}
let logoPath = args[1]
let outDir = args[2]
let version = args[3]
let bannerPath: String? = args.count >= 5 ? args[4] : nil

let fm = FileManager.default
try? fm.createDirectory(atPath: outDir, withIntermediateDirectories: true)

guard let logoImage = NSImage(contentsOfFile: logoPath) else {
    fputs("Failed to load logo image at \(logoPath)\n", stderr)
    exit(1)
}
let bannerImage: NSImage? = bannerPath.flatMap { NSImage(contentsOfFile: $0) }

func makeBitmap(width: Int, height: Int, draw: (CGContext) -> Void) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: width,
        pixelsHigh: height,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: width * 4,
        bitsPerPixel: 32
    )!
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = ctx
    draw(ctx.cgContext)
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

func savePNG(_ rep: NSBitmapImageRep, to path: String) {
    guard let data = rep.representation(using: .png, properties: [:]) else {
        fputs("Failed to encode PNG \(path)\n", stderr)
        exit(1)
    }
    try! data.write(to: URL(fileURLWithPath: path))
}

func drawDMGBackground(scale: CGFloat) -> NSBitmapImageRep {
    let logW: CGFloat = 680
    let logH: CGFloat = 400
    let pxW = Int(logW * scale)
    let pxH = Int(logH * scale)

    return makeBitmap(width: pxW, height: pxH) { cg in
        cg.scaleBy(x: scale, y: scale)

        // Seamless pure black backdrop matching the upper area of dmg-banner.jpg
        cg.setFillColor(NSColor.black.cgColor)
        cg.fill(CGRect(x: 0, y: 0, width: logW, height: logH))

        // Draw companion sticker banner full-width along the bottom edge (AppKit bottom-left origin)
        if let banner = bannerImage, banner.size.width > 0 {
            let drawH = logW * (banner.size.height / banner.size.width)
            banner.draw(
                in: CGRect(x: 0, y: 0, width: logW, height: drawH),
                from: .zero,
                operation: .sourceOver,
                fraction: 1.0
            )
        }

        // Flip to top-left origin for simple minimalist arrow between icons (y = 132)
        cg.translateBy(x: 0, y: logH)
        cg.scaleBy(x: 1, y: -1)

        // Simple clean soft-white thin chevron arrow centered at (340, 132)
        cg.saveGState()
        cg.setStrokeColor(NSColor(srgbRed: 1.0, green: 1.0, blue: 1.0, alpha: 0.90).cgColor)
        cg.setLineWidth(2.8)
        cg.setLineCap(.round)
        cg.setLineJoin(.round)
        cg.move(to: CGPoint(x: 332, y: 118))
        cg.addLine(to: CGPoint(x: 348, y: 132))
        cg.addLine(to: CGPoint(x: 332, y: 146))
        cg.strokePath()
        cg.restoreGState()

        // Flip back to upright AppKit coords for crisp white SF Pro text
        cg.saveGState()
        cg.translateBy(x: 0, y: logH)
        cg.scaleBy(x: 1, y: -1)

        func drawWhiteAt(_ text: String, centerX: CGFloat, topY: CGFloat, font: NSFont, alpha: CGFloat) {
            let attrs: [NSAttributedString.Key: Any] = [
                .font: font,
                .foregroundColor: NSColor(srgbRed: 1.0, green: 1.0, blue: 1.0, alpha: alpha),
            ]
            let s = NSAttributedString(string: text, attributes: attrs)
            let sz = s.size()
            let rect = CGRect(x: centerX - sz.width / 2, y: logH - topY - sz.height, width: sz.width, height: sz.height)
            s.draw(in: rect)
        }

        // Crisp pure-white labels ABOVE each icon (avoids overlapping Finder's own Light-Mode black text below icons)
        drawWhiteAt(
            "Cat Cursor",
            centerX: 185,
            topY: 58,
            font: NSFont.systemFont(ofSize: 14, weight: .semibold),
            alpha: 1.0
        )
        drawWhiteAt(
            "Applications",
            centerX: 495,
            topY: 58,
            font: NSFont.systemFont(ofSize: 14, weight: .semibold),
            alpha: 1.0
        )
        drawWhiteAt(
            "Drag to Applications",
            centerX: logW / 2,
            topY: 154,
            font: NSFont.systemFont(ofSize: 12, weight: .medium),
            alpha: 0.85
        )
        cg.restoreGState()
    }
}

let bg1x = drawDMGBackground(scale: 1.0)
bg1x.size = NSSize(width: 680, height: 400)
savePNG(bg1x, to: "\(outDir)/dmg-background.png")

let bg2x = drawDMGBackground(scale: 2.0)
// Set logical point size so 1360x800 px renders as true 144-DPI Retina @2x at 680x400 pt in Finder
bg2x.size = NSSize(width: 680, height: 400)
savePNG(bg2x, to: "\(outDir)/dmg-background@2x.png")

// Build custom mounted DMG volume iconset (.VolumeIcon.icns)
let iconsetDir = "\(outDir)/VolumeIcon.iconset"
try? fm.removeItem(atPath: iconsetDir)
try? fm.createDirectory(atPath: iconsetDir, withIntermediateDirectories: true)

func drawVolumeIcon(px: Int) -> NSBitmapImageRep {
    let s = CGFloat(px) / 512.0
    return makeBitmap(width: px, height: px) { cg in
        cg.scaleBy(x: s, y: s)

        // Subtle drop shadow under disk body
        let bodyRect = CGRect(x: 78, y: 56, width: 356, height: 396)
        let bodyPath = CGPath(roundedRect: bodyRect, cornerWidth: 66, cornerHeight: 66, transform: nil)
        cg.saveGState()
        cg.setShadow(offset: CGSize(width: 0, height: -14), blur: 28, color: NSColor.black.withAlphaComponent(0.45).cgColor)
        cg.setFillColor(NSColor(srgbRed: 0x16/255.0, green: 0x14/255.0, blue: 0x12/255.0, alpha: 1.0).cgColor)
        cg.addPath(bodyPath)
        cg.fillPath()
        cg.restoreGState()

        // Upper metallic obsidian face
        let faceRect = CGRect(x: 86, y: 112, width: 340, height: 330)
        let facePath = CGPath(roundedRect: faceRect, cornerWidth: 56, cornerHeight: 56, transform: nil)
        let cs = CGColorSpaceCreateDeviceRGB()
        let faceGrad = CGGradient(
            colorsSpace: cs,
            colors: [
                NSColor(srgbRed: 0x35/255.0, green: 0x31/255.0, blue: 0x2C/255.0, alpha: 1.0).cgColor,
                NSColor(srgbRed: 0x18/255.0, green: 0x16/255.0, blue: 0x14/255.0, alpha: 1.0).cgColor,
            ] as CFArray,
            locations: [0, 1]
        )!
        cg.saveGState()
        cg.addPath(facePath)
        cg.clip()
        cg.drawLinearGradient(faceGrad, start: CGPoint(x: 256, y: 442), end: CGPoint(x: 256, y: 112), options: [])
        cg.restoreGState()

        // Rim border
        cg.setStrokeColor(NSColor(srgbRed: 1, green: 1, blue: 1, alpha: 0.16).cgColor)
        cg.setLineWidth(4)
        cg.addPath(bodyPath)
        cg.strokePath()

        // Warm gold indicator slot along lower front edge
        let slotRect = CGRect(x: 132, y: 76, width: 248, height: 14)
        let slotPath = CGPath(roundedRect: slotRect, cornerWidth: 7, cornerHeight: 7, transform: nil)
        cg.setFillColor(NSColor(srgbRed: 0xE5/255.0, green: 0xB4/255.0, blue: 0x37/255.0, alpha: 0.92).cgColor)
        cg.addPath(slotPath)
        cg.fillPath()

        // Stamp Windows Cat Cursor logo in center of disk face
        let logoSize: CGFloat = 248
        let logoRect = CGRect(x: (512 - logoSize) / 2, y: 152, width: logoSize, height: logoSize)
        logoImage.draw(in: logoRect, from: .zero, operation: .sourceOver, fraction: 1.0)
    }
}

let sizes: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]
for (name, px) in sizes {
    savePNG(drawVolumeIcon(px: px), to: "\(iconsetDir)/\(name)")
}

print("Rendered DMG backgrounds and VolumeIcon.iconset into \(outDir)")
