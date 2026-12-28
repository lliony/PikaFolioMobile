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

let devices = try DeviceStoreHandle(path: dir.appending(path: "devices.sqlite").path)
precondition(deviceRegistry().filter { $0.status == .missing }.count == 117)
let png = try devices.readDevicePng(asset: "pikafolio-camera.png")
let rect = deviceRegistry()[0].rect
let selection = DeviceSelection(cameraId: "auto", finish: nil, viewMode: "base")
let model = "LEICA M11"
let key = try devices.resolveDevice(selection: selection, model: model).asset
precondition(key == "leica-m11.png")
_ = try devices.importDevicePng(asset: key, rect: rect, png: png, customName: nil, family: "camera")
_ = try devices.importDevicePng(asset: "", rect: rect, png: png, customName: "私有", family: "camera")
let pack = dir.appending(path: "device.pikabodies")
let report = try devices.exportPikabodies(path: pack.path)
precondition(report.exportedCount == 1 && report.skippedCustomCount == 1)
try devices.removeDeviceBody(asset: key)
let summary = try devices.inspectPikabodies(path: pack.path)
let restored = try devices.importPikabodies(path: pack.path)
precondition(summary.added == 1 && summary == restored)
var deviceJob = plain
deviceJob.style = FrameStyle(brand: nil, fontPath: nil, watermarkPng: nil, watermarkLeft: false, date: nil,
                             recipe: nil, parameters: nil, film120: false, phone: false, bodyPng: nil, maskPng: nil,
                             zoom: nil, panX: 0, panY: 0, device: selection, cameraModel: model)
deviceJob.filename = "device.png"
var deviceFrame = clean
deviceFrame.kind = .cameraFlip
let result = try exportBatch(jobs: [deviceJob], directory: dir.path, global: deviceFrame,
                             output: .init(format: .png, jpegQuality: 92, longEdge: 800),
                             previous: nil, token: token, deviceStore: devices)
precondition(result[0].outputPath != nil)
print("Swift 设备素材包、私有过滤与取景通过")
