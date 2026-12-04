#!/usr/bin/env swift
// Generates 3 clean, high-resolution, publication-grade macOS preview screenshots
// for JumpServer's README.md (100% synthetic RFC 5737 demo data, zero real hosts).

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
    // Draw in flipped coordinate space cleanly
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
    // Subtle dark gradient presentation backdrop
    let cs = CGColorSpaceCreateDeviceRGB()
    let bg = [RGB(0x0B1120).cg, RGB(0x111827).cg] as CFArray
    if let grad = CGGradient(colorsSpace: cs, colors: bg, locations: [0, 1]) {
        cg.drawLinearGradient(grad, start: CGPoint(x: 0, y: 0), end: CGPoint(x: w, y: h), options: [])
    }

    let win = CGRect(x: 36, y: 30, width: w - 72, height: h - 60)
    // Drop shadow
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -12), blur: 32, color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.55))
    fillRounded(cg, win, r: 16, color: RGB(0x1E1E20))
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
        ("Tunnel đang mở  (2)", RGB(0x4ADE80)),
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
    let cy = sb.minY + 190
    if let iconCG = sharedAppIcon {
        let iconSize: CGFloat = 94
        let iconRect = CGRect(x: cx - iconSize * 0.5, y: cy - iconSize * 0.5, width: iconSize, height: iconSize)
        cg.saveGState()
        cg.interpolationQuality = .high
        // Flip locally so CGImage draws right-side up in our top-left flipped canvas
        cg.translateBy(x: 0, y: iconRect.minY + iconRect.maxY)
        cg.scaleBy(x: 1, y: -1)
        cg.draw(iconCG, in: iconRect)
        cg.restoreGState()
    }

    drawCenteredText("JumpServer", rect: CGRect(x: sb.minX, y: cy + 48, width: sb.width, height: 26), size: 21, weight: .bold, color: RGB(0xECEEF2))
    drawCenteredText("Phiên bản 0.2.5", rect: CGRect(x: sb.minX, y: cy + 74, width: sb.width, height: 18), size: 12, weight: .regular, color: RGB(0x8E929B))
    let updBtn = CGRect(x: cx - 58, y: cy + 96, width: 116, height: 22)
    fillRounded(cg, updBtn, r: 11, color: RGB(0x282A31))
    drawCenteredText("Kiểm tra cập nhật", rect: updBtn, size: 10.5, weight: .medium, color: RGB(0x9CA3AF))
    drawCenteredText("10 cấu hình • 2 cổng đang mở", rect: CGRect(x: sb.minX, y: cy + 124, width: sb.width, height: 18), size: 12, weight: .medium, color: RGB(0x4ADE80))

    // Env filter pills
    drawText("MÔI TRƯỜNG", x: sb.minX + 18, y: cy + 154, size: 10.5, weight: .bold, color: RGB(0x8E929B))
    let pills: [(String, RGB, RGB, CGFloat, CGFloat)] = [
        ("Tất cả", RGB(0x0284C7), RGB(0xFFFFFF), 0, 56),
        ("production", RGB(0x6E2628), RGB(0xF59E9E), 64, 78),
        ("staging", RGB(0x1F4675), RGB(0x8BC4FF), 150, 62),
        ("development", RGB(0x155450), RGB(0x6EE7DF), 0, 88),
        ("local", RGB(0x234F2B), RGB(0x86EFAC), 96, 52),
    ]
    for (idx, (t, bg, fg, dx, pw)) in pills.enumerated() {
        let row = idx < 3 ? 0 : 1
        let pr = CGRect(x: sb.minX + 18 + dx, y: cy + 174 + CGFloat(row) * 30, width: pw, height: 24)
        fillRounded(cg, pr, r: 6, color: bg)
        drawCenteredText(t, rect: pr, size: 11, weight: .semibold, color: fg)
    }

    // Bottom vault status + button
    let lockY = sb.maxY - 82
    drawCenteredText("Mã hóa ChaCha20-Poly1305 • Keychain", rect: CGRect(x: sb.minX, y: lockY, width: sb.width, height: 20), size: 11, weight: .semibold, color: RGB(0x4ADE80))
    let btnR = CGRect(x: sb.minX + 18, y: sb.maxY - 52, width: sb.width - 36, height: 34)
    fillRounded(cg, btnR, r: 17, color: RGB(0x2F2F33))
    strokeRounded(cg, btnR, r: 17, color: RGB(0x3F424A))
    drawCenteredText("Copy cấu hình JSON", rect: btnR, size: 12.5, weight: .medium, color: RGB(0xECEEF2))
}

// === SCREENSHOT 1: TablePlus-style Port Forwarding Overview ===
func renderHeroPortForwarding() -> CGImage {
    makeCanvas(width: 1280, height: 760) { cg, w, h in
        drawWindowFrame(cg, w: w, h: h, title: "JumpServer — SSH Hosts & Port Forwarding Manager")
        let contentOrigin = CGPoint(x: 36, y: 70)
        let contentH = h - 100
        drawSidebar(cg, origin: contentOrigin, height: contentH, activeNav: 1)

        let mainX = contentOrigin.x + 252
        let mainW = (w - 72) - 252
        let mainY = contentOrigin.y

        // Top toolbar
        let btnNew = CGRect(x: mainX + 20, y: mainY + 16, width: 98, height: 34)
        fillRounded(cg, btnNew, r: 17, color: RGB(0x0284C7))
        drawCenteredText("+ Tạo mới", rect: btnNew, size: 12.5, weight: .semibold, color: RGB(0xFFFFFF))

        let btnK8s = CGRect(x: btnNew.maxX + 10, y: mainY + 16, width: 58, height: 34)
        fillRounded(cg, btnK8s, r: 17, color: RGB(0x2B2B2F))
        drawCenteredText("K8s+", rect: btnK8s, size: 12, weight: .bold, color: RGB(0x38BDF8))

        let searchR = CGRect(x: btnK8s.maxX + 12, y: mainY + 16, width: mainW - 216, height: 34)
        fillRounded(cg, searchR, r: 17, color: RGB(0x323235))
        strokeRounded(cg, searchR, r: 17, color: RGB(0x3E3E42))
        drawText("Tìm kết nối theo tên, IP, port, namespace...", x: searchR.minX + 18, y: searchR.minY + 9, size: 12.5, color: RGB(0x8E929B))

        // Connection rows
        struct Row {
            let badge: String; let badgeCol: RGB; let name: String; let env: String; let envBg: RGB; let envFg: RGB
            let sub: String; let runningPort: String?; let selected: Bool
        }
        let rows = [
            Row(badge: "Ms", badgeCol: RGB(0xEC8C18), name: "Staging MySQL (2-Hop Jump)", env: "staging", envBg: RGB(0x1F4675), envFg: RGB(0x8BC4FF),
                sub: "SSH : 203.0.113.10 -> 198.51.100.20 -> 10.0.1.30  •  127.0.0.1:3307 -> 127.0.0.1:3306", runningPort: "Mở :3307", selected: true),
            Row(badge: "Pg", badgeCol: RGB(0x2B8AE5), name: "Dev Postgres (Kubernetes)", env: "development", envBg: RGB(0x155450), envFg: RGB(0x6EE7DF),
                sub: "K8S : my-app-dev / pod/postgres-0  •  127.0.0.1:5433 -> 5432", runningPort: "Mở :5433", selected: false),
            Row(badge: "Rd", badgeCol: RGB(0xDC2626), name: "Cache Redis Cluster", env: "production", envBg: RGB(0x6E2628), envFg: RGB(0xF59E9E),
                sub: "SSH : 203.0.113.10 -> 10.0.2.15  •  127.0.0.1:6380 -> 127.0.0.1:6379", runningPort: nil, selected: false),
            Row(badge: "Mg", badgeCol: RGB(0x16A34A), name: "Analytics MongoDB", env: "local", envBg: RGB(0x234F2B), envFg: RGB(0x86EFAC),
                sub: "K8S : analytics / svc/mongodb  •  127.0.0.1:27018 -> 27017", runningPort: nil, selected: false),
        ]

        for (i, row) in rows.enumerated() {
            let rr = CGRect(x: mainX + 20, y: mainY + 68 + CGFloat(i) * 76, width: mainW - 40, height: 66)
            if row.selected {
                fillRounded(cg, rr, r: 10, color: RGB(0x2B303A))
                strokeRounded(cg, rr, r: 10, color: RGB(0x1E5E3A), lw: 1.2)
            } else if row.runningPort != nil {
                fillRounded(cg, rr, r: 10, color: RGB(0x23252A))
                strokeRounded(cg, rr, r: 10, color: RGB(0x1E5E3A), lw: 1.0)
            } else {
                fillRounded(cg, rr, r: 10, color: RGB(0x222326))
            }

            // Circle service badge
            let br = CGRect(x: rr.minX + 14, y: rr.midY - 20, width: 40, height: 40)
            cg.setFillColor(row.badgeCol.cg)
            cg.fillEllipse(in: br)
            drawCenteredText(row.badge, rect: br, size: 15, weight: .bold, color: RGB(0xFFFFFF))

            // Title + pills
            drawText(row.name, x: br.maxX + 14, y: rr.minY + 12, size: 14.5, weight: .semibold, color: RGB(0xECEEF2))
            let envW: CGFloat = row.env.count > 8 ? 82 : 64
            let ep = CGRect(x: br.maxX + 245, y: rr.minY + 12, width: envW, height: 20)
            fillRounded(cg, ep, r: 5, color: row.envBg)
            drawCenteredText(row.env, rect: ep, size: 11, weight: .semibold, color: row.envFg)

            if let rp = row.runningPort {
                let sp = CGRect(x: ep.maxX + 8, y: rr.minY + 12, width: 76, height: 20)
                fillRounded(cg, sp, r: 5, color: RGB(0x144229))
                drawCenteredText("● \(rp)", rect: sp, size: 11, weight: .semibold, color: RGB(0x4ADE80))
            }

            drawText(row.sub, x: br.maxX + 14, y: rr.minY + 37, size: 12, color: RGB(0x8E929B))

            // Right buttons
            let actBtn = CGRect(x: rr.maxX - 180, y: rr.midY - 14, width: 74, height: 28)
            if row.runningPort != nil {
                fillRounded(cg, actBtn, r: 6, color: RGB(0x4C1D24))
                drawCenteredText("Ngắt", rect: actBtn, size: 12, weight: .semibold, color: RGB(0xF87171))
            } else {
                fillRounded(cg, actBtn, r: 6, color: RGB(0x0284C7))
                drawCenteredText("Kết nối", rect: actBtn, size: 12, weight: .semibold, color: RGB(0xFFFFFF))
            }
            let copyBtn = CGRect(x: actBtn.maxX + 8, y: rr.midY - 14, width: 46, height: 28)
            fillRounded(cg, copyBtn, r: 6, color: RGB(0x2E3138))
            drawCenteredText("Copy", rect: copyBtn, size: 11.5, weight: .medium, color: RGB(0xC5CAD3))

            let editBtn = CGRect(x: copyBtn.maxX + 6, y: rr.midY - 14, width: 40, height: 28)
            fillRounded(cg, editBtn, r: 6, color: RGB(0x2E3138))
            drawCenteredText("Sửa", rect: editBtn, size: 11.5, weight: .medium, color: RGB(0xECEEF2))
        }

        // Bottom Terminal Log Drawer
        let logH: CGFloat = 190
        let logR = CGRect(x: mainX, y: contentOrigin.y + contentH - logH, width: mainW, height: logH)
        cg.setFillColor(RGB(0x14171D).cg)
        cg.fill(logR)
        cg.setStrokeColor(RGB(0x36363A).cg)
        cg.move(to: CGPoint(x: logR.minX, y: logR.minY))
        cg.addLine(to: CGPoint(x: logR.maxX, y: logR.minY))
        cg.strokePath()

        drawText("TERMINAL LOG — Staging MySQL (2-Hop Jump)", x: logR.minX + 18, y: logR.minY + 12, size: 11.5, weight: .bold, color: RGB(0xECEEF2))
        let pidPill = CGRect(x: logR.minX + 310, y: logR.minY + 10, width: 175, height: 20)
        fillRounded(cg, pidPill, r: 5, color: RGB(0x144229))
        drawCenteredText("● PID 48210 | 127.0.0.1:3307", rect: pidPill, size: 10.5, weight: .semibold, color: RGB(0x4ADE80))

        let logLines: [(String, RGB)] = [
            ("$ ssh -i ~/.ssh/id_jumpserver -J jump1@203.0.113.10,jump2@198.51.100.20 app@10.0.1.30 -L 3307:127.0.0.1:3306 -N", RGB(0x38BDF8)),
            ("[jump-server] Sử dụng cấu hình per-hop ssh -F & SSH_ASKPASS nội bộ.", RGB(0x4ADE80)),
            ("[jump-server] Đã khởi chạy PID=48210 | Local 127.0.0.1:3307 -> 127.0.0.1:3306", RGB(0x4ADE80)),
            ("[jump-server] Kết nối sẵn sàng! Trỏ TablePlus / DBeaver tới 127.0.0.1:3307.", RGB(0xC5CAD3)),
        ]
        for (i, (line, col)) in logLines.enumerated() {
            drawText(line, x: logR.minX + 18, y: logR.minY + 42 + CGFloat(i) * 26, size: 11.5, color: col, mono: true)
        }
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

        // Center dark Termius background
        cg.setFillColor(RGB(0x14171F).cg)
        cg.fill(CGRect(x: gridX, y: topY, width: gridW, height: contentH))

        // Quick Connect Bar
        let qBar = CGRect(x: gridX + 20, y: topY + 16, width: gridW - 40, height: 38)
        fillRounded(cg, qBar, r: 10, color: RGB(0x212634))
        strokeRounded(cg, qBar, r: 10, color: RGB(0x30374A))
        drawText("Tìm host hoặc nhập ssh ubuntu@203.0.113.10...", x: qBar.minX + 16, y: qBar.minY + 11, size: 12.5, color: RGB(0x8E929B))
        let qBtn = CGRect(x: qBar.maxX - 92, y: qBar.minY + 6, width: 82, height: 26)
        fillRounded(cg, qBtn, r: 6, color: RGB(0x16A34A))
        drawCenteredText("CONNECT", rect: qBtn, size: 11, weight: .bold, color: RGB(0xFFFFFF))

        // + NEW HOST bar
        let newHostBtn = CGRect(x: gridX + 20, y: topY + 68, width: 114, height: 32)
        fillRounded(cg, newHostBtn, r: 8, color: RGB(0x16A34A))
        drawCenteredText("+ NEW HOST", rect: newHostBtn, size: 12, weight: .bold, color: RGB(0xFFFFFF))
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
            ("Password:", "•••••••• (đã mã hóa)"),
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
        drawCenteredText("Connect (Mở Terminal)", rect: connBtn, size: 13.5, weight: .bold, color: RGB(0xFFFFFF))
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
        drawText("Chỉnh sửa kết nối", x: m.minX + 26, y: m.minY + 18, size: 18, weight: .bold, color: RGB(0xECEEF2))
        drawText("Hiện mật khẩu    ✕", x: m.maxX - 150, y: m.minY + 21, size: 12.5, color: RGB(0x8E929B))
        cg.setStrokeColor(RGB(0x23324D).cg)
        cg.move(to: CGPoint(x: m.minX, y: m.minY + 54))
        cg.addLine(to: CGPoint(x: m.maxX, y: m.minY + 54))
        cg.strokePath()

        // Auto-parse box
        let parseBox = CGRect(x: m.minX + 24, y: m.minY + 70, width: m.width - 48, height: 88)
        fillRounded(cg, parseBox, r: 10, color: RGB(0x131E33))
        strokeRounded(cg, parseBox, r: 10, color: RGB(0x23324D))
        drawText(">_ Dán lệnh SSH hoặc kubectl để tự động điền (nếu có)", x: parseBox.minX + 14, y: parseBox.minY + 14, size: 12.5, weight: .semibold, color: RGB(0xECEEF2))
        let parseBtn = CGRect(x: parseBox.maxX - 134, y: parseBox.minY + 10, width: 120, height: 28)
        fillRounded(cg, parseBtn, r: 7, color: RGB(0x0284C7))
        drawCenteredText("Phân tích lệnh", rect: parseBtn, size: 12, weight: .bold, color: RGB(0xFFFFFF))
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
        drawText("Lộ trình: Máy bạn  ->  Jump 1 (203.0.113.10)  ->  Jump 2 (198.51.100.20)  ->  Máy đích (10.0.1.30)", x: routeR.minX + 14, y: routeR.minY + 9, size: 12, weight: .semibold, color: RGB(0x38BDF8))

        // Step 1 Card (Jump 1 & Jump 2)
        let s1 = CGRect(x: m.minX + 24, y: routeR.maxY + 14, width: m.width - 48, height: 158)
        fillRounded(cg, s1, r: 10, color: RGB(0x131E33))
        strokeRounded(cg, s1, r: 10, color: RGB(0x23324D))
        drawText("BƯỚC 1: JUMP HOST 1 & JUMP HOST 2 (-J)", x: s1.minX + 14, y: s1.minY + 12, size: 12, weight: .bold, color: RGB(0xFBBF24))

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
        drawField("Private Key Jump 1", "~/.ssh/id_jumpserver", rect: CGRect(x: s1.minX + 554, y: s1.minY + 38, width: 282, height: 48))

        drawField("Jump Host 2 / IP (2-Hop)", "198.51.100.20", rect: CGRect(x: s1.minX + 14, y: s1.minY + 98, width: 250, height: 48))
        drawField("Port", "22", rect: CGRect(x: s1.minX + 276, y: s1.minY + 98, width: 84, height: 48))
        drawField("Username", "jump2", rect: CGRect(x: s1.minX + 372, y: s1.minY + 98, width: 170, height: 48))
        drawField("Mật khẩu / Key Jump 2", "••••••••••••", rect: CGRect(x: s1.minX + 554, y: s1.minY + 98, width: 282, height: 48))

        // Step 2 Card (Target + Port Forward)
        let s2 = CGRect(x: m.minX + 24, y: s1.maxY + 14, width: m.width - 48, height: 158)
        fillRounded(cg, s2, r: 10, color: RGB(0x131E33))
        strokeRounded(cg, s2, r: 10, color: RGB(0x23324D))
        drawText("BƯỚC 2: TARGET SSH SERVER & PORT FORWARDING (-L)", x: s2.minX + 14, y: s2.minY + 12, size: 12, weight: .bold, color: RGB(0x38BDF8))

        drawField("Target Host / IP", "10.0.1.30", rect: CGRect(x: s2.minX + 14, y: s2.minY + 38, width: 250, height: 48))
        drawField("Port", "22", rect: CGRect(x: s2.minX + 276, y: s2.minY + 38, width: 84, height: 48))
        drawField("Username", "app_user", rect: CGRect(x: s2.minX + 372, y: s2.minY + 38, width: 170, height: 48))
        drawField("Private Key (-i)", "~/.ssh/id_target", rect: CGRect(x: s2.minX + 554, y: s2.minY + 38, width: 282, height: 48))

        drawField("Local Port (0 = tự động)", "3307", rect: CGRect(x: s2.minX + 14, y: s2.minY + 98, width: 266, height: 48))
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
        drawCenteredText("Lưu & Kết nối ngay", rect: btnConn, size: 13, weight: .bold, color: RGB(0xFFFFFF))

        let btnSave = CGRect(x: btnConn.minX - 102, y: footY, width: 92, height: 36)
        fillRounded(cg, btnSave, r: 8, color: RGB(0x27334A))
        strokeRounded(cg, btnSave, r: 8, color: RGB(0x334155))
        drawCenteredText("Lưu lại", rect: btnSave, size: 13, weight: .semibold, color: RGB(0xECEEF2))

        drawText("Huỷ", x: btnSave.minX - 52, y: footY + 9, size: 13, color: RGB(0x8E929B))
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
