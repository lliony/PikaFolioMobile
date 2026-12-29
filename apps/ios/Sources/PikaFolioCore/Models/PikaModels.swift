import Foundation

public struct NormalizedRect: Codable, Equatable, Sendable {
    public var x: Double
    public var y: Double
    public var w: Double
    public var h: Double

    public static let full = NormalizedRect(x: 0, y: 0, w: 1, h: 1)

    public init(x: Double, y: Double, w: Double, h: Double) {
        self.x = x
        self.y = y
        self.w = w
        self.h = h
    }

    /// 顺时针旋转 90° 与裁切同事务联动：(1 - y - h, x, h, w)
    public func rotatedCW90() -> NormalizedRect {
        NormalizedRect(x: max(0, 1.0 - y - h), y: x, w: h, h: w)
    }
}

public enum AssetFlag: Int, Codable, Equatable, Sendable {
    case rejected = -1
    case none = 0
    case picked = 1
}

public enum AssetAvailability: String, Codable, Equatable, Sendable {
    case ready
    case cloudOnly
    case revoked
    case missing
}

public struct ExifSummary: Codable, Equatable, Sendable {
    public let make: String?
    public let camera: String
    public let lens: String
    public let focalLength: String
    public let aperture: String
    public let shutter: String
    public let iso: String
    public let colorSpace: String

    public init(
        make: String? = nil,
        camera: String,
        lens: String,
        focalLength: String,
        aperture: String,
        shutter: String,
        iso: String,
        colorSpace: String = "Display P3"
    ) {
        self.make = make
        self.camera = camera
        self.lens = lens
        self.focalLength = focalLength
        self.aperture = aperture
        self.shutter = shutter
        self.iso = iso
        self.colorSpace = colorSpace
    }
}

public struct PhotoAsset: Identifiable, Codable, Equatable, Sendable {
    public let id: String
    public let localIdentifier: String?
    public var takenAt: Int64?
    public var systemID: String?
    public var dhash: Int64?
    public var video: Bool?
    public var live: Bool?
    public var title: String
    public var filename: String
    public var dateDay: String
    public var dateGroupLabel: String
    public var formatBadge: String
    public var width: Int
    public var height: Int
    public var rotationDeg: Int
    public var exifOriented: Bool
    public var crop: NormalizedRect
    public var rating: Int
    public var flag: AssetFlag
    public var queuedForExport: Bool
    public var availability: AssetAvailability
    public var exif: ExifSummary
    public var previewHexTop: UInt32
    public var previewHexBottom: UInt32

    public mutating func rotateCW90() {
        rotationDeg = (rotationDeg + 90) % 360
        crop = crop.rotatedCW90()
    }
}

/// 桌面端 14 款单图边框枚举（与 crates/domain 对齐）
public enum BorderType: String, CaseIterable, Identifiable, Codable, Sendable {
    case brand = "brand"
    case polaroid = "polaroid"
    case film = "film"
    case poster = "poster"
    case fujiRecipe = "fuji-recipe"
    case torn = "torn"
    case none = "none"
    case solid = "solid"
    case floating = "floating"
    case filmScan = "film-scan"
    case travel = "travel"
    case journey = "journey"
    case cameraFlip = "camera-flip"
    case popout = "popout"

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .brand: return "品牌画框"
        case .polaroid: return "拍立得"
        case .film: return "胶片"
        case .poster: return "海报"
        case .fujiRecipe: return "富士配方"
        case .torn: return "撕拉相纸"
        case .none: return "无边框"
        case .solid: return "纯色"
        case .floating: return "悬浮模糊"
        case .filmScan: return "胶片扫描"
        case .travel: return "旅行"
        case .journey: return "旅途窗景"
        case .cameraFlip: return "设备取景"
        case .popout: return "破框画框"
        }
    }

    public static let featuredSix: [BorderType] = [
        .brand, .polaroid, .film, .poster, .solid, .none
    ]
}

/// 7 大拼图布局（与 crates/domain 对齐）
public enum CollageLayout: String, CaseIterable, Identifiable, Codable, Sendable {
    case auto, grid, masonry, strip, freeform, magazine, backdropStrip

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .auto: return "自适应"
        case .grid: return "网格"
        case .masonry: return "瀑布流"
        case .strip: return "长图"
        case .freeform: return "自由画板"
        case .magazine: return "1+2 杂志"
        case .backdropStrip: return "背景浮框"
        }
    }
}

public enum FilmRecipe: String, Codable, CaseIterable, Sendable {
    case chrome = "CLASSIC CHROME", negative = "CLASSIC NEG.", prova = "PROVA", acros = "ACROS+R"

    public var parameters: String {
        switch self {
        case .chrome: "DR 400    /    H -1    S +2    COLOR +1    WB 5200K"
        case .negative: "DR 200    /    H -2    S +1    COLOR +2    WB 5600K"
        case .prova: "DR 100    /    H 0    S 0    COLOR 0    WB AUTO"
        case .acros: "DR 200    /    H +1    S +2    GRAIN STRONG    R"
        }
    }
}

public struct BorderSpec: Codable, Equatable, Sendable {
    public var type: BorderType
    public var marginMm: Double
    public var showCaption: Bool
    public var showWatermark: Bool
    public var captionText = ""
    public var subtitle: String?
    public var watermarkText = "PikaFolio"
    public var outside = false
    public var watermarkFile: String?
    // 旧版目录中的装裱设置没有这些键。
    public var brand: String?
    public var film120: Bool?
    public var phone: Bool?
    public var recipe: FilmRecipe?
    public var zoom: Double?
    public var panX: Double?
    public var panY: Double?
    public var bodyFile: String?
    public var cameraID: String?
    public var finish: String?
    public var viewMode: String?
    public var captionLayout: Int?
    public var watermarkStyle: Int?
    public var watermarkSlot: Int?
    public var lutPath: String?
    public var lutStrength: Double?
    public var exposure: Double?
    public var contrast: Double?
    public var highlights: Double?
    public var shadows: Double?
    public var temp: Double?
    public var tint: Double?
    public var vibrance: Double?
    public var saturation: Double?

    public var hasColorAdjust: Bool {
        lutPath != nil || abs(exposure ?? 0) > 1e-4 || abs(contrast ?? 0) > 1e-4 ||
        abs(highlights ?? 0) > 1e-4 || abs(shadows ?? 0) > 1e-4 ||
        abs(temp ?? 0) > 1e-4 || abs(tint ?? 0) > 1e-4 ||
        abs(vibrance ?? 0) > 1e-4 || abs(saturation ?? 0) > 1e-4
    }

    public mutating func resetColorAdjust() {
        lutPath = nil; lutStrength = nil; exposure = nil; contrast = nil
        highlights = nil; shadows = nil; temp = nil; tint = nil
        vibrance = nil; saturation = nil
    }

    public static let `default` = BorderSpec(
        type: .brand,
        marginMm: 18,
        showCaption: true,
        showWatermark: false
    )

    public init(type: BorderType, marginMm: Double, showCaption: Bool, showWatermark: Bool) {
        self.type = type
        self.marginMm = marginMm
        self.showCaption = showCaption
        self.showWatermark = showWatermark
    }
}

public struct RenderPlan: Equatable, Sendable {
    public let canvasWidth: Int
    public let canvasHeight: Int
    public let photoX: Int
    public let photoY: Int
    public let photoWidth: Int
    public let photoHeight: Int
}

/// 应用默认通过 NativeRenderBridge 调用 Rust 几何计算。
public protocol PikaRenderBridge: Sendable {
    func computeRenderPlan(srcWidth: Int, srcHeight: Int, spec: BorderSpec, longEdge: Int) -> RenderPlan
}

public struct FallbackRenderBridge: PikaRenderBridge {
    public init() {}

    public func computeRenderPlan(srcWidth: Int, srcHeight: Int, spec: BorderSpec, longEdge: Int) -> RenderPlan {
        let safeW = max(1, srcWidth)
        let safeH = max(1, srcHeight)
        let scale = Double(longEdge) / Double(max(safeW, safeH))
        let pw = max(1, Int((Double(safeW) * scale).rounded()))
        let ph = max(1, Int((Double(safeH) * scale).rounded()))
        if spec.type == .none {
            return RenderPlan(canvasWidth: pw, canvasHeight: ph, photoX: 0, photoY: 0, photoWidth: pw, photoHeight: ph)
        }
        let side = Int((Double(min(pw, ph)) * (spec.marginMm / 300.0)).rounded())
        let bottomMultiplier: Double = (spec.type == .polaroid || spec.type == .poster) ? 2.6 : (spec.type == .brand ? 2.1 : 1.0)
        let bottom = Int((Double(side) * bottomMultiplier).rounded())
        return RenderPlan(
            canvasWidth: pw + side * 2,
            canvasHeight: ph + side + bottom,
            photoX: side,
            photoY: side,
            photoWidth: pw,
            photoHeight: ph
        )
    }
}
