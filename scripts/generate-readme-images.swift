#!/usr/bin/env swift
// Generates 3 clean, high-resolution, publication-grade macOS preview screenshots
// for JumpServer's README.md (100% synthetic RFC 5737 demo data, zero real hosts, English UI).

import AppKit
import CoreGraphics
import Foundation

struct RGB {
    let r: CGFloat
    let g: CGFloat
    let b: CGFloat
    let a: CGFloat

    init(_ hex: UInt32, alpha: CGFloat = 1.0) {
        self.r = CGFloat((hex >> 16) & 0xFF) / 255.0
        self.g = CGFloat((hex >> 8) & 0xFF) / 255.0
        self.b = CGFloat(hex & 0xFF) / 255.0
        self.a = alpha
    }

    var cg: CGColor { CGColor(red: r, green: g, blue: b, alpha: a) }
    var ns: NSColor { NSColor(calibratedRed: r, green: g, blue: b, alpha: a) }
}

func makeCanvas(width: Int, height: Int, draw: (CGContext, CGFloat, CGFloat) -> Void) -> CGImage {
    let w = CGFloat(width)
    let h = CGFloat(height)
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: width,
        pixelsHigh: height,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .calibratedRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!
    NSGraphicsContext.saveGraphicsState()
    let nsCtx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = nsCtx
    let cg = nsCtx.cgContext
    cg.setAllowsAntialiasing(true)
    cg.setShouldAntialias(true)
    // Flip to top-left origin for layout convenience
    cg.translateBy(x: 0, y: h)
    cg.scaleBy(x: 1, y: -1)
    draw(cg, w, h)
    NSGraphicsContext.restoreGraphicsState()
    return rep.cgImage!
}

func fillRounded(_ cg: CGContext, _ rect: CGRect, r: CGFloat, color: RGB) {
    let path = CGPath(roundedRect: rect, cornerWidth: r, cornerHeight: r, transform: nil)
    cg.addPath(path)
    cg.setFillColor(color.cg)
    cg.fillPath()
}

func strokeRounded(_ cg: CGContext, _ rect: CGRect, r: CGFloat, color: RGB, lw: CGFloat = 1.2) {
    let path = CGPath(roundedRect: rect, cornerWidth: r, cornerHeight: r, transform: nil)
    cg.addPath(path)
    cg.setStrokeColor(color.cg)
    cg.setLineWidth(lw)
    cg.strokePath()
}

func drawText(_ text: String, x: CGFloat, y: CGFloat, size: CGFloat, weight: NSFont.Weight = .regular, color: RGB, mono: Bool = false) {
    let font = mono
        ? NSFont.monospacedSystemFont(ofSize: size, weight: weight)
        : NSFont.systemFont(ofSize: size, weight: weight)
    let attrs: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: color.ns,
    ]
    let nsStr = NSAttributedString(string: text, attributes: attrs)
    let ctx = NSGraphicsContext.current!.cgContext
    ctx.saveGState()
    ctx.translateBy(x: x, y: y + size * 1.15)
    ctx.scaleBy(x: 1, y: -1)
    nsStr.draw(at: .zero)
    ctx.restoreGState()
}

func drawCenteredText(_ text: String, rect: CGRect, size: CGFloat, weight: NSFont.Weight = .semibold, color: RGB, mono: Bool = false) {
    let font = mono
        ? NSFont.monospacedSystemFont(ofSize: size, weight: weight)
        : NSFont.systemFont(ofSize: size, weight: weight)
    let attrs: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: color.ns,
    ]
    let nsStr = NSAttributedString(string: text, attributes: attrs)
    let sz = nsStr.size()
    let tx = rect.midX - sz.width * 0.5
    let ty = rect.midY - sz.height * 0.5
    let ctx = NSGraphicsContext.current!.cgContext
    ctx.saveGState()
    ctx.translateBy(x: tx, y: ty + sz.height * 0.92)
    ctx.scaleBy(x: 1, y: -1)
    nsStr.draw(at: .zero)
    ctx.restoreGState()
}

func drawWindowFrame(_ cg: CGContext, w: CGFloat, h: CGFloat, title: String) {
    let cs = CGColorSpaceCreateDeviceRGB()
    let bg = [RGB(0x0B1120).cg, RGB(0x111827).cg] as CFArray
    if let grad = CGGradient(colorsSpace: cs, colors: bg, locations: [0, 1]) {
        cg.drawLinearGradient(grad, start: CGPoint(x: 0, y: 0), end: CGPoint(x: w, y: h), options: [])
    }

    let win = CGRect(x: 36, y: 30, width: w - 72, height: h - 60)
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -12), blur: 32, color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.55))
    fillRounded(cg, win, r: 16, color: RGB(0x14171F))
    cg.restoreGState()

    // Titlebar
    let tb = CGRect(x: win.minX, y: win.minY, width: win.width, height: 40)
    fillRounded(cg, CGRect(x: tb.minX, y: tb.minY, width: tb.width, height: 48), r: 16, color: RGB(0x2A2A2D))
    cg.setFillColor(RGB(0x2A2A2D).cg)
    cg.fill(CGRect(x: tb.minX, y: tb.minY + 24, width: tb.width, height: 16))
    cg.setStrokeColor(RGB(0x36363A).cg)
    cg.setLineWidth(1)
    cg.move(to: CGPoint(x: tb.minX, y: tb.maxY))
    cg.addLine(to: CGPoint(x: tb.maxX, y: tb.maxY))
    cg.strokePath()

    // Traffic lights
    let dots: [(CGFloat, RGB)] = [(0, RGB(0xFF5F56)), (22, RGB(0xFFBD2E)), (44, RGB(0x27C93F))]
    for (dx, col) in dots {
        cg.setFillColor(col.cg)
        cg.fillEllipse(in: CGRect(x: tb.minX + 18 + dx, y: tb.minY + 14, width: 12, height: 12))
    }
    drawCenteredText(title, rect: tb, size: 13, weight: .medium, color: RGB(0xC5CAD3))
    strokeRounded(cg, win, r: 16, color: RGB(0x3D4352), lw: 1.2)
}

func loadAppIcon() -> CGImage? {
    let iconPath = CommandLine.arguments.count > 2
        ? CommandLine.arguments[2]
        : "assets/AppIcon-1024.png"
    guard let nsImg = NSImage(contentsOfFile: iconPath) else {
        return nil
    }
    var rect = CGRect(x: 0, y: 0, width: 1024, height: 1024)
    return nsImg.cgImage(forProposedRect: &rect, context: nil, hints: nil)
}

let sharedAppIcon: CGImage? = loadAppIcon()

func drawSidebar(_ cg: CGContext, origin: CGPoint, height: CGFloat, activeNav: Int) {
    let sb = CGRect(x: origin.x, y: origin.y, width: 252, height: height)
    cg.setFillColor(RGB(0x252527).cg)
    cg.fill(sb)
    cg.setStrokeColor(RGB(0x36363A).cg)
    cg.setLineWidth(1)
    cg.move(to: CGPoint(x: sb.maxX, y: sb.minY))
    cg.addLine(to: CGPoint(x: sb.maxX, y: sb.maxY))
    cg.strokePath()

    // Nav items
    let navs: [(String, RGB)] = [
        ("Hosts (Terminal)  (6)", RGB(0x4ADE80)),
        ("Port Forwarding  (4)", RGB(0x38BDF8)),
        ("Active Tunnels  (2)", RGB(0x4ADE80)),
    ]
    for (i, (label, dotCol)) in navs.enumerated() {
        let r = CGRect(x: sb.minX + 14, y: sb.minY + 14 + CGFloat(i) * 38, width: sb.width - 28, height: 32)
        if i == activeNav {
            fillRounded(cg, r, r: 8, color: RGB(0x363B47))
        }
        cg.setFillColor(dotCol.cg)
        cg.fillEllipse(in: CGRect(x: r.minX + 12, y: r.midY - 4, width: 8, height: 8))
        drawText(label, x: r.minX + 28, y: r.minY + 8, size: 12.5, weight: i == activeNav ? .semibold : .medium, color: i == activeNav ? RGB(0xFFFFFF) : RGB(0x9CA3AF))
    }

    // Center real AppIcon matching external macOS bundle icon
    let cx = sb.midX
    let cy = sb.minY + 186
    if let iconCG = sharedAppIcon {
        let iconSize: CGFloat = 90
        let iconRect = CGRect(x: cx - iconSize * 0.5, y: cy - iconSize * 0.5, width: iconSize, height: iconSize)
        cg.saveGState()
        cg.interpolationQuality = .high
        cg.translateBy(x: 0, y: iconRect.minY + iconRect.maxY)
        cg.scaleBy(x: 1, y: -1)
        cg.draw(iconCG, in: iconRect)
        cg.restoreGState()
    }

    drawCenteredText("JumpServer", rect: CGRect(x: sb.minX, y: cy + 46, width: sb.width, height: 26), size: 21, weight: .bold, color: RGB(0xECEEF2))
    drawCenteredText("Version 0.2.6", rect: CGRect(x: sb.minX, y: cy + 72, width: sb.width, height: 18), size: 12, weight: .regular, color: RGB(0x8E929B))
    let updBtn = CGRect(x: cx - 60, y: cy + 94, width: 120, height: 22)
    fillRounded(cg, updBtn, r: 11, color: RGB(0x282A31))
    drawCenteredText("Check for updates", rect: updBtn, size: 10.5, weight: .medium, color: RGB(0x9CA3AF))
    drawCenteredText("10 profiles • 2 active", rect: CGRect(x: sb.minX, y: cy + 122, width: sb.width, height: 18), size: 12, weight: .medium, color: RGB(0x4ADE80))

    // Env filter pills
    drawText("ENVIRONMENT", x: sb.minX + 18, y: cy + 150, size: 10.5, weight: .bold, color: RGB(0x8E929B))
    let pills: [(String, RGB, RGB, CGFloat, CGFloat)] = [
        ("All", RGB(0x0284C7), RGB(0xFFFFFF), 0, 42),
        ("production", RGB(0x6E2628), RGB(0xF59E9E), 50, 78),
        ("staging", RGB(0x1F4675), RGB(0x8BC4FF), 136, 62),
        ("development", RGB(0x155450), RGB(0x6EE7DF), 0, 88),
        ("local", RGB(0x234F2B), RGB(0x86EFAC), 96, 52),
    ]
    for (idx, (t, bg, fg, dx, pw)) in pills.enumerated() {
        let row = idx < 3 ? 0 : 1
        let pr = CGRect(x: sb.minX + 18 + dx, y: cy + 170 + CGFloat(row) * 30, width: pw, height: 24)
        fillRounded(cg, pr, r: 6, color: bg)
        drawCenteredText(t, rect: pr, size: 11, weight: .semibold, color: fg)
    }

    // Bottom: Language switcher + Copy JSON Config + Vault encryption label
    let langY = sb.maxY - 114
    let segW = (sb.width - 42) * 0.5
    let viBtn = CGRect(x: sb.minX + 18, y: langY, width: segW, height: 26)
    fillRounded(cg, viBtn, r: 8, color: RGB(0x2B2D35))
    drawCenteredText("Tiếng Việt", rect: viBtn, size: 11, weight: .semibold, color: RGB(0x8E929B))
    let enBtn = CGRect(x: viBtn.maxX + 6, y: langY, width: segW, height: 26)
    fillRounded(cg, enBtn, r: 8, color: RGB(0x0284C7))
    drawCenteredText("English", rect: enBtn, size: 11, weight: .semibold, color: RGB(0xFFFFFF))

    let btnR = CGRect(x: sb.minX + 18, y: sb.maxY - 78, width: sb.width - 36, height: 34)
    fillRounded(cg, btnR, r: 17, color: RGB(0x2F2F33))
    strokeRounded(cg, btnR, r: 17, color: RGB(0x3F424A))
    drawCenteredText("Copy JSON Config", rect: btnR, size: 12.5, weight: .medium, color: RGB(0xECEEF2))

    drawCenteredText("ChaCha20-Poly1305 Encrypted", rect: CGRect(x: sb.minX, y: sb.maxY - 34, width: sb.width, height: 20), size: 11, weight: .semibold, color: RGB(0x4ADE80))
}

// === SCREENSHOT 1: Unified Termius-style Port Forwarding Grid + Tunnel Details + Log Drawer ===
func renderHeroPortForwarding() -> CGImage {
    makeCanvas(width: 1280, height: 760) { cg, w, h in
        drawWindowFrame(cg, w: w, h: h, title: "JumpServer — SSH Hosts & Port Forwarding Manager")
        let contentOrigin = CGPoint(x: 36, y: 70)
        let contentH = h - 100
        drawSidebar(cg, origin: contentOrigin, height: contentH, activeNav: 1)

        let gridX = contentOrigin.x + 252
        let rightW: CGFloat = 296
        let gridW = (w - 72) - 252 - rightW
        let topY = contentOrigin.y
        let logH: CGFloat = 174
        let upperH = contentH - logH

        // Center dark background
        cg.setFillColor(RGB(0x14171F).cg)
        cg.fill(CGRect(x: gridX, y: topY, width: gridW, height: upperH))

        // Top Search Bar
        let qBar = CGRect(x: gridX + 20, y: topY + 16, width: gridW - 40, height: 38)
        fillRounded(cg, qBar, r: 10, color: RGB(0x212634))
        strokeRounded(cg, qBar, r: 10, color: RGB(0x30374A))
        drawText("Search port forwarding by name, host, port...", x: qBar.minX + 16, y: qBar.minY + 11, size: 12.5, color: RGB(0x8E929B))
        let logBtn = CGRect(x: qBar.maxX - 86, y: qBar.minY + 6, width: 76, height: 26)
        fillRounded(cg, logBtn, r: 6, color: RGB(0x2A3040))
        drawCenteredText("HIDE LOG", rect: logBtn, size: 10.5, weight: .bold, color: RGB(0x38BDF8))

        // Action bar: + NEW TUNNEL | K8s+ | hint
        let newBtn = CGRect(x: gridX + 20, y: topY + 68, width: 122, height: 30)
        fillRounded(cg, newBtn, r: 8, color: RGB(0x16A34A))
        drawCenteredText("+ NEW TUNNEL", rect: newBtn, size: 11.5, weight: .bold, color: RGB(0xFFFFFF))

        let k8sBtn = CGRect(x: newBtn.maxX + 8, y: topY + 68, width: 52, height: 30)
        fillRounded(cg, k8sBtn, r: 8, color: RGB(0x252B3B))
        drawCenteredText("K8s+", rect: k8sBtn, size: 11.5, weight: .bold, color: RGB(0x38BDF8))

        drawText("Double-click a card to connect / disconnect", x: gridX + gridW - 252, y: topY + 75, size: 11, color: RGB(0x8E929B))

        drawText("Port Forwarding (4)", x: gridX + 20, y: topY + 116, size: 13.5, weight: .bold, color: RGB(0xECEEF2))

        struct TunnelCard {
            let badge: String; let badgeCol: RGB; let name: String; let sub: String
            let running: Bool; let selected: Bool
        }
        let cards = [
            TunnelCard(badge: "Ms", badgeCol: RGB(0xEC8C18), name: "Staging MySQL (2-Hop)", sub: "ssh, :3307 -> :3306", running: true, selected: true),
            TunnelCard(badge: "Pg", badgeCol: RGB(0x2B8AE5), name: "Dev Postgres (K8s)", sub: "k8s, :5433 -> :5432", running: true, selected: false),
            TunnelCard(badge: "Rd", badgeCol: RGB(0xDC2626), name: "Cache Redis Cluster", sub: "ssh, :6380 -> :6379", running: false, selected: false),
            TunnelCard(badge: "Mg", badgeCol: RGB(0x16A34A), name: "Analytics MongoDB", sub: "k8s, :27018 -> :27017", running: false, selected: false),
        ]

        let cols = 2
        let gap: CGFloat = 14
        let cardW = (gridW - 40 - gap) / 2.0
        for (i, card) in cards.enumerated() {
            let col = i % cols
            let row = i / cols
            let cr = CGRect(x: gridX + 20 + CGFloat(col) * (cardW + gap), y: topY + 146 + CGFloat(row) * 82, width: cardW, height: 68)
            fillRounded(cg, cr, r: 10, color: card.selected ? RGB(0x252B3B) : RGB(0x1E222E))
            let borderCol: RGB = card.selected ? RGB(0x22C55E) : (card.running ? RGB(0x1E6E42) : RGB(0x2B3142))
            strokeRounded(cg, cr, r: 10, color: borderCol, lw: card.selected ? 1.8 : 1.1)

            // Rounded-square service badge matching Host badge geometry
            let br = CGRect(x: cr.minX + 14, y: cr.midY - 19, width: 38, height: 38)
            fillRounded(cg, br, r: 10, color: card.badgeCol)
            drawCenteredText(card.badge, rect: br, size: 15, weight: .bold, color: RGB(0xFFFFFF))

            drawText(card.name, x: br.maxX + 12, y: cr.minY + 15, size: 13.5, weight: .semibold, color: RGB(0xECEEF2))
            if card.running {
                cg.setFillColor(RGB(0x4ADE80).cg)
                cg.fillEllipse(in: CGRect(x: cr.maxX - 20, y: cr.minY + 19, width: 8, height: 8))
            }
            drawText(card.sub, x: br.maxX + 12, y: cr.minY + 37, size: 11.5, color: RGB(0x8E929B))
        }

        // Bottom Terminal Log Drawer (spans center panel)
        let logR = CGRect(x: gridX, y: topY + upperH, width: gridW, height: logH)
        cg.setFillColor(RGB(0x161922).cg)
        cg.fill(logR)
        cg.setStrokeColor(RGB(0x36363A).cg)
        cg.move(to: CGPoint(x: logR.minX, y: logR.minY))
        cg.addLine(to: CGPoint(x: logR.maxX, y: logR.minY))
        cg.strokePath()

        drawText("TERMINAL LOG — Staging MySQL (2-Hop)", x: logR.minX + 16, y: logR.minY + 12, size: 11.5, weight: .bold, color: RGB(0xECEEF2))
        let pidPill = CGRect(x: logR.minX + 286, y: logR.minY + 10, width: 170, height: 20)
        fillRounded(cg, pidPill, r: 5, color: RGB(0x144229))
        drawCenteredText("● PID 48210 | 127.0.0.1:3307", rect: pidPill, size: 10.5, weight: .semibold, color: RGB(0x4ADE80))

        let logLines: [(String, RGB)] = [
            ("$ ssh -i ~/.ssh/id_jump -J jump1@203.0.113.10,jump2@198.51.100.20 app@10.0.1.30 -L 3307:127.0.0.1:3306 -N", RGB(0x38BDF8)),
            ("[jump-server] Using per-hop ssh -F config & built-in SSH_ASKPASS.", RGB(0x4ADE80)),
            ("[jump-server] Started PID=48210 | Local 127.0.0.1:3307 -> 127.0.0.1:3306", RGB(0x4ADE80)),
            ("[jump-server] Ready! Connect TablePlus / DBeaver to 127.0.0.1:3307.", RGB(0xC5CAD3)),
        ]
        for (i, (line, col)) in logLines.enumerated() {
            drawText(line, x: logR.minX + 16, y: logR.minY + 42 + CGFloat(i) * 26, size: i == 0 ? 9.6 : 10.5, color: col, mono: true)
        }

        // Right Tunnel Details Inspector Panel
        let rx = gridX + gridW
        cg.setFillColor(RGB(0x181B24).cg)
        cg.fill(CGRect(x: rx, y: topY, width: rightW, height: contentH))
        cg.setStrokeColor(RGB(0x2B3142).cg)
        cg.move(to: CGPoint(x: rx, y: topY))
        cg.addLine(to: CGPoint(x: rx, y: topY + contentH))
        cg.strokePath()

        drawText("Tunnel Details", x: rx + 18, y: topY + 16, size: 15, weight: .bold, color: RGB(0xECEEF2))
        drawText("Personal encrypted vault", x: rx + 18, y: topY + 36, size: 11, color: RGB(0x8E929B))
        let editBtn = CGRect(x: rx + rightW - 62, y: topY + 18, width: 44, height: 24)
        fillRounded(cg, editBtn, r: 6, color: RGB(0x282D3A))
        drawCenteredText("Edit", rect: editBtn, size: 11.5, weight: .medium, color: RGB(0xECEEF2))

        // Local Endpoint Card
        let epCard = CGRect(x: rx + 16, y: topY + 64, width: rightW - 32, height: 100)
        fillRounded(cg, epCard, r: 10, color: RGB(0x202430))
        strokeRounded(cg, epCard, r: 10, color: RGB(0x2D3344))
        drawText("Local Endpoint", x: epCard.minX + 12, y: epCard.minY + 10, size: 11.5, weight: .semibold, color: RGB(0x8E929B))
        let eb = CGRect(x: epCard.minX + 12, y: epCard.minY + 32, width: 30, height: 30)
        fillRounded(cg, eb, r: 8, color: RGB(0xEC8C18))
        drawCenteredText("Ms", rect: eb, size: 13, weight: .bold, color: RGB(0xFFFFFF))
        drawText("127.0.0.1:3307", x: eb.maxX + 10, y: epCard.minY + 38, size: 12.5, weight: .semibold, color: RGB(0xECEEF2), mono: true)
        let stPill = CGRect(x: epCard.minX + 12, y: epCard.minY + 70, width: 162, height: 20)
        fillRounded(cg, stPill, r: 5, color: RGB(0x144229))
        drawCenteredText("● Active :3307 • PID 48210", rect: stPill, size: 10.5, weight: .semibold, color: RGB(0x4ADE80))

        // General Card
        let genCard = CGRect(x: rx + 16, y: epCard.maxY + 12, width: rightW - 32, height: 104)
        fillRounded(cg, genCard, r: 10, color: RGB(0x202430))
        strokeRounded(cg, genCard, r: 10, color: RGB(0x2D3344))
        drawText("General", x: genCard.minX + 12, y: genCard.minY + 10, size: 11.5, weight: .semibold, color: RGB(0x8E929B))
        drawText("Staging MySQL (2-Hop)", x: genCard.minX + 12, y: genCard.minY + 32, size: 13.5, weight: .bold, color: RGB(0xECEEF2))
        let tag1 = CGRect(x: genCard.minX + 12, y: genCard.minY + 58, width: 64, height: 20)
        fillRounded(cg, tag1, r: 5, color: RGB(0x1F4675))
        drawCenteredText("staging", rect: tag1, size: 11, weight: .semibold, color: RGB(0x8BC4FF))
        let tag2 = CGRect(x: tag1.maxX + 6, y: genCard.minY + 58, width: 104, height: 20)
        fillRounded(cg, tag2, r: 5, color: RGB(0x2B3142))
        drawCenteredText("MySQL / MariaDB", rect: tag2, size: 10.5, weight: .medium, color: RGB(0x9CA3AF))
        drawText("Protocol: SSH Tunnel (-L / -J)", x: genCard.minX + 12, y: genCard.minY + 82, size: 11, color: RGB(0x8E929B))

        // SSH Tunnel Config Card
        let cfgCard = CGRect(x: rx + 16, y: genCard.maxY + 12, width: rightW - 32, height: 224)
        fillRounded(cg, cfgCard, r: 10, color: RGB(0x202430))
        strokeRounded(cg, cfgCard, r: 10, color: RGB(0x2D3344))
        drawText("SSH Tunnel", x: cfgCard.minX + 12, y: cfgCard.minY + 12, size: 12.5, weight: .bold, color: RGB(0xECEEF2))
        let pPill = CGRect(x: cfgCard.minX + 94, y: cfgCard.minY + 10, width: 92, height: 20)
        fillRounded(cg, pPill, r: 5, color: RGB(0x161A24))
        drawCenteredText(":3307 -> :3306", rect: pPill, size: 10.5, weight: .semibold, color: RGB(0x38BDF8))

        let kv: [(String, String)] = [
            ("Target:", "10.0.1.30:22"),
            ("Remote:", "127.0.0.1:3306"),
            ("User:", "app_user"),
            ("Key:", "~/.ssh/id_jump"),
            ("Jump (-J):", "jump1 -> jump2"),
        ]
        for (i, (k, v)) in kv.enumerated() {
            drawText(k, x: cfgCard.minX + 12, y: cfgCard.minY + 42 + CGFloat(i) * 24, size: 11.5, color: RGB(0x8E929B))
            drawText(v, x: cfgCard.minX + 82, y: cfgCard.minY + 42 + CGFloat(i) * 24, size: 11.5, color: RGB(0xECEEF2))
        }
        let cmdBox = CGRect(x: cfgCard.minX + 10, y: cfgCard.maxY - 54, width: cfgCard.width - 20, height: 42)
        fillRounded(cg, cmdBox, r: 6, color: RGB(0x131722))
        drawText("ssh -i ~/.ssh/id_jump -J ...", x: cmdBox.minX + 8, y: cmdBox.minY + 13, size: 10.5, color: RGB(0x38BDF8), mono: true)

        // Bottom Disconnect Button
        let stopBtn = CGRect(x: rx + 16, y: topY + contentH - 54, width: rightW - 32, height: 40)
        fillRounded(cg, stopBtn, r: 8, color: RGB(0xB91C1C))
        strokeRounded(cg, stopBtn, r: 8, color: RGB(0xEF4444))
        drawCenteredText("Disconnect (Stop Tunnel)", rect: stopBtn, size: 13, weight: .bold, color: RGB(0xFFFFFF))
    }
}

// === SCREENSHOT 2: Termius-style SSH Hosts Grid + Host Details Panel ===
func renderHostsTermius() -> CGImage {
    makeCanvas(width: 1280, height: 740) { cg, w, h in
        drawWindowFrame(cg, w: w, h: h, title: "JumpServer — SSH Hosts (Termius Mode)")
        let contentOrigin = CGPoint(x: 36, y: 70)
        let contentH = h - 100
        drawSidebar(cg, origin: contentOrigin, height: contentH, activeNav: 0)

        let gridX = contentOrigin.x + 252
        let rightW: CGFloat = 296
        let gridW = (w - 72) - 252 - rightW
        let topY = contentOrigin.y

        cg.setFillColor(RGB(0x14171F).cg)
        cg.fill(CGRect(x: gridX, y: topY, width: gridW, height: contentH))

        // Quick Connect Bar
        let qBar = CGRect(x: gridX + 20, y: topY + 16, width: gridW - 40, height: 38)
        fillRounded(cg, qBar, r: 10, color: RGB(0x212634))
        strokeRounded(cg, qBar, r: 10, color: RGB(0x30374A))
        drawText("Search hosts or type ssh ubuntu@203.0.113.10...", x: qBar.minX + 16, y: qBar.minY + 11, size: 12.5, color: RGB(0x8E929B))
        let qBtn = CGRect(x: qBar.maxX - 92, y: qBar.minY + 6, width: 82, height: 26)
        fillRounded(cg, qBtn, r: 6, color: RGB(0x16A34A))
        drawCenteredText("CONNECT", rect: qBtn, size: 11, weight: .bold, color: RGB(0xFFFFFF))

        // + NEW HOST bar
        let newHostBtn = CGRect(x: gridX + 20, y: topY + 68, width: 114, height: 32)
        fillRounded(cg, newHostBtn, r: 8, color: RGB(0x16A34A))
        drawCenteredText("+ NEW HOST", rect: newHostBtn, size: 12, weight: .bold, color: RGB(0xFFFFFF))
        drawText("Double-click a card to open Terminal", x: gridX + gridW - 224, y: topY + 76, size: 11, color: RGB(0x8E929B))
        drawText("Hosts (6)", x: gridX + 20, y: topY + 116, size: 13.5, weight: .bold, color: RGB(0xECEEF2))

        struct HostCard { let name: String; let sub: String; let badgeCol: RGB; let selected: Bool }
        let cards = [
            HostCard(name: "Internal App Server", sub: "ssh, app_user • 2-hop", badgeCol: RGB(0xE9543A), selected: true),
            HostCard(name: "Bastion Jump 1", sub: "ssh, jump_user", badgeCol: RGB(0x1D6FB8), selected: false),
            HostCard(name: "Staging Worker", sub: "ssh, ubuntu", badgeCol: RGB(0xE9543A), selected: false),
            HostCard(name: "Cloud API Gateway", sub: "ssh, deploy", badgeCol: RGB(0xD97706), selected: false),
            HostCard(name: "Analytics DB Host", sub: "ssh, dba", badgeCol: RGB(0x0284C7), selected: false),
            HostCard(name: "Backup Storage NAS", sub: "ssh, storage", badgeCol: RGB(0x0F766E), selected: false),
        ]

        let cols = 2
        let gap: CGFloat = 14
        let cardW = (gridW - 40 - gap) / 2.0
        for (i, card) in cards.enumerated() {
            let col = i % cols
            let row = i / cols
            let cr = CGRect(x: gridX + 20 + CGFloat(col) * (cardW + gap), y: topY + 146 + CGFloat(row) * 82, width: cardW, height: 68)
            fillRounded(cg, cr, r: 10, color: card.selected ? RGB(0x252B3B) : RGB(0x1E222E))
            strokeRounded(cg, cr, r: 10, color: card.selected ? RGB(0x22C55E) : RGB(0x2B3142), lw: card.selected ? 1.8 : 1.0)

            let br = CGRect(x: cr.minX + 14, y: cr.midY - 19, width: 38, height: 38)
            fillRounded(cg, br, r: 10, color: card.badgeCol)
            cg.setStrokeColor(RGB(0xFFFFFF).cg)
            cg.setLineWidth(1.8)
            cg.strokeEllipse(in: CGRect(x: br.midX - 8, y: br.midY - 8, width: 16, height: 16))

            drawText(card.name, x: br.maxX + 12, y: cr.minY + 15, size: 13.5, weight: .semibold, color: RGB(0xECEEF2))
            drawText(card.sub, x: br.maxX + 12, y: cr.minY + 37, size: 11.5, color: RGB(0x8E929B))
        }

        // Right Host Details Inspector
        let rx = gridX + gridW
        cg.setFillColor(RGB(0x181B24).cg)
        cg.fill(CGRect(x: rx, y: topY, width: rightW, height: contentH))
        cg.setStrokeColor(RGB(0x2B3142).cg)
        cg.move(to: CGPoint(x: rx, y: topY))
        cg.addLine(to: CGPoint(x: rx, y: topY + contentH))
        cg.strokePath()

        drawText("Host Details", x: rx + 18, y: topY + 16, size: 15, weight: .bold, color: RGB(0xECEEF2))
        drawText("Personal encrypted vault", x: rx + 18, y: topY + 36, size: 11, color: RGB(0x8E929B))
        let editBtn = CGRect(x: rx + rightW - 62, y: topY + 18, width: 44, height: 24)
        fillRounded(cg, editBtn, r: 6, color: RGB(0x282D3A))
        drawCenteredText("Edit", rect: editBtn, size: 11.5, weight: .medium, color: RGB(0xECEEF2))

        // Address Card
        let addrCard = CGRect(x: rx + 16, y: topY + 64, width: rightW - 32, height: 74)
        fillRounded(cg, addrCard, r: 10, color: RGB(0x202430))
        strokeRounded(cg, addrCard, r: 10, color: RGB(0x2D3344))
        drawText("Address", x: addrCard.minX + 12, y: addrCard.minY + 10, size: 11.5, weight: .semibold, color: RGB(0x8E929B))
        let ab = CGRect(x: addrCard.minX + 12, y: addrCard.minY + 32, width: 30, height: 30)
        fillRounded(cg, ab, r: 8, color: RGB(0xE9543A))
        drawText("10.0.1.30", x: ab.maxX + 10, y: addrCard.minY + 38, size: 13.5, weight: .semibold, color: RGB(0xECEEF2), mono: true)

        // General Card
        let genCard = CGRect(x: rx + 16, y: addrCard.maxY + 12, width: rightW - 32, height: 104)
        fillRounded(cg, genCard, r: 10, color: RGB(0x202430))
        strokeRounded(cg, genCard, r: 10, color: RGB(0x2D3344))
        drawText("General", x: genCard.minX + 12, y: genCard.minY + 10, size: 11.5, weight: .semibold, color: RGB(0x8E929B))
        drawText("Internal App Server", x: genCard.minX + 12, y: genCard.minY + 32, size: 14, weight: .bold, color: RGB(0xECEEF2))
        let tag1 = CGRect(x: genCard.minX + 12, y: genCard.minY + 58, width: 64, height: 20)
        fillRounded(cg, tag1, r: 5, color: RGB(0x1F4675))
        drawCenteredText("staging", rect: tag1, size: 11, weight: .semibold, color: RGB(0x8BC4FF))
        let tag2 = CGRect(x: tag1.maxX + 6, y: genCard.minY + 58, width: 52, height: 20)
        fillRounded(cg, tag2, r: 5, color: RGB(0x2B3142))
        drawCenteredText("#linux", rect: tag2, size: 11, weight: .medium, color: RGB(0x9CA3AF))
        drawText("Terminal: macOS Terminal", x: genCard.minX + 12, y: genCard.minY + 82, size: 11, color: RGB(0x8E929B))

        // SSH & Credentials Card
        let credCard = CGRect(x: rx + 16, y: genCard.maxY + 12, width: rightW - 32, height: 224)
        fillRounded(cg, credCard, r: 10, color: RGB(0x202430))
        strokeRounded(cg, credCard, r: 10, color: RGB(0x2D3344))
        drawText("SSH on  22  port", x: credCard.minX + 12, y: credCard.minY + 12, size: 12.5, weight: .bold, color: RGB(0xECEEF2))
        let kv: [(String, String)] = [
            ("User:", "app_user"),
            ("Key:", "~/.ssh/id_jumpserver"),
            ("Password:", "•••••••• (encrypted)"),
            ("Jump 1:", "jump1@203.0.113.10"),
            ("Jump 2:", "jump2@198.51.100.20"),
        ]
        for (i, (k, v)) in kv.enumerated() {
            drawText(k, x: credCard.minX + 12, y: credCard.minY + 42 + CGFloat(i) * 24, size: 11.5, color: RGB(0x8E929B))
            drawText(v, x: credCard.minX + 82, y: credCard.minY + 42 + CGFloat(i) * 24, size: 11.5, color: RGB(0xECEEF2))
        }
        let cmdBox = CGRect(x: credCard.minX + 10, y: credCard.maxY - 54, width: credCard.width - 20, height: 42)
        fillRounded(cg, cmdBox, r: 6, color: RGB(0x131722))
        drawText("ssh -i ~/.ssh/id_jumpserver -J ...", x: cmdBox.minX + 8, y: cmdBox.minY + 13, size: 10.5, color: RGB(0x38BDF8), mono: true)

        // Bright green Connect button
        let connBtn = CGRect(x: rx + 16, y: topY + contentH - 54, width: rightW - 32, height: 40)
        fillRounded(cg, connBtn, r: 8, color: RGB(0x16A34A))
        strokeRounded(cg, connBtn, r: 8, color: RGB(0x22C55E))
        drawCenteredText("Connect (Open Terminal)", rect: connBtn, size: 13.5, weight: .bold, color: RGB(0xFFFFFF))
    }
}

// === SCREENSHOT 3: Smart Connection Editor Modal (Auto-Parse + 2-Hop Jump) ===
func renderModalEditor() -> CGImage {
    makeCanvas(width: 1040, height: 760) { cg, w, h in
        let cs = CGColorSpaceCreateDeviceRGB()
        let bg = [RGB(0x090E1A).cg, RGB(0x111A2E).cg] as CFArray
        if let grad = CGGradient(colorsSpace: cs, colors: bg, locations: [0, 1]) {
            cg.drawLinearGradient(grad, start: CGPoint(x: 0, y: 0), end: CGPoint(x: w, y: h), options: [])
        }

        let m = CGRect(x: 70, y: 36, width: w - 140, height: h - 72)
        cg.saveGState()
        cg.setShadow(offset: CGSize(width: 0, height: -14), blur: 36, color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.6))
        fillRounded(cg, m, r: 16, color: RGB(0x0F172A))
        cg.restoreGState()
        strokeRounded(cg, m, r: 16, color: RGB(0x23324D), lw: 1.4)

        // Header
        drawText("Edit Connection", x: m.minX + 26, y: m.minY + 18, size: 18, weight: .bold, color: RGB(0xECEEF2))
        drawText("Show passwords    ✕", x: m.maxX - 160, y: m.minY + 21, size: 12.5, color: RGB(0x8E929B))
        cg.setStrokeColor(RGB(0x23324D).cg)
        cg.move(to: CGPoint(x: m.minX, y: m.minY + 54))
        cg.addLine(to: CGPoint(x: m.maxX, y: m.minY + 54))
        cg.strokePath()

        // Auto-parse box
        let parseBox = CGRect(x: m.minX + 24, y: m.minY + 70, width: m.width - 48, height: 88)
        fillRounded(cg, parseBox, r: 10, color: RGB(0x131E33))
        strokeRounded(cg, parseBox, r: 10, color: RGB(0x23324D))
        drawText(">_ Paste an SSH or kubectl command to auto-fill (optional)", x: parseBox.minX + 14, y: parseBox.minY + 14, size: 12.5, weight: .semibold, color: RGB(0xECEEF2))
        let parseBtn = CGRect(x: parseBox.maxX - 134, y: parseBox.minY + 10, width: 120, height: 28)
        fillRounded(cg, parseBtn, r: 7, color: RGB(0x0284C7))
        drawCenteredText("Parse Command", rect: parseBtn, size: 12, weight: .bold, color: RGB(0xFFFFFF))
        let cmdInput = CGRect(x: parseBox.minX + 14, y: parseBox.minY + 46, width: parseBox.width - 28, height: 30)
        fillRounded(cg, cmdInput, r: 7, color: RGB(0x0B1220))
        strokeRounded(cg, cmdInput, r: 7, color: RGB(0x23324D))
        drawText("ssh -i ~/.ssh/id_jumpserver -J jump1@203.0.113.10,jump2@198.51.100.20 app@10.0.1.30 -L 3307:127.0.0.1:3306 -N", x: cmdInput.minX + 10, y: cmdInput.minY + 7, size: 11.2, color: RGB(0xC5CAD3), mono: true)

        // Protocol tabs
        let tabY = parseBox.maxY + 16
        let tabs: [(String, RGB, Bool)] = [
            ("SSH Terminal", RGB(0x131E33), false),
            ("SSH Tunnel (-L)", RGB(0x0284C7), true),
            ("Kubernetes", RGB(0x131E33), false),
        ]
        for (i, (label, bg, sel)) in tabs.enumerated() {
            let tr = CGRect(x: m.minX + 24 + CGFloat(i) * 130, y: tabY, width: 122, height: 30)
            fillRounded(cg, tr, r: 7, color: bg)
            strokeRounded(cg, tr, r: 7, color: sel ? RGB(0x0EA5E9) : RGB(0x23324D))
            drawCenteredText(label, rect: tr, size: 12, weight: .semibold, color: sel ? RGB(0xFFFFFF) : RGB(0x8E929B))
        }

        // Route Banner
        let routeR = CGRect(x: m.minX + 24, y: tabY + 44, width: m.width - 48, height: 34)
        fillRounded(cg, routeR, r: 8, color: RGB(0x16243B))
        strokeRounded(cg, routeR, r: 8, color: RGB(0x0284C7))
        drawText("Route: Local  ->  Jump 1 (203.0.113.10)  ->  Jump 2 (198.51.100.20)  ->  Target (10.0.1.30)", x: routeR.minX + 14, y: routeR.minY + 9, size: 12, weight: .semibold, color: RGB(0x38BDF8))

        // Step 1 Card (Jump 1 & Jump 2)
        let s1 = CGRect(x: m.minX + 24, y: routeR.maxY + 14, width: m.width - 48, height: 158)
        fillRounded(cg, s1, r: 10, color: RGB(0x131E33))
        strokeRounded(cg, s1, r: 10, color: RGB(0x23324D))
        drawText("STEP 1: JUMP HOST 1 & JUMP HOST 2 (-J)", x: s1.minX + 14, y: s1.minY + 12, size: 12, weight: .bold, color: RGB(0xFBBF24))

        func drawField(_ label: String, _ value: String, rect: CGRect) {
            drawText(label, x: rect.minX, y: rect.minY, size: 11, color: RGB(0x8E929B))
            let inp = CGRect(x: rect.minX, y: rect.minY + 18, width: rect.width, height: 30)
            fillRounded(cg, inp, r: 7, color: RGB(0x0B1220))
            strokeRounded(cg, inp, r: 7, color: RGB(0x23324D))
            drawText(value, x: inp.minX + 10, y: inp.minY + 7, size: 12, color: RGB(0xECEEF2), mono: true)
        }

        drawField("Jump Host 1 / IP", "203.0.113.10", rect: CGRect(x: s1.minX + 14, y: s1.minY + 38, width: 250, height: 48))
        drawField("Port", "22", rect: CGRect(x: s1.minX + 276, y: s1.minY + 38, width: 84, height: 48))
        drawField("Username", "jump1", rect: CGRect(x: s1.minX + 372, y: s1.minY + 38, width: 170, height: 48))
        drawField("Jump 1 Private Key", "~/.ssh/id_jumpserver", rect: CGRect(x: s1.minX + 554, y: s1.minY + 38, width: 282, height: 48))

        drawField("Jump Host 2 / IP (2-Hop)", "198.51.100.20", rect: CGRect(x: s1.minX + 14, y: s1.minY + 98, width: 250, height: 48))
        drawField("Port", "22", rect: CGRect(x: s1.minX + 276, y: s1.minY + 98, width: 84, height: 48))
        drawField("Username", "jump2", rect: CGRect(x: s1.minX + 372, y: s1.minY + 98, width: 170, height: 48))
        drawField("Jump 2 Password / Key", "••••••••••••", rect: CGRect(x: s1.minX + 554, y: s1.minY + 98, width: 282, height: 48))

        // Step 2 Card (Target + Port Forward)
        let s2 = CGRect(x: m.minX + 24, y: s1.maxY + 14, width: m.width - 48, height: 158)
        fillRounded(cg, s2, r: 10, color: RGB(0x131E33))
        strokeRounded(cg, s2, r: 10, color: RGB(0x23324D))
        drawText("STEP 2: TARGET SSH SERVER & PORT FORWARDING (-L)", x: s2.minX + 14, y: s2.minY + 12, size: 12, weight: .bold, color: RGB(0x38BDF8))

        drawField("Target Host / IP", "10.0.1.30", rect: CGRect(x: s2.minX + 14, y: s2.minY + 38, width: 250, height: 48))
        drawField("Port", "22", rect: CGRect(x: s2.minX + 276, y: s2.minY + 38, width: 84, height: 48))
        drawField("Username", "app_user", rect: CGRect(x: s2.minX + 372, y: s2.minY + 38, width: 170, height: 48))
        drawField("Private Key (-i)", "~/.ssh/id_target", rect: CGRect(x: s2.minX + 554, y: s2.minY + 38, width: 282, height: 48))

        drawField("Local Port (0 = auto)", "3307", rect: CGRect(x: s2.minX + 14, y: s2.minY + 98, width: 266, height: 48))
        drawField("Remote DB Host", "127.0.0.1", rect: CGRect(x: s2.minX + 292, y: s2.minY + 98, width: 266, height: 48))
        drawField("Remote DB Port", "3306", rect: CGRect(x: s2.minX + 570, y: s2.minY + 98, width: 266, height: 48))

        // Footer buttons
        let footY = m.maxY - 56
        cg.setStrokeColor(RGB(0x23324D).cg)
        cg.move(to: CGPoint(x: m.minX, y: footY - 12))
        cg.addLine(to: CGPoint(x: m.maxX, y: footY - 12))
        cg.strokePath()

        let btnConn = CGRect(x: m.maxX - 184, y: footY, width: 160, height: 36)
        fillRounded(cg, btnConn, r: 8, color: RGB(0x0284C7))
        drawCenteredText("Save & Connect", rect: btnConn, size: 13, weight: .bold, color: RGB(0xFFFFFF))

        let btnSave = CGRect(x: btnConn.minX - 102, y: footY, width: 92, height: 36)
        fillRounded(cg, btnSave, r: 8, color: RGB(0x27334A))
        strokeRounded(cg, btnSave, r: 8, color: RGB(0x334155))
        drawCenteredText("Save", rect: btnSave, size: 13, weight: .semibold, color: RGB(0xECEEF2))

        drawText("Cancel", x: btnSave.minX - 58, y: footY + 9, size: 13, color: RGB(0x8E929B))
    }
}

func savePNG(_ image: CGImage, to url: URL) throws {
    let rep = NSBitmapImageRep(cgImage: image)
    guard let data = rep.representation(using: .png, properties: [:]) else {
        fatalError("PNG encode failed")
    }
    try data.write(to: url)
}

let outDir = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "assets/screenshots"
let outURL = URL(fileURLWithPath: outDir, isDirectory: true)
try FileManager.default.createDirectory(at: outURL, withIntermediateDirectories: true)

try savePNG(renderHeroPortForwarding(), to: outURL.appendingPathComponent("hero-port-forwarding.png"))
try savePNG(renderHostsTermius(), to: outURL.appendingPathComponent("hosts-termius.png"))
try savePNG(renderModalEditor(), to: outURL.appendingPathComponent("modal-jump-editor.png"))
print("Generated 3 README preview images in \(outDir)")
