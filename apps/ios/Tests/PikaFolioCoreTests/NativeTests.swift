import Foundation
import XCTest
import ImageIO
import PikaNative
@testable import PikaFolioCore

final class NativeTests: XCTestCase {
    private func temp() throws -> URL {
        let url = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: url) }
        return url
    }

    @MainActor func testGalleryMetadataRenameAndHistory() async throws {
        let path = try temp().appending(path: "library.sqlite").path
        let store = PikaStore(catalogPath: path)
        await store.indexLocalPhotos()
        let db = try XCTUnwrap(store.catalog)
        let first = store.assets[0]
        let hash = try XCTUnwrap(first.dhash)
        store.camera = first.exif.camera
        store.lens = first.exif.lens
        store.kind = "raw"
        XCTAssertEqual(store.filteredAssets.map(\.id),[first.id])
        XCTAssertTrue(try db.listEquipment().cameras.contains(store.camera))
        store.setFlag(.rejected, for: first.id)
        store.hideRejected = true
        XCTAssertTrue(store.filteredAssets.isEmpty)
        store.resetFilters()
        store.selectedBatchIds = [first.id]
        store.rename("旅途-{index}")
        try db.recordQuickTransfer(direction: "send",peer: "local",filename: "山.jpg",bytes: 42,status: "failed",error: "离线")
        let again = PikaStore(catalogPath: path)
        XCTAssertEqual(again.assets[0].filename,"旅途-1.DNG")
        XCTAssertEqual(again.assets[0].fileURL,first.fileURL)
        XCTAssertEqual(again.assets[0].dhash,hash)
        XCTAssertEqual(try again.catalog?.listQuickHistory().first?.error,"离线")
        XCTAssertNil(again.issue)
    }

    func testTagsPresetsAndCropAfterReopen() throws {
        let path = try temp().appending(path: "library.sqlite").path
        let store = PikaStore(catalogPath: path)
        let id = store.assets[0].id
        store.createTag("山")
        store.createTag("展览")
        for tag in store.tags {
            store.selectedBatchIds = [id]
            store.tagBatch(tag.id, include: true)
        }
        for ratio in CropRatio.allCases {
            store.setCrop(ratio, for: id)
            XCTAssertEqual(store.assets[0].cropLabel, ratio.rawValue)
        }
        store.rotateCW90(for: id)
        store.globalBorderSpec.recipe = .acros
        store.globalBorderSpec.captionText = "雪山"
        store.globalBorderSpec.subtitle = "京都 · 十月"
        store.savePreset("纪实", for: id)
        let again = PikaStore(catalogPath: path)
        XCTAssertEqual(again.tags.count, 2)
        again.keyword = "l100"
        again.filterTags(Set(again.tags.map(\.id)))
        XCTAssertEqual(again.filteredAssets.map(\.id), [id])
        XCTAssertEqual(again.assets[0].croppedAspect, 1 / 2.35, accuracy: 1e-6)
        let preset = try XCTUnwrap(again.presets.first)
        again.globalBorderSpec = .default
        again.applyPreset(preset, for: id)
        XCTAssertEqual(again.globalBorderSpec, store.globalBorderSpec)
        XCTAssertEqual(try again.assets[0].job(again.globalBorderSpec).caption, "雪山\n京都 · 十月")
        again.deletePreset(preset.id)
        XCTAssertTrue(again.presets.isEmpty)
        again.selectedBatchIds = [id]
        again.tagBatch(try XCTUnwrap(again.tags.first).id, include: false)
        XCTAssertTrue(again.filteredAssets.isEmpty)
        XCTAssertNil(again.issue)
    }

    func testCacheOnlyRemovesStaging() throws {
        let root = try temp()
        let cache = root.appending(path: "previews")
        let original = root.appending(path: "original")
        try FileManager.default.createDirectory(at: cache, withIntermediateDirectories: true)
        try Data([1,2,3]).write(to: original)
        try Data([1,2]).write(to: cache.appending(path: "input"))
        XCTAssertEqual(try PreviewCache.clear(cache), 2)
        XCTAssertEqual(try PreviewCache.clear(cache), 0)
        XCTAssertEqual(try Data(contentsOf: original), Data([1,2,3]))
    }

    func testIncompleteDraftKeepsLibraryAndCanBeReset() throws {
        XCTAssertEqual(pikaCoreVersion(), "1.0.0")
        let path = try temp().appending(path: "draft.sqlite").path
        let first = PikaStore(catalogPath: path)
        try XCTUnwrap(first.catalog).saveStudioDraft(draft: "{}")
        let restored = PikaStore(catalogPath: path)
        XCTAssertNotNil(restored.issue)
        XCTAssertEqual(restored.assets.map(\.id), first.assets.map(\.id))
        XCTAssertEqual(restored.output, StudioOutputSettings())
        restored.resetDraft()
        XCTAssertNil(PikaStore(catalogPath: path).issue)
    }

    @MainActor func testStudioDraftReopenAndReset() async throws {
        let path = try temp().appending(path: "draft.sqlite").path
        let store = PikaStore(catalogPath: path)
        let id = store.assets[0].id
        store.isCollageMode = true
        store.collageLayout = .freeform
        store.swapCells(0,1)
        store.rotateCell(id)
        store.layerEdits[1] = Layer(x: 0.3,y: 0.8,scale: 0.4,degrees: 12)
        store.output.format = .png
        store.output.p3 = true
        store.output.template = "{date}-{index}"
        try await Task.sleep(for: .milliseconds(600))
        let again = PikaStore(catalogPath: path)
        XCTAssertTrue(again.isCollageMode)
        XCTAssertEqual(again.layout, .freeform)
        XCTAssertEqual(again.collageAssets, store.collageAssets)
        XCTAssertEqual(again.layer(1).degrees, 12)
        XCTAssertEqual(again.output, store.output)
        again.output.edge = 4096
        again.resetDraft()
        again.flushDraft()
        XCTAssertNil(try again.catalog?.loadStudioDraft())
        XCTAssertFalse(PikaStore(catalogPath: path).isCollageMode)
    }

    func testStoredSelectionAndCollection() throws {
        let db = try temp().appending(path: "pika.db").path
        let store = PikaStore(catalogPath: db)
        let id = store.assets[0].id
        store.globalBorderSpec.type = .solid
        store.exportScope = .single
        store.updateBorderSpec(for: id) { $0.type = .poster }
        store.toggleCrop(for: id)
        store.rotateCW90(for: id)
        store.setRating(2, for: id)
        store.setFlag(.rejected, for: id)
        store.toggleQueue(for: id)
        store.selectedBatchIds = [id]
        store.createCollection("山")
        XCTAssertNil(store.issue)
        store.flushDraft()
        let again = PikaStore(catalogPath: db)
        XCTAssertEqual(again.globalBorderSpec.type, .solid)
        XCTAssertEqual(again.borderSpec(for: id).type, .poster)
        let album = try XCTUnwrap(again.collections.first)
        again.chooseCollection(album.id)
        XCTAssertEqual(again.filteredAssets, [store.assets[0]])
        XCTAssertEqual(again.assets[0].crop.h, 0.75)
        XCTAssertFalse(again.assets[0].queuedForExport)
        again.selectedBatchIds = [id]
        again.changeMembership(album.id, include: false)
        XCTAssertTrue(again.filteredAssets.isEmpty)
        XCTAssertEqual(again.assets.count, store.assets.count)
    }

    func testAdvancedFrameStyleAndChineseFont() throws {
        let db = try temp().appending(path: "pika.db").path
        let store = PikaStore(catalogPath: db)
        let photo = store.assets[0]
        var spec = BorderSpec.default
        spec.brand = "Nikon"
        spec.film120 = true
        spec.phone = true
        spec.recipe = .acros
        spec.zoom = 1.5
        spec.captionText = "中文摄影"
        store.globalBorderSpec = spec
        store.flushDraft()
        let saved = PikaStore(catalogPath: db).globalBorderSpec
        XCTAssertEqual(saved, spec)
        let style = try XCTUnwrap(photo.job(saved).style)
        XCTAssertTrue(FileManager.default.isReadableFile(atPath: try XCTUnwrap(style.fontPath)))
        XCTAssertEqual(style.brand, "Nikon")
        XCTAssertTrue(style.film120 && style.phone)
        XCTAssertEqual(style.recipe, "ACROS+R")
        XCTAssertEqual(style.parameters, FilmRecipe.acros.parameters)
        XCTAssertEqual(style.zoom, 1.5)
        XCTAssertEqual(try photo.job(.default).style?.brand, photo.exif.camera)
    }

    func testStudioLayersNamingAndPositions() throws {
        let store = PikaStore()
        let original = store.queuedAssets
        store.isCollageMode = true
        store.collageLayout = .freeform
        store.swapCells(0, 1)
        store.rotateCell(original[1].id)
        store.layerEdits[0] = Layer(x: 0.3, y: 0.2, scale: 0.4, degrees: 35)
        let board = store.work()[0]
        XCTAssertEqual(board.layers?.first, store.layerEdits[0])
        XCTAssertEqual(board.assets[0].id, original[1].id)
        XCTAssertEqual(board.assets[0].rotationDeg, (original[1].rotationDeg + 90) % 360)
        XCTAssertEqual(store.queuedAssets, original)
        store.isCollageMode = false
        var spec = BorderSpec.default
        spec.type = .journey
        spec.zoom = 2.3
        spec.panX = -1
        spec.panY = 0.5
        spec.captionLayout = 1
        spec.showWatermark = true
        spec.watermarkStyle = 1
        spec.outside = true
        spec.watermarkSlot = 4
        let style = try XCTUnwrap(original[0].job(spec).style)
        XCTAssertEqual(style.watermarkPosition, .borderBc)
        XCTAssertEqual(style.captionLayout, .split)
        XCTAssertEqual(style.watermarkStyle, .filmDate)
        XCTAssertEqual(style.panX, -1)
        XCTAssertEqual(style.panY, 0.5)
        store.globalBorderSpec = spec
        var job = store.work()[0]
        job.sequence = 7
        job.nameTemplate = "旅途-{index}"
        let url = try job.render(into: temp(), edge: 320, png: true, token: ExportToken())
        XCTAssertEqual(url.lastPathComponent, "旅途-007.png")
        XCTAssertNotNil(CGImageSourceCreateWithURL(url as CFURL,nil))
    }

    func testPreviewAndRender() throws {
        let store = PikaStore()
        let dir = try temp()
        for kind in BorderType.allCases {
            store.globalBorderSpec.type = kind
            store.globalBorderSpec.showWatermark = true
            let plan = store.renderBridge.computeRenderPlan(srcWidth: 960, srcHeight: 720, spec: store.globalBorderSpec, longEdge: 512)
            let file = try store.work()[0].render(into: dir, edge: 512, png: true, token: ExportToken())
            let source = try XCTUnwrap(CGImageSourceCreateWithURL(file as CFURL, nil))
            let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source,0,nil))
            XCTAssertEqual(image.width, plan.canvasWidth)
            XCTAssertEqual(image.height, plan.canvasHeight)
            XCTAssertEqual(max(image.width,image.height),512)
        }
    }

    func testCollageAndBatchRetry() throws {
        let dir = try temp()
        let store = PikaStore()
        store.isCollageMode = true
        for (layout, vertical) in [(CollageLayout.grid,false),(.strip,false),(.strip,true),(.auto,false),(.masonry,false),(.magazine,false),(.freeform,false),(.backdropStrip,false)] {
            store.collageLayout = layout
            store.vertical = vertical
            let file = try store.work()[0].render(into: dir, edge: 480, png: false, token: ExportToken())
            let src = try XCTUnwrap(CGImageSourceCreateWithURL(file as CFURL,nil))
            let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(src,0,nil))
            XCTAssertEqual(max(image.width,image.height),480)
            if layout == .strip { XCTAssertEqual(image.height > image.width, vertical) }
        }
        let frame = try BorderSpec.default.frame()
        var jobs = try store.queuedAssets.map { try $0.job(.default) }
        let original = jobs[1]
        jobs[1].source.path = dir.appending(path: "missing").path
        func run(_ previous: [ExportResult]?, _ token: ExportToken = ExportToken()) throws -> [ExportResult] {
            try exportBatch(jobs: jobs, directory: dir.path, global: frame,
                            output: .init(format: .jpg, jpegQuality: 90, longEdge: 320),
                            previous: previous, token: token)
        }
        let first = try run(nil)
        XCTAssertEqual(first.compactMap(\.outputPath).count, 2)
        jobs[1] = original
        let retry = try run(first)
        XCTAssertEqual(retry.map(\.id), [original.id])
        XCTAssertNotNil(retry.first?.outputPath)
        let cancelled = ExportToken()
        cancelled.cancel()
        XCTAssertTrue(try run(nil,cancelled).allSatisfy { $0.failure != nil })
    }
}

extension NativeTests {
    func testCleanTIFFAndPairing() throws {
        let store = PikaStore()
        let dir = try temp()
        XCTAssertThrowsError(try store.work()[0].render(into: dir, edge: 240, png: false, token: ExportToken(), tiff: true))
        store.globalBorderSpec.type = .none
        store.globalBorderSpec.showCaption = false
        let job = store.work()[0]
        let file = try job.render(into: dir, edge: 240, png: false, token: ExportToken(), tiff: true, adobe: true)
        let source = try XCTUnwrap(CGImageSourceCreateWithURL(file as CFURL, nil))
        let cg = try XCTUnwrap(CGImageSourceCreateImageAtIndex(source, 0, nil))
        XCTAssertEqual(cg.bitsPerComponent, 16)
        let photo = try job.render(into: dir, edge: 240, png: false, token: ExportToken(), preserveExif: false)
        let identifier = UUID().uuidString
        let still = dir.appending(path: "live.jpg")
        try LivePhotoExporter.makeStill(photo, output: still, identifier: identifier)
        let tagged = try XCTUnwrap(CGImageSourceCreateWithURL(still as CFURL,nil))
        let props = CGImageSourceCopyPropertiesAtIndex(tagged, 0, nil) as? [CFString:Any]
        let apple = props?[kCGImagePropertyMakerAppleDictionary] as? [String:Any]
        XCTAssertEqual(apple?["17"] as? String,identifier)
    }
}

import AVFoundation
extension NativeTests {
    func testPairedMovieMetadata() async throws {
        let dir = try temp()
        let file = dir.appending(path: "source.mov")
        let writer = try AVAssetWriter(outputURL: file, fileType: .mov)
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 160, AVVideoHeightKey: 120
        ])
        let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: nil)
        writer.add(input)
        XCTAssertTrue(writer.startWriting())
        writer.startSession(atSourceTime: .zero)
        var pixels: CVPixelBuffer?
        XCTAssertEqual(CVPixelBufferCreate(nil, 160, 120, kCVPixelFormatType_32BGRA, nil, &pixels), kCVReturnSuccess)
        let buffer = try XCTUnwrap(pixels)
        CVPixelBufferLockBaseAddress(buffer, [])
        memset(CVPixelBufferGetBaseAddress(buffer), 0, CVPixelBufferGetDataSize(buffer))
        CVPixelBufferUnlockBaseAddress(buffer, [])
        for index in 0...2 {
            let deadline = Date.now.addingTimeInterval(10)
            while !input.isReadyForMoreMediaData {
                guard writer.status == .writing, Date.now < deadline else {
                    XCTFail(writer.error?.localizedDescription ?? "等待视频写入超时")
                    writer.cancelWriting()
                    return
                }
                try await Task.sleep(for: .milliseconds(5))
            }
            XCTAssertTrue(adaptor.append(buffer, withPresentationTime: CMTime(value: Int64(index), timescale: 3)))
        }
        input.markAsFinished()
        await writer.finishWriting()
        XCTAssertEqual(writer.status, .completed)
        let id = UUID().uuidString
        let movie = dir.appending(path: "paired.mov")
        try await LivePhotoExporter.makeMovie(file, output: movie, identifier: id)
        let asset = AVURLAsset(url: movie)
        let metadata = try await asset.load(.metadata)
        let value = try await metadata.first { $0.identifier == .quickTimeMetadataContentIdentifier }?.load(.stringValue)
        XCTAssertEqual(value, id)
        let tracks = try await asset.loadTracks(withMediaType: .metadata)
        XCTAssertEqual(tracks.count, 1)
    }
}

extension NativeTests {
    func testImportAndExifPrivacy() throws {
        let dir = try temp()
        let src = try XCTUnwrap(PikaStore().assets.first?.fileURL)
        let image = try XCTUnwrap(CGImageSourceCreateWithURL(src as CFURL,nil))
        let url = dir.appending(path: "source.jpg")
        let destination = try XCTUnwrap(CGImageDestinationCreateWithURL(url as CFURL, "public.jpeg" as CFString, 1, nil))
        let exif = [kCGImagePropertyExifDateTimeOriginal:"2021:10:25 11:17:04"]
        let tiff = [kCGImagePropertyTIFFMake: "SONY", kCGImagePropertyTIFFModel: "ILCE-7"]
        CGImageDestinationAddImageFromSource(destination, image, 0, [
            kCGImagePropertyExifDictionary: exif, kCGImagePropertyTIFFDictionary: tiff
        ] as CFDictionary)
        XCTAssertTrue(CGImageDestinationFinalize(destination))
        let asset = try PhotoAsset.imported(Data(contentsOf: url))
        defer { if let file = asset.fileURL { try? FileManager.default.removeItem(at: file) } }
        XCTAssertEqual(try asset.job(.default).style?.brand, "SONY")
        let task = StudioTask(assets: [asset], border: .default, layout: nil)
        for keep in [true, false] {
            let output = try task.render(into: dir, edge: 240, png: false, token: ExportToken(), preserveExif: keep)
            let source = try XCTUnwrap(CGImageSourceCreateWithURL(output as CFURL,nil))
            let attrs = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString:Any]
            let result = attrs?[kCGImagePropertyExifDictionary] as? [CFString:Any]
            XCTAssertEqual(result?[kCGImagePropertyExifDateTimeOriginal] as? String,keep ? "2021:10:25 11:17:04" : nil)
        }
    }
}

extension NativeTests {
    func testDeviceSelectionDraftAndLegacyBody() throws {
        var spec = BorderSpec.default
        spec.type = .cameraFlip
        spec.phone = true
        spec.bodyFile = UUID().uuidString + ".png"
        let legacy = try JSONDecoder().decode(BorderSpec.self, from: JSONEncoder().encode(spec))
        XCTAssertEqual(legacy.deviceSelection.cameraId, "pikafolio-phone")
        let store = PikaStore(catalogPath: try temp().appending(path: "gallery.sqlite").path)
        let photo = try XCTUnwrap(store.assets.first)
        let job = try photo.job(legacy)
        XCTAssertNil(job.style?.device)
        XCTAssertEqual(job.style?.cameraModel, photo.exif.camera)
        XCTAssertNotNil(job.style?.bodyPng)
        spec.bodyFile = nil
        spec.cameraID = "fujifilm-x100vi"
        spec.finish = "black"
        spec.viewMode = "top-flip"
        let restored = try JSONDecoder().decode(BorderSpec.self, from: JSONEncoder().encode(spec))
        let devices = try DeviceStoreHandle(path: try temp().appending(path: "devices.sqlite").path)
        let entry = try devices.resolveDevice(selection: restored.deviceSelection, model: photo.exif.camera)
        XCTAssertEqual(entry.asset, "fujifilm-x100vi-black.png")
        XCTAssertEqual(entry.status, .missing)
        let plan = try devices.computeDevicePlan(srcW: 900, srcH: 580, spec: restored.frame(),
            targetLongEdge: 0, selection: restored.deviceSelection, model: photo.exif.camera)
        XCTAssertEqual(plan.photo.w, 478)
        XCTAssertEqual(plan.photo.h, 312)
    }

    func testUsageHandleDefaultOffDoesNotPersistOrUpload() throws {
        let device = try XCTUnwrap(PikaStore.anonymousDeviceModel())
        let osVersion = try XCTUnwrap(PikaStore.anonymousOSVersion())
        XCTAssertFalse(device.isEmpty)
        XCTAssertLessThanOrEqual(device.count, 64)
        XCTAssertFalse(osVersion.isEmpty)
        XCTAssertLessThanOrEqual(osVersion.count, 32)
        let file = try temp().appending(path: "usage.json")
        let handle = try UsageHandle(
            storagePath: file.path,
            platform: .ios,
            device: device,
            osVersion: osVersion
        )
        let store = PikaStore(usage: handle)
        XCTAssertEqual(store.usageStatus?.available, true)
        XCTAssertEqual(store.usageStatus?.basic, false)
        XCTAssertEqual(store.usageStatus?.features, false)
        XCTAssertEqual(store.usageStatus?.canDelete, false)
        XCTAssertEqual(store.usageStatus?.pending, false)
        store.markUsageReady()
        store.markUsageActive()
        store.markUsageFeature(.view)
        store.setRating(3, for: store.assets[0].id)
        store.setCrop(.square, for: store.assets[0].id)
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
    }
}
