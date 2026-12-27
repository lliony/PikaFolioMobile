import PikaNative

public struct StudioOutputSettings: Codable, Equatable {
    public enum Format: String, Codable { case jpg, png, webp, tiff16 }
    public var format = Format.jpg
    public var p3 = false
    public var adobe = false
    public var preserve = true
    public var edge: UInt32 = 2048
    public var template = "{name}-PikaFolio"
    public init() {}
}

struct DraftLayer: Codable {
    let x, y, scale, degrees: Double
    init(_ value: Layer) {
        (x,y,scale,degrees) = (value.x,value.y,value.scale,value.degrees)
    }
    var layer: Layer { Layer(x: x, y: y, scale: scale, degrees: degrees) }
}

struct StudioDraft: Codable {
    let system: Bool
    let queue: [String]
    let collage: Bool
    let layout: CollageLayout
    let vertical: Bool
    let order: [String]
    let turns: [String:Int]
    let layers: [Int:DraftLayer]
    let frame: BorderSpec
    let overrides: [String:BorderSpec]
    let output: StudioOutputSettings
}
