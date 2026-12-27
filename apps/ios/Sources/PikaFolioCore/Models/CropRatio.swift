import Foundation

public enum CropRatio: String, CaseIterable {
    case original = "原图", square = "1:1", portrait = "4:5", classic = "3:2", wide = "16:9", cinema = "2.35:1"

    var value: Double {
        switch self {
        case .original: 0
        case .square: 1
        case .portrait: 0.8
        case .classic: 1.5
        case .wide: 16.0/9
        case .cinema: 2.35
        }
    }
}

extension PhotoAsset {
    private var aspect: Double {
        rotationDeg % 180 == 0 ? Double(width)/Double(height) : Double(height)/Double(width)
    }
    public var croppedAspect: Double { aspect * crop.w / crop.h }
    public var cropLabel: String {
        if crop == .full { return "原图" }
        return CropRatio.allCases.first { abs($0.value - croppedAspect) < 1e-6 }?.rawValue ?? "已裁切"
    }
    func centerCrop(_ ratio: CropRatio) -> NormalizedRect {
        guard ratio != .original else { return .full }
        let w = min(1,ratio.value/aspect), h = min(1,aspect/ratio.value)
        return NormalizedRect(x: (1-w)/2, y: (1-h)/2, w: w, h: h)
    }
}
