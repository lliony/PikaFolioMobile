import Foundation
import CoreText
import PikaNative

private let chineseFontPath: String? = {
    let paths = ["PingFangSC-Regular", "STHeitiSC-Medium", "HiraginoSansGB-W3", "HiraginoSans-W3"].compactMap { name -> String? in
        let font = CTFontCreateWithName(name as CFString, 16, nil)
        guard CTFontCopyPostScriptName(font) as String == name else { return nil }
        return (CTFontCopyAttribute(font, kCTFontURLAttribute) as? URL)?.path
    } + ["/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/Core/PingFang.ttc",
         "/System/Library/Fonts/STHeiti Medium.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc",
         "/System/Library/Fonts/Core/HiraginoKakuGothic.ttc"]
    return paths.first { FileManager.default.isReadableFile(atPath: $0) }
}()

public enum StudioIssue: LocalizedError {
    case missing, render(String)
    public var errorDescription: String? {
        switch self {

        case .missing: "原图不可用，请重新选择照片"
        case let .render(message): message
        }
    }
}

extension PhotoAsset {
    public var fileURL: URL? {
        if let localIdentifier {
            return URL.applicationSupportDirectory.appending(path: "PikaPhotos").appending(path: localIdentifier)
        }
        guard let name = ["p1":"kyoto", "p2":"alpine", "p3":"arch", "p4":"coast"][id] else { return nil }
        return Bundle.module.url(forResource: "photo-" + name, withExtension: "jpg")
    }

    var nativeEdits: AssetEdits {
        AssetEdits(rotationDeg: UInt16(clamping: rotationDeg),
                   crop: .init(x: crop.x, y: crop.y, w: crop.w, h: crop.h),
                   rating: UInt8(clamping: rating), flag: Int8(flag.rawValue),
                   queued: queuedForExport, exifOriented: exifOriented)
    }

    mutating func restore(_ edit: AssetEdits) {
        rotationDeg = Int(edit.rotationDeg)
        crop = .init(x: edit.crop.x, y: edit.crop.y, w: edit.crop.w, h: edit.crop.h)
        rating = Int(edit.rating)
        flag = AssetFlag(rawValue: Int(edit.flag)) ?? .none
        queuedForExport = edit.queued
        exifOriented = edit.exifOriented
    }

    public func job(_ spec: BorderSpec, directory: URL? = nil) throws -> FrameJob {
        if systemID != nil, let directory {
            let bytes = try originalData()
            var copy = try PhotoAsset.imported(bytes, temporaryDirectory: directory)
            copy.rotationDeg = rotationDeg
            copy.crop = crop
            copy.dateDay = dateDay
            copy.takenAt = takenAt
            copy.filename = filename
            return try copy.job(spec, directory: directory)
        }
        guard let url = directory.flatMap({ dir in localIdentifier.map { dir.appending(path: $0) } })
                ?? fileURL else { throw StudioIssue.missing }
        let title = spec.captionText.isEmpty ? "\(exif.camera)  \(exif.lens)" : spec.captionText
        let detail = spec.subtitle.flatMap { $0.isEmpty ? nil : $0 } ??
            "\(exif.focalLength)  \(exif.aperture)  \(exif.shutter)  \(exif.iso)"
        let caption = title + "\n" + detail
        let make = exif.make?.trimmingCharacters(in: .whitespacesAndNewlines)
        let detectedBrand = make.flatMap { $0.isEmpty ? nil : $0 } ?? exif.camera
        let layouts: [CaptionLayout] = [.classic, .split, .centered, .minimal]
        let marks: [WatermarkStyle] = [.text, .filmDate, .pill, .stamp, .calendar]
        let positions: [WatermarkPosition] = spec.outside
            ? [.borderTl, .borderTc, .borderTr, .borderBl, .borderBc, .borderBr]
            : [.tl, .tc, .tr, .ml, .mc, .mr, .bl, .bc, .br]
        let date = takenAt.map { Date(timeIntervalSince1970: Double($0)) } ?? Date.now
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = "yyyy-MM-dd"
        let day = formatter.string(from: date)
        return FrameJob(id: id, source: PhotoSource(path: url.path, edits: nativeEdits),
                        frame: try spec.frame(), caption: caption,
                        watermark: spec.showWatermark ? spec.watermarkText : "", outside: spec.outside,
                        style: FrameStyle(brand: spec.brand ?? detectedBrand, fontPath: chineseFontPath,
                                          watermarkPng: spec.showWatermark ? spec.watermarkFile.map {
                                              URL.applicationSupportDirectory.appending(path: $0).path
                                          } : nil, watermarkLeft: false, date: day,
                                          recipe: (spec.recipe ?? .chrome).rawValue,
                                          parameters: (spec.recipe ?? .chrome).parameters,
                                          film120: spec.film120 ?? false, phone: spec.phone ?? false,
                                          bodyPng: spec.bodyFile.flatMap { name in
                                              guard UUID(uuidString: String(name.dropLast(4))) != nil, name.hasSuffix(".png") else { return nil }
                                              return URL.applicationSupportDirectory.appending(path: name).path
                                          },
                                          maskPng: nil, zoom: spec.zoom ?? 1.0, panX: spec.panX ?? 0, panY: spec.panY ?? 0,
                                          captionLayout: layouts[min(3, max(0, spec.captionLayout ?? 0))],
                                          watermarkStyle: spec.showWatermark ? marks[min(4, max(0, spec.watermarkStyle ?? 0))] : nil,
                                          watermarkPosition: positions[min(positions.count - 1, max(0, spec.watermarkSlot ?? 8))],
                                          device: spec.bodyFile == nil ? spec.deviceSelection : nil,
                                          cameraModel: exif.camera,
                                          lutPath: spec.lutPath,
                                          lutStrength: spec.lutStrength ?? 100,
                                          exposure: spec.exposure ?? 0,
                                          contrast: spec.contrast ?? 0,
                                          highlights: spec.highlights ?? 0,
                                          shadows: spec.shadows ?? 0,
                                          temp: spec.temp ?? 0,
                                          tint: spec.tint ?? 0,
                                          vibrance: spec.vibrance ?? 0,
                                          saturation: spec.saturation ?? 0),
                        filename: filename)
    }
}

public func openDeviceStore() throws -> DeviceStoreHandle {
    let dir = URL.applicationSupportDirectory
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    return try DeviceStoreHandle(path: dir.appending(path: "devices.sqlite").path)
}

public func lutsDirectory() throws -> URL {
    let dir = URL.applicationSupportDirectory.appending(path: "PikaLuts")
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    return dir
}

extension BorderSpec {
    public var deviceSelection: DeviceSelection {
        DeviceSelection(cameraId: cameraID ?? (phone == true ? "pikafolio-phone" : "auto"),
                        finish: finish, viewMode: viewMode ?? "base")
    }

    public func frame() throws -> FrameSpec {
        let kind: FrameKind
        switch type {
        case .brand: kind = .brand
        case .none: kind = .none
        case .solid: kind = .solid
        case .film: kind = .film
        case .poster: kind = .poster
        case .polaroid: kind = .polaroid
        case .floating: kind = .floating
        case .torn: kind = .torn
        case .filmScan: kind = .filmScan
        case .travel: kind = .travel
        case .journey: kind = .journey
        case .cameraFlip: kind = .cameraFlip
        case .fujiRecipe: kind = .fujiRecipe
        case .popout: kind = .popout
        }
        return FrameSpec(kind: kind, widthPercent: marginMm / 3, rgba: kind == .film ? 0x191919ff : 0xffffffff,
                         bottomRatio: 2.2, captionEnabled: showCaption)
    }
}

public struct NativeRenderBridge: PikaRenderBridge {
    public init() {}
    public func computeRenderPlan(srcWidth: Int, srcHeight: Int, spec: BorderSpec, longEdge: Int) -> RenderPlan {
        let w = UInt32(clamping: srcWidth), h = UInt32(clamping: srcHeight), edge = UInt32(clamping: longEdge)
        let plan: BorderPlan
        do {
            if spec.type == .cameraFlip {
                plan = try openDeviceStore().computeDevicePlan(srcW: w, srcH: h, spec: spec.frame(),
                    targetLongEdge: edge, selection: spec.deviceSelection, model: "")
            } else {
                plan = try computeBorderPlan(srcW: w, srcH: h, spec: spec.frame(), targetLongEdge: edge)
            }
        } catch {
            return RenderPlan(canvasWidth: 0, canvasHeight: 0, photoX: 0, photoY: 0, photoWidth: 0, photoHeight: 0)
        }
        return RenderPlan(canvasWidth: Int(plan.canvasWidth), canvasHeight: Int(plan.canvasHeight),
                          photoX: Int(plan.photo.x), photoY: Int(plan.photo.y),
                          photoWidth: Int(plan.photo.w), photoHeight: Int(plan.photo.h))
    }
}

public struct StudioTask: Sendable, Equatable, Identifiable {
    public let assets: [PhotoAsset]
    public let border: BorderSpec
    public let layout: CollageKind?
    public let layers: [Layer]?
    public var nameTemplate: String?
    public var sequence: UInt32?
    public var id: String { layout == nil ? assets.first?.id ?? "" : "collage" }
    public init(assets: [PhotoAsset], border: BorderSpec, layout: CollageKind?, layers: [Layer]? = nil) {
        self.assets = assets
        self.border = border
        self.layout = layout
        self.layers = layout == .freeform ? layers : nil
    }

    public var countIssue: String? {
        guard let layout else { return nil }
        if layout == .magazine && assets.count != 3 { return "杂志版式需要 3 张照片" }
        if layout == .backdropStrip && !(2...7).contains(assets.count) { return "背景浮框需要 2 至 7 张照片" }
        return (2...20).contains(assets.count) ? nil : "请选择 2 至 20 张照片"
    }

    public var isClean: Bool {
        layout == nil && border.type == .none && !border.showCaption && !border.showWatermark
    }

    public func render(into dir: URL, edge: UInt32, png: Bool, token: ExportToken, displayP3: Bool = false, webp: Bool = false,
                       preserveExif: Bool = true, tiff: Bool = false, adobe: Bool = false,
                       maskUnavailable: () -> Void = {}) throws -> URL {
        if tiff && !isClean { throw StudioIssue.render("16 位 TIFF 仅适用于净图") }
        let format: FileFormat = tiff ? .tiff16 : (webp ? .webp : (png ? .png : .jpg))
        if let countIssue { throw StudioIssue.render(countIssue) }
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let staging = dir.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: staging) }
        var jobs = try assets.map { try $0.job(border, directory: $0.systemID == nil ? nil : staging) }
        if let layout {
            let url = dir.appending(path: UUID().uuidString + (png ? ".png" : ".jpg"))
            let spec = CollageSpec(kind: layout, longEdge: edge, margin: edge/40, gap: edge/100, rgba: 0xffffffff, displayP3: displayP3, layers: layers)
            _ = try renderCollageToFile(sources: jobs.map(\.source), outputPath: url.path, spec: spec,
                                        format: format, jpegQuality: 92, token: token)
            return url
        }
        guard jobs.count == 1 else { throw StudioIssue.missing }
        if border.type == .popout {
            let mask = try? SubjectMaskService.generate(jobs[0], in: dir, token: token)
            if mask == nil { maskUnavailable() }
            jobs[0].style?.maskPng = mask
        }
        jobs[0].sequence = sequence
        let rows = try exportBatch(jobs: jobs, directory: dir.path, global: border.frame(),
                                   output: OutputSpec(format: format, jpegQuality: 92, longEdge: edge, displayP3: displayP3, preserveExif: preserveExif, adobeRgb: adobe),
                                   previous: nil, token: token, nameTemplate: nameTemplate,
                                   deviceStore: border.type == .cameraFlip ? try openDeviceStore() : nil)
        guard let path = rows.first?.outputPath else { throw StudioIssue.render(rows.first?.failure ?? "渲染失败") }
        return URL(fileURLWithPath: path)
    }
}

extension PhotoAsset {
    public func send(to client: QuickClient, catalog: CatalogHandle, border: BorderSpec, delivery: Delivery) async -> Bool {
        let directory = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory) }
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            let job: FrameJob
            if delivery == .original && systemID != nil {
                let url = directory.appending(path: "source")
                if video == true { try await copyVideo(to: url) }
                else { try originalData().write(to: url) }
                job = FrameJob(id: id, source: PhotoSource(path: url.path, edits: nativeEdits), frame: nil,
                               caption: "", watermark: "", outside: false)
            } else {
                var frame = try self.job(border, directory: systemID == nil ? nil : directory)
                frame.id = id
                job = frame
            }
            let name = localIdentifier == nil && systemID == nil ? (filename as NSString).deletingPathExtension + ".jpg" : filename
            let item = QuickUpload(filename: name, job: job, delivery: delivery,
                                   deviceStore: delivery == .renderedJpg && border.type == .cameraFlip ? try openDeviceStore() : nil)
            return client.sendBatch(items: [item], directory: directory.path, catalog: catalog).first?.error == nil
        } catch {
            try? catalog.recordQuickTransfer(direction: "send", peer: client.peer(), filename: filename,
                bytes: 0, status: "failed", error: "原文件不可用，请检查授权或网络")
            return false
        }
    }
}
