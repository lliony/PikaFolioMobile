import Foundation
precondition(pikaCoreVersion() == "1.0.0")
let dir = URL(fileURLWithPath: CommandLine.arguments[1])
try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
let token = ExportToken()
let edit = AssetEdits(rotationDeg: 90, crop: .init(x: 0.125,y: 0.125,w: 0.75,h: 0.75),
                      rating: 4,flag: 1,queued: true,exifOriented: false)
let sources = ["kyoto","alpine","arch"].map { PhotoSource(path: "design-demos/assets/photo-\($0).jpg",edits: edit) }
let frame = FrameSpec(kind: .brand,widthPercent: 8,rgba: 0xffffffff,bottomRatio: 2.2,captionEnabled: true)
let job = FrameJob(id: "0",source: sources[0],frame: nil,caption: "LEICA M11  Summilux 35mm\n35mm  f/2  1/500s  ISO 160",
                   watermark: "PikaFolio",outside: false)
let rows = try exportBatch(jobs: [job],directory: dir.path,global: frame,
                           output: .init(format: .png,jpegQuality: 92,longEdge: 800),previous: nil,token: token)
precondition(rows.first?.outputPath != nil)
let spec = CollageSpec(kind: .grid,longEdge: 640,margin: 12,gap: 8,rgba: 0xffffffff)
let grid = try renderCollageToFile(sources: sources, outputPath: dir.appendingPathComponent("grid.png").path,
                                   spec: spec,format: .png,jpegQuality: 92,token: token)
let plan = try computeCollagePlan(count: 3,spec: spec)
precondition(plan == grid)
print("Swift 批量与拼图通过")

var recipe = job
recipe.source = sources[1]
var fuji = frame
fuji.kind = .fujiRecipe
let cards = try exportBatch(jobs: [recipe],directory: dir.path,global: fuji,
                            output: .init(format: .png,jpegQuality: 92,longEdge: 800),previous: nil,token: token)
precondition(cards[0].outputPath != nil)
var magazine = spec
magazine.kind = .magazine
_ = try renderCollageToFile(sources: sources,outputPath: dir.appendingPathComponent("magazine.png").path,
                            spec: magazine,format: .png,jpegQuality: 92,token: token)

let clean = FrameSpec(kind: .none,widthPercent: 0,rgba: 0xffffffff,bottomRatio: 1,captionEnabled: false)
let plain = FrameJob(id: "clean",source: sources[0],frame: nil,caption: "",watermark: "",outside: false)
let tiffs = try exportBatch(jobs: [plain],directory: dir.path,global: clean,
                            output: .init(format: .tiff16,jpegQuality: 92,longEdge: 320,preserveExif: false,adobeRgb: true),
                            previous: nil,token: token)
precondition(tiffs[0].outputPath != nil)
let tagged = dir.appending(path: "live.jpg")
try tagLivePhotoStill(jpegPath: sources[0].path,outputPath: tagged.path,assetIdentifier: "Pika-P3")
if let clip = ProcessInfo.processInfo.environment["PIKA_TEST_MP4"] {
    let motion = dir.appending(path: "motion.jpg")
    try packMotionPhoto(jpegPath: sources[0].path,mp4Path: clip,outputPath: motion.path,presentationTimestampUs: 500000)
    let info = try inspectMotionPhoto(path: motion.path)
    precondition(info.presentationTimestampUs == 500000 && info.videoLength > 0)
}
print("Swift TIFF 与配对标识通过")
