import SwiftUI

public enum PikaThemeMode: String, CaseIterable, Codable, Sendable {
    case light // 白纸古铜
    case dark  // 黑曜香槟

    public var displayName: String {
        switch self {
        case .light: return "白纸古铜"
        case .dark: return "黑曜香槟"
        }
    }
}

/// 严格对齐 docs/MOBILE_UI_SPEC.md 的双主题视觉 Token
public struct PikaPalette: Sendable {
    public let mode: PikaThemeMode
    public let bg: Color
    public let surface: Color
    public let surfaceSubtle: Color
    public let elevated: Color
    public let stage: Color
    public let text: Color
    public let textSub: Color
    public let textMuted: Color
    public let accent: Color
    public let accentSoft: Color
    public let accentBorder: Color
    public let accentText: Color
    public let keep: Color
    public let reject: Color
    public let hairline: Color

    public static func forMode(_ mode: PikaThemeMode) -> PikaPalette {
        switch mode {
        case .light:
            return PikaPalette(
                mode: .light,
                bg: Color(hex: 0xF7F7F6),
                surface: Color(hex: 0xFFFFFF),
                surfaceSubtle: Color(hex: 0xF0F0EE),
                elevated: Color(hex: 0xE5E5E3),
                stage: Color(hex: 0xECEAE4),
                text: Color(hex: 0x191715),
                textSub: Color(hex: 0x524E48),
                textMuted: Color(hex: 0x66615A),
                accent: Color(hex: 0x915108),
                accentSoft: Color(hex: 0x915108).opacity(0.10),
                accentBorder: Color(hex: 0x915108).opacity(0.28),
                accentText: Color(hex: 0xFFFFFF),
                keep: Color(hex: 0x087650),
                reject: Color(hex: 0xC73933),
                hairline: Color(hex: 0x191715).opacity(0.08)
            )
        case .dark:
            return PikaPalette(
                mode: .dark,
                bg: Color(hex: 0x141516),
                surface: Color(hex: 0x1D1E20),
                surfaceSubtle: Color(hex: 0x26272A),
                elevated: Color(hex: 0x323336),
                stage: Color(hex: 0x101112),
                text: Color(hex: 0xF3F1ED),
                textSub: Color(hex: 0xA6A29B),
                textMuted: Color(hex: 0xAAA59F),
                accent: Color(hex: 0xDDBD8B),
                accentSoft: Color(hex: 0xDDBD8B).opacity(0.14),
                accentBorder: Color(hex: 0xDDBD8B).opacity(0.32),
                accentText: Color(hex: 0x141516),
                keep: Color(hex: 0x6CD3A1),
                reject: Color(hex: 0xFF817A),
                hairline: Color.white.opacity(0.08)
            )
        }
    }
}

/// 弧度体系：全胶囊 + 正圆 + 同心超椭圆
public enum PikaRadius {
    public static let pill: CGFloat = 999
    public static let sheetTop: CGFloat = 30
    public static let frameCard: CGFloat = 18
    public static let heroPhoto: CGFloat = 16
    public static let gridPhoto: CGFloat = 14
    public static let filmstrip: CGFloat = 10
}

/// 统一中英文字体排版系统（New York 衬线 + SF Pro / PingFang SC 正文 + SF Mono 等宽参数）
public enum PikaTypography {
    public static let brand = Font.system(size: 19, weight: .semibold, design: .serif)
    public static let dateDay = Font.system(size: 32, weight: .semibold, design: .serif)
    public static let sheetTitle = Font.system(size: 17, weight: .semibold, design: .default)
    public static let sectionTitle = Font.system(size: 15, weight: .semibold, design: .default)
    public static let body = Font.system(size: 14, weight: .regular, design: .default)
    public static let caption = Font.system(size: 12, weight: .regular, design: .default)
    public static let mono = Font.system(size: 11, weight: .medium, design: .monospaced)
}

public extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }
}
