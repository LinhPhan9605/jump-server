#!/usr/bin/env swift
// Generates the macOS JumpServer App Icon:
//   - assets/AppIcon-1024.png  (1024x1024 Retina master)
//   - assets/app_icon_128.rgba (128x128 raw RGBA embedded by eframe ViewportBuilder)

import AppKit
import CoreGraphics
import Foundation

func renderIcon(size: Int) -> CGImage {
    let s = CGFloat(size)
    let colorSpace = CGColorSpaceCreateDeviceRGB()
    let bitmapInfo = CGImageAlphaInfo.premultipliedLast.rawValue
    guard let ctx = CGContext(
        data: nil,
        width: size,
        height: size,
        bitsPerComponent: 8,
        bytesPerRow: size * 4,
        space: colorSpace,
        bitmapInfo: bitmapInfo
    ) else {
        fatalError("Failed to create CGContext")
    }

    ctx.setAllowsAntialiasing(true)
    ctx.setShouldAntialias(true)
    ctx.interpolationQuality = .high

    // Flip to top-left origin for intuitive geometry
    ctx.translateBy(x: 0, y: s)
    ctx.scaleBy(x: 1, y: -1)

    // macOS Big Sur / Sequoia icon safe area: 824x824 centered in 1024x1024
    let pad = s * (100.0 / 1024.0)
    let cardRect = CGRect(x: pad, y: pad, width: s - pad * 2.0, height: s - pad * 2.0)
    let radius = cardRect.width * 0.225
    let cardPath = CGPath(roundedRect: cardRect, cornerWidth: radius, cornerHeight: radius, transform: nil)

    // Soft outer drop shadow
    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -s * 0.018),
        blur: s * 0.032,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.45)
    )
    ctx.addPath(cardPath)
    ctx.setFillColor(CGColor(red: 0.06, green: 0.09, blue: 0.16, alpha: 1.0))
    ctx.fillPath()
    ctx.restoreGState()

    // Clip to rounded squircle card
    ctx.saveGState()
    ctx.addPath(cardPath)
    ctx.clip()

    // Deep midnight-navy gradient background
    let bgColors = [
        CGColor(red: 0.11, green: 0.16, blue: 0.26, alpha: 1.0),
        CGColor(red: 0.05, green: 0.08, blue: 0.14, alpha: 1.0),
    ] as CFArray
    if let bgGrad = CGGradient(colorsSpace: colorSpace, colors: bgColors, locations: [0.0, 1.0]) {
        ctx.drawLinearGradient(
            bgGrad,
            start: CGPoint(x: s * 0.5, y: cardRect.minY),
            end: CGPoint(x: s * 0.5, y: cardRect.maxY),
            options: []
        )
    }

    // Subtle radial amber-sky glow behind the emblem
    let glowColors = [
        CGColor(red: 0.96, green: 0.62, blue: 0.04, alpha: 0.28),
        CGColor(red: 0.06, green: 0.65, blue: 0.91, alpha: 0.10),
        CGColor(red: 0.05, green: 0.08, blue: 0.14, alpha: 0.0),
    ] as CFArray
    if let glow = CGGradient(colorsSpace: colorSpace, colors: glowColors, locations: [0.0, 0.55, 1.0]) {
        ctx.drawRadialGradient(
            glow,
            startCenter: CGPoint(x: s * 0.5, y: s * 0.47),
            startRadius: 0,
            endCenter: CGPoint(x: s * 0.5, y: s * 0.47),
            endRadius: cardRect.width * 0.52,
            options: []
        )
    }

    // Subtle geometric grid dots in background for technical polish
    ctx.setFillColor(CGColor(red: 0.58, green: 0.72, blue: 0.90, alpha: 0.08))
    let gridStep = cardRect.width / 10.0
    for gx in 1..<10 {
        for gy in 1..<10 {
            let dotX = cardRect.minX + CGFloat(gx) * gridStep
            let dotY = cardRect.minY + CGFloat(gy) * gridStep
            let dotR = max(1.0, s * 0.004)
            ctx.fillEllipse(in: CGRect(x: dotX - dotR, y: dotY - dotR, width: dotR * 2, height: dotR * 2))
        }
    }

    // Center low-poly amber hexagon emblem (JumpServer signature)
    let cx = s * 0.5
    let cy = s * 0.505
    let r = cardRect.width * 0.345

    let top = CGPoint(x: cx, y: cy - r)
    let rightTop = CGPoint(x: cx + r * 0.90, y: cy - r * 0.34)
    let rightBot = CGPoint(x: cx + r * 0.72, y: cy + r * 0.74)
    let bot = CGPoint(x: cx, y: cy + r * 0.98)
    let leftBot = CGPoint(x: cx - r * 0.72, y: cy + r * 0.74)
    let leftTop = CGPoint(x: cx - r * 0.90, y: cy - r * 0.34)
    let mid = CGPoint(x: cx, y: cy + r * 0.02)

    func fillPoly(_ pts: [CGPoint], colors: [CGColor], start: CGPoint, end: CGPoint) {
        ctx.saveGState()
        let path = CGMutablePath()
        path.addLines(between: pts)
        path.closeSubpath()
        ctx.addPath(path)
        ctx.clip()
        if let grad = CGGradient(colorsSpace: colorSpace, colors: colors as CFArray, locations: [0.0, 1.0]) {
            ctx.drawLinearGradient(grad, start: start, end: end, options: [])
        }
        ctx.restoreGState()
    }

    // Emblem shadow
    ctx.saveGState()
    let fullHex = CGMutablePath()
    fullHex.addLines(between: [top, rightTop, rightBot, bot, leftBot, leftTop])
    fullHex.closeSubpath()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -s * 0.014),
        blur: s * 0.028,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.45)
    )
    ctx.addPath(fullHex)
    ctx.setFillColor(CGColor(red: 0.95, green: 0.55, blue: 0.05, alpha: 1.0))
    ctx.fillPath()
    ctx.restoreGState()

    // Top bright gold facet
    fillPoly(
        [top, rightTop, mid, leftTop],
        colors: [
            CGColor(red: 0.99, green: 0.84, blue: 0.30, alpha: 1.0),
            CGColor(red: 0.96, green: 0.62, blue: 0.05, alpha: 1.0),
        ],
        start: top,
        end: mid
    )
    // Left warm amber facet
    fillPoly(
        [leftTop, mid, bot, leftBot],
        colors: [
            CGColor(red: 0.96, green: 0.62, blue: 0.05, alpha: 1.0),
            CGColor(red: 0.85, green: 0.46, blue: 0.02, alpha: 1.0),
        ],
        start: leftTop,
        end: bot
    )
    // Right deep orange facet
    fillPoly(
        [rightTop, rightBot, bot, mid],
        colors: [
            CGColor(red: 0.91, green: 0.42, blue: 0.04, alpha: 1.0),
            CGColor(red: 0.72, green: 0.27, blue: 0.03, alpha: 1.0),
        ],
        start: rightTop,
        end: bot
    )

    // Crisp luminous white tunnel jump-bridge icon inside the emblem
    let lineW = s * 0.030
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)

    // Bridge jump arc from left port node -> over jump arch -> right port node
    let leftNode = CGPoint(x: cx - r * 0.48, y: cy + r * 0.22)
    let rightNode = CGPoint(x: cx + r * 0.48, y: cy + r * 0.22)
    let archCtrl = CGPoint(x: cx, y: cy - r * 0.52)

    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -s * 0.006),
        blur: s * 0.015,
        color: CGColor(red: 0.05, green: 0.08, blue: 0.14, alpha: 0.40)
    )
    ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.96))
    ctx.setLineWidth(lineW)
    ctx.move(to: leftNode)
    ctx.addQuadCurve(to: rightNode, control: archCtrl)
    ctx.strokePath()

    // Base horizontal tunnel line
    ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.72))
    ctx.setLineWidth(lineW * 0.62)
    ctx.move(to: CGPoint(x: leftNode.x - r * 0.04, y: leftNode.y + r * 0.26))
    ctx.addLine(to: CGPoint(x: rightNode.x + r * 0.04, y: rightNode.y + r * 0.26))
    ctx.strokePath()

    // Port endpoint circles (sky-white glowing nodes)
    let nodeR = s * 0.038
    for pt in [leftNode, rightNode] {
        ctx.setFillColor(CGColor(red: 0.07, green: 0.11, blue: 0.20, alpha: 1.0))
        ctx.fillEllipse(in: CGRect(x: pt.x - nodeR, y: pt.y - nodeR, width: nodeR * 2, height: nodeR * 2))
        ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 1.0))
        ctx.setLineWidth(lineW * 0.70)
        ctx.strokeEllipse(in: CGRect(x: pt.x - nodeR, y: pt.y - nodeR, width: nodeR * 2, height: nodeR * 2))
    }

    // Center top jump-host apex node (bright sky cyan)
    let apexPt = CGPoint(x: cx, y: cy - r * 0.15)
    let apexR = s * 0.044
    ctx.setFillColor(CGColor(red: 0.22, green: 0.74, blue: 0.97, alpha: 1.0))
    ctx.fillEllipse(in: CGRect(x: apexPt.x - apexR, y: apexPt.y - apexR, width: apexR * 2, height: apexR * 2))
    ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 1.0))
    ctx.setLineWidth(lineW * 0.65)
    ctx.strokeEllipse(in: CGRect(x: apexPt.x - apexR, y: apexPt.y - apexR, width: apexR * 2, height: apexR * 2))
    ctx.restoreGState()

    // Crisp subtle glass inner border around squircle
    ctx.addPath(cardPath)
    ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.16))
    ctx.setLineWidth(max(1.5, s * 0.004))
    ctx.strokePath()

    ctx.restoreGState()

    guard let img = ctx.makeImage() else {
        fatalError("Failed to create CGImage")
    }
    return img
}

func savePNG(_ image: CGImage, to url: URL) throws {
    let rep = NSBitmapImageRep(cgImage: image)
    guard let data = rep.representation(using: .png, properties: [:]) else {
        fatalError("Failed to encode PNG")
    }
    try data.write(to: url)
}

func saveRawRGBA(_ image: CGImage, to url: URL) throws {
    let width = image.width
    let height = image.height
    var raw = [UInt8](repeating: 0, count: width * height * 4)
    let colorSpace = CGColorSpaceCreateDeviceRGB()
    // Non-premultiplied RGBA for egui::IconData
    let bitmapInfo = CGImageAlphaInfo.last.rawValue
    guard let ctx = CGContext(
        data: &raw,
        width: width,
        height: height,
        bitsPerComponent: 8,
        bytesPerRow: width * 4,
        space: colorSpace,
        bitmapInfo: bitmapInfo
    ) else {
        // Fallback: read premultiplied and unpremultiply
        var premul = [UInt8](repeating: 0, count: width * height * 4)
        guard let pctx = CGContext(
            data: &premul,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: width * 4,
            space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            fatalError("Failed to create RGBA context")
        }
        pctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        for i in stride(from: 0, to: premul.count, by: 4) {
            let a = premul[i + 3]
            if a == 0 {
                raw[i] = 0; raw[i + 1] = 0; raw[i + 2] = 0; raw[i + 3] = 0
            } else if a == 255 {
                raw[i] = premul[i]; raw[i + 1] = premul[i + 1]; raw[i + 2] = premul[i + 2]; raw[i + 3] = 255
            } else {
                let af = Float(a) / 255.0
                raw[i] = UInt8(min(255, Int(Float(premul[i]) / af)))
                raw[i + 1] = UInt8(min(255, Int(Float(premul[i + 1]) / af)))
                raw[i + 2] = UInt8(min(255, Int(Float(premul[i + 2]) / af)))
                raw[i + 3] = a
            }
        }
        try Data(raw).write(to: url)
        return
    }
    ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    try Data(raw).write(to: url)
}

let args = CommandLine.arguments
let outDir = args.count > 1 ? args[1] : "assets"
let outURL = URL(fileURLWithPath: outDir, isDirectory: true)
try FileManager.default.createDirectory(at: outURL, withIntermediateDirectories: true)

let master = renderIcon(size: 1024)
try savePNG(master, to: outURL.appendingPathComponent("AppIcon-1024.png"))

let small128 = renderIcon(size: 128)
try saveRawRGBA(small128, to: outURL.appendingPathComponent("app_icon_128.rgba"))

let retina256 = renderIcon(size: 256)
try saveRawRGBA(retina256, to: outURL.appendingPathComponent("app_icon_256.rgba"))

print("Generated AppIcon-1024.png, app_icon_128.rgba and app_icon_256.rgba in \(outDir)")
