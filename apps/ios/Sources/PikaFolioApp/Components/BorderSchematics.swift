import SwiftUI
import PikaFolioCore

struct BorderCardMeta: Identifiable {
    let type: BorderType
    let subtitle: String
    let group: String
    var id: String { type.rawValue }
}

enum BorderCatalogUI {
    static let groups = ["全部", "经典", "胶片", "创意", "设备"]

    static let all: [BorderCardMeta] = [
        .init(type: .none, subtitle: "纯画面无留白", group: "经典"),
        .init(type: .brand, subtitle: "底部徽标与参数", group: "经典"),
        .init(type: .solid, subtitle: "四边画廊卡纸", group: "经典"),
        .init(type: .polaroid, subtitle: "宽底留白手写感", group: "经典"),
        .init(type: .filmScan, subtitle: "底片轨齿孔边码", group: "胶片"),
        .init(type: .film, subtitle: "经典黑边双排孔", group: "胶片"),
        .init(type: .poster, subtitle: "展览标题排版", group: "胶片"),
        .init(type: .floating, subtitle: "毛玻璃背景浮影", group: "经典"),
        .init(type: .travel, subtitle: "票根打孔与邮戳", group: "创意"),
        .init(type: .torn, subtitle: "手撕锯齿纸边缘", group: "创意"),
        .init(type: .popout, subtitle: "主体跃出上边界", group: "创意"),
        .init(type: .fujiRecipe, subtitle: "胶片模拟参数卡", group: "胶片"),
        .init(type: .journey, subtitle: "车窗与舷窗取景", group: "创意"),
        .init(type: .cameraFlip, subtitle: "真实相机/手机机身", group: "设备"),
    ]

    static let featured: [BorderType] = [.brand, .polaroid, .filmScan, .journey, .cameraFlip, .solid]

    static func subtitle(for type: BorderType) -> String {
        all.first(where: { $0.type == type })?.subtitle ?? ""
    }
}

/// 对齐桌面端 StyleCards.tsx（96×72）的 14 款高辨识度边框结构示意图
struct BorderSchematicView: View {
    let type: BorderType
    let palette: PikaPalette

    var body: some View {
        Canvas { ctx, size in
            let sx = { (v: CGFloat) in size.width * (v / 96.0) }
            let sy = { (v: CGFloat) in size.height * (v / 72.0) }
            let rect = { (x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat) in
                CGRect(x: sx(x), y: sy(y), width: sx(w), height: sy(h))
            }
            let rrect = { (x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, r: CGFloat) in
                Path(roundedRect: rect(x, y, w, h), cornerRadius: sx(r))
            }

            let frameLight = Color(hex: 0xF3F2EE)
            let frameDark = Color(hex: 0x1A1B1E)
            let frameMid = Color(hex: 0x7D7E87)
            let borderStroke = Color(hex: 0x45464D)
            let accent = palette.accent
            let photoGrad = GraphicsContext.Shading.linearGradient(
                Gradient(colors: [Color(hex: 0x536976), Color(hex: 0xA97B60), Color(hex: 0x2B323A)]),
                startPoint: CGPoint(x: 0, y: 0),
                endPoint: CGPoint(x: 0, y: size.height)
            )
            let c = ctx
            let drawPhoto = { (x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, r: CGFloat) in
                c.fill(rrect(x, y, w, h, r), with: photoGrad)
            }

            switch type {
            case .none:
                ctx.stroke(rrect(8, 8, 80, 56, 4), with: .color(frameMid.opacity(0.7)),
                           style: StrokeStyle(lineWidth: sx(1.3), dash: [sx(3.5), sx(3)]))
                ctx.stroke(Path(ellipseIn: rect(36, 24, 24, 24)), with: .color(frameMid), lineWidth: sx(1.8))
                var slash = Path()
                slash.move(to: CGPoint(x: sx(39.5), y: sy(44.5)))
                slash.addLine(to: CGPoint(x: sx(56.5), y: sy(27.5)))
                ctx.stroke(slash, with: .color(frameMid), style: StrokeStyle(lineWidth: sx(1.8), lineCap: .round))

            case .brand:
                ctx.fill(rrect(7, 7, 82, 58, 3), with: .color(frameLight))
                ctx.stroke(rrect(7, 7, 82, 58, 3), with: .color(borderStroke.opacity(0.22)), lineWidth: sx(0.9))
                drawPhoto(12, 11, 72, 38, 1.5)
                ctx.fill(rrect(14, 54.5, 22, 2.8, 1.2), with: .color(Color(hex: 0x26272C)))
                ctx.fill(rrect(14, 59.5, 14, 1.9, 0.9), with: .color(Color(hex: 0x76777F)))
                ctx.fill(rrect(62, 56.2, 11, 2.1, 1.0), with: .color(Color(hex: 0x76777F)))
                ctx.fill(Path(ellipseIn: rect(75.8, 54, 6.4, 6.4)), with: .color(accent))

            case .solid:
                ctx.fill(rrect(8, 8, 80, 56, 3), with: .color(frameLight))
                ctx.stroke(rrect(8, 8, 80, 56, 3), with: .color(borderStroke.opacity(0.24)), lineWidth: sx(0.9))
                drawPhoto(16, 15, 64, 42, 1.5)

            case .polaroid:
                ctx.fill(rrect(14, 5, 68, 62, 3), with: .color(frameLight))
                ctx.stroke(rrect(14, 5, 68, 62, 3), with: .color(borderStroke.opacity(0.24)), lineWidth: sx(0.9))
                drawPhoto(19, 10, 58, 38, 1.2)
                ctx.fill(rrect(34, 56, 28, 2.4, 1.2), with: .color(Color(hex: 0x97958E)))

            case .filmScan:
                ctx.fill(rrect(6, 7, 84, 58, 2.5), with: .color(frameDark))
                ctx.stroke(rrect(6, 7, 84, 58, 2.5), with: .color(borderStroke), lineWidth: sx(0.9))
                for x in [11, 21, 31, 41, 51, 61, 71, 80] as [CGFloat] {
                    ctx.fill(rrect(x, 10, 4.6, 3.2, 0.8), with: .color(Color(hex: 0xDCDCE2)))
                    ctx.fill(rrect(x, 58.8, 4.6, 3.2, 0.8), with: .color(Color(hex: 0xDCDCE2)))
                }
                drawPhoto(12, 16.5, 72, 38, 1.2)
                ctx.fill(rrect(14, 55.6, 11, 1.7, 0.8), with: .color(accent))
                ctx.fill(rrect(73, 55.6, 9, 1.7, 0.8), with: .color(accent.opacity(0.85)))

            case .film:
                ctx.fill(rrect(7, 7, 82, 58, 2.5), with: .color(frameDark))
                for x in [11, 21, 31, 41, 51, 61, 71, 81] as [CGFloat] {
                    ctx.fill(rrect(x, 9.5, 4.2, 4.0, 2.0), with: .color(frameLight))
                    ctx.fill(rrect(x, 58.5, 4.2, 4.0, 2.0), with: .color(frameLight))
                }
                drawPhoto(12, 16.5, 72, 39, 1.2)

            case .poster:
                ctx.fill(rrect(10, 5, 76, 62, 3), with: .color(frameLight))
                ctx.stroke(rrect(10, 5, 76, 62, 3), with: .color(borderStroke.opacity(0.24)), lineWidth: sx(0.9))
                drawPhoto(15, 9.5, 66, 35.5, 1.2)
                ctx.fill(rrect(15, 49.5, 34, 3.3, 1.2), with: .color(Color(hex: 0x232429)))
                ctx.fill(rrect(15, 55.5, 48, 1.9, 0.9), with: .color(Color(hex: 0x7B7C84)))
                ctx.fill(rrect(15, 59.5, 22, 1.9, 0.9), with: .color(Color(hex: 0x9A9BA2)))
                ctx.fill(rrect(70, 50, 11, 2.6, 1.0), with: .color(accent))

            case .floating:
                ctx.fill(rrect(7, 7, 82, 58, 6), with: .color(Color(hex: 0x5D6A74).opacity(0.62)))
                ctx.fill(rrect(16, 13, 64, 41, 5), with: .color(Color.black.opacity(0.25)))
                drawPhoto(15, 12, 64, 41, 4.5)
                ctx.stroke(rrect(15, 12, 64, 41, 4.5), with: .color(Color.white.opacity(0.42)), lineWidth: sx(1))
                ctx.fill(rrect(38, 58.5, 20, 2.2, 1.1), with: .color(Color.white.opacity(0.85)))

            case .travel:
                ctx.fill(rrect(8, 8, 80, 56, 3.5), with: .color(Color(hex: 0xECE5D8)))
                ctx.stroke(rrect(8, 8, 80, 56, 3.5), with: .color(borderStroke.opacity(0.25)), lineWidth: sx(0.9))
                drawPhoto(14, 13, 68, 33, 1.5)
                ctx.fill(Path(ellipseIn: rect(4.4, 45.4, 7.2, 7.2)), with: .color(palette.surface))
                ctx.fill(Path(ellipseIn: rect(84.4, 45.4, 7.2, 7.2)), with: .color(palette.surface))
                var perf = Path()
                perf.move(to: CGPoint(x: sx(14), y: sy(50.5)))
                perf.addLine(to: CGPoint(x: sx(82), y: sy(50.5)))
                ctx.stroke(perf, with: .color(Color(hex: 0x938B7E)), style: StrokeStyle(lineWidth: sx(1), dash: [sx(2.5), sx(2.2)]))
                ctx.fill(rrect(16, 55, 24, 2.6, 1.0), with: .color(Color(hex: 0x2B2A28)))
                ctx.fill(rrect(68, 55, 12, 2.6, 1.0), with: .color(accent))

            case .torn:
                var outer = Path()
                outer.move(to: CGPoint(x: sx(10), y: sy(8)))
                outer.addLine(to: CGPoint(x: sx(86), y: sy(8)))
                outer.addLine(to: CGPoint(x: sx(86), y: sy(56)))
                for (x, y) in [(81,60),(75,55),(69,61),(63,56),(57,61),(51,56),(45,62),(39,56),(33,61),(27,56),(21,61),(15,56),(10,60)] as [(CGFloat, CGFloat)] {
                    outer.addLine(to: CGPoint(x: sx(x), y: sy(y)))
                }
                outer.closeSubpath()
                ctx.fill(outer, with: .color(frameLight))
                ctx.stroke(outer, with: .color(borderStroke.opacity(0.25)), lineWidth: sx(0.9))
                var inner = Path()
                inner.move(to: CGPoint(x: sx(15), y: sy(13)))
                inner.addLine(to: CGPoint(x: sx(81), y: sy(13)))
                inner.addLine(to: CGPoint(x: sx(81), y: sy(49)))
                for (x, y) in [(75,52),(69,48),(63,53),(57,48),(51,52),(45,48),(39,53),(33,48),(27,52),(21,48),(15,51)] as [(CGFloat, CGFloat)] {
                    inner.addLine(to: CGPoint(x: sx(x), y: sy(y)))
                }
                inner.closeSubpath()
                ctx.fill(inner, with: photoGrad)

            case .popout:
                ctx.fill(rrect(10, 15, 76, 49, 3), with: .color(frameLight))
                ctx.stroke(rrect(10, 15, 76, 49, 3), with: .color(borderStroke.opacity(0.25)), lineWidth: sx(0.9))
                drawPhoto(16, 21, 64, 37, 1.5)
                var peak = Path()
                peak.move(to: CGPoint(x: sx(34), y: sy(58)))
                peak.addLine(to: CGPoint(x: sx(43), y: sy(26)))
                peak.addLine(to: CGPoint(x: sx(48), y: sy(8)))
                peak.addLine(to: CGPoint(x: sx(53), y: sy(26)))
                peak.addLine(to: CGPoint(x: sx(62), y: sy(58)))
                peak.closeSubpath()
                ctx.fill(peak, with: .color(Color(hex: 0xD8D6D0)))
                ctx.stroke(peak, with: .color(Color(hex: 0x26272C)), lineWidth: sx(1.2))
                ctx.fill(Path(ellipseIn: rect(44.8, 10.8, 6.4, 6.4)), with: .color(accent))

            case .fujiRecipe:
                ctx.fill(rrect(8, 7, 80, 58, 3), with: .color(frameDark))
                ctx.stroke(rrect(8, 7, 80, 58, 3), with: .color(borderStroke), lineWidth: sx(0.9))
                drawPhoto(13, 11, 70, 35.5, 1.2)
                ctx.fill(rrect(14, 50.5, 16, 3.1, 1.0), with: .color(accent))
                ctx.fill(rrect(34, 51, 14, 2.2, 1.0), with: .color(frameMid))
                ctx.fill(rrect(52, 51, 14, 2.2, 1.0), with: .color(frameMid))
                ctx.fill(rrect(70, 51, 12, 2.2, 1.0), with: .color(frameMid))
                ctx.fill(rrect(14, 57.5, 22, 1.9, 0.9), with: .color(Color(hex: 0xD2D4DC).opacity(0.65)))
                ctx.fill(rrect(40, 57.5, 18, 1.9, 0.9), with: .color(Color(hex: 0xD2D4DC).opacity(0.45)))
                ctx.fill(rrect(62, 57.5, 20, 1.9, 0.9), with: .color(Color(hex: 0xD2D4DC).opacity(0.45)))

            case .journey:
                ctx.fill(rrect(9, 12, 78, 44, 10), with: .color(frameLight))
                ctx.stroke(rrect(9, 12, 78, 44, 10), with: .color(borderStroke.opacity(0.25)), lineWidth: sx(0.9))
                drawPhoto(14, 17, 68, 34, 6)
                var hills = Path()
                hills.move(to: CGPoint(x: sx(18), y: sy(50)))
                hills.addLine(to: CGPoint(x: sx(35), y: sy(31)))
                hills.addLine(to: CGPoint(x: sx(46), y: sy(41)))
                hills.addLine(to: CGPoint(x: sx(56), y: sy(33)))
                hills.addLine(to: CGPoint(x: sx(76), y: sy(50)))
                hills.closeSubpath()
                ctx.fill(hills, with: .color(Color(hex: 0x282D34).opacity(0.72)))
                ctx.fill(Path(ellipseIn: rect(60.2, 19.2, 9.6, 9.6)), with: .color(accent))
                var sill = Path()
                sill.move(to: CGPoint(x: sx(7), y: sy(63)))
                sill.addLine(to: CGPoint(x: sx(89), y: sy(63)))
                ctx.stroke(sill, with: .color(frameLight), style: StrokeStyle(lineWidth: sx(2.8), lineCap: .round))

            case .cameraFlip:
                ctx.fill(rrect(10, 18, 76, 46, 5), with: .color(Color(hex: 0x2B2C32)))
                ctx.stroke(rrect(10, 18, 76, 46, 5), with: .color(Color(hex: 0x8A8C96)), lineWidth: sx(1.2))
                var prism = Path()
                prism.move(to: CGPoint(x: sx(26), y: sy(18)))
                prism.addLine(to: CGPoint(x: sx(31), y: sy(11)))
                prism.addLine(to: CGPoint(x: sx(51), y: sy(11)))
                prism.addLine(to: CGPoint(x: sx(56), y: sy(18)))
                prism.closeSubpath()
                ctx.fill(prism, with: .color(Color(hex: 0x3A3B43)))
                ctx.stroke(prism, with: .color(Color(hex: 0x8A8C96)), lineWidth: sx(1.1))
                ctx.fill(rrect(66, 13, 11, 5, 1.6), with: .color(accent))
                drawPhoto(17, 25, 48, 32, 2)
                ctx.stroke(rrect(17, 25, 48, 32, 2), with: .color(Color(hex: 0xD0D2DA)), lineWidth: sx(1))
                ctx.stroke(Path(ellipseIn: rect(70.5, 28.5, 9, 9)), with: .color(Color(hex: 0xA2A4AE)), lineWidth: sx(1.3))
                ctx.fill(Path(ellipseIn: rect(72.8, 45.8, 4.4, 4.4)), with: .color(Color(hex: 0xA2A4AE)))
                ctx.fill(Path(ellipseIn: rect(72.8, 52.8, 4.4, 4.4)), with: .color(Color(hex: 0xA2A4AE)))
            }
        }
    }
}
