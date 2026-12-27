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
