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
