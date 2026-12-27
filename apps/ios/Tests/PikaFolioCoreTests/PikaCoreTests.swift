import XCTest
@testable import PikaFolioCore

final class PikaCoreTests: XCTestCase {
    func testRotateCropCW90RoundTrip() {
        let rect = NormalizedRect(x: 0.1, y: 0.2, w: 0.5, h: 0.3)
        let r1 = rect.rotatedCW90()
        XCTAssertEqual(r1.x, 0.5, accuracy: 1e-9)
        XCTAssertEqual(r1.y, 0.1, accuracy: 1e-9)
        XCTAssertEqual(r1.w, 0.3, accuracy: 1e-9)
        XCTAssertEqual(r1.h, 0.5, accuracy: 1e-9)

        let r4 = r1.rotatedCW90().rotatedCW90().rotatedCW90()
        XCTAssertEqual(r4.x, rect.x, accuracy: 1e-9)
        XCTAssertEqual(r4.y, rect.y, accuracy: 1e-9)
        XCTAssertEqual(r4.w, rect.w, accuracy: 1e-9)
        XCTAssertEqual(r4.h, rect.h, accuracy: 1e-9)
    }

    func testBorderCatalogCounts() {
        XCTAssertEqual(BorderType.allCases.count, 14)
        XCTAssertEqual(BorderType.featuredSix.count, 6)
        XCTAssertEqual(CollageLayout.allCases.count, 7)
    }

    func testFallbackRenderPlanBrandBottomGreaterThanSide() {
        let bridge = FallbackRenderBridge()
        let plan = bridge.computeRenderPlan(srcWidth: 6000, srcHeight: 4000, spec: .default, longEdge: 2000)
        XCTAssertEqual(plan.photoWidth, 2000)
        XCTAssertGreaterThan(plan.canvasWidth, plan.photoWidth)
        XCTAssertGreaterThan(plan.canvasHeight - plan.photoHeight - plan.photoY, plan.photoX)
    }

    func testStoreSingleOverrideIsolatedFromGlobal() {
        let store = PikaStore()
        let id = store.assets[0].id
        store.exportScope = .single
        store.updateBorderSpec(for: id) { $0.type = .polaroid }
        XCTAssertEqual(store.borderSpec(for: id).type, .polaroid)
        XCTAssertEqual(store.globalBorderSpec.type, .brand)
    }
}
