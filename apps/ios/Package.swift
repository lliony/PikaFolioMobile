// swift-tools-version: 5.9
import PackageDescription
import Foundation

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../target").standardizedFileURL.path

let package = Package(
    name: "PikaFolioMobile",
    platforms: [
        .iOS(.v17),
        .macOS(.v14)
    ],
    products: [
        .library(name: "PikaFolioCore", targets: ["PikaFolioCore"]),
        .library(name: "PikaNative", targets: ["PikaNative"]),
        .library(name: "PikaFolioUI", targets: ["PikaFolioApp"])
    ],
    targets: [
        .systemLibrary(name: "pika_coreFFI", path: "Generated/pika_coreFFI"),
        .target(name: "PikaNative", dependencies: ["pika_coreFFI"], path: "Generated/PikaNative", linkerSettings: [
            .unsafeFlags(["-Xlinker", "\(root)/debug/libpika_core.a"], .when(platforms: [.macOS]))
        ]),
        .target(
            name: "PikaFolioCore",
            dependencies: ["PikaNative"],
            path: "Sources/PikaFolioCore", resources: [.process("Samples")]
        ),
        .target(
            name: "PikaFolioApp",
            dependencies: ["PikaFolioCore", "PikaNative"],
            path: "Sources/PikaFolioApp"
        ),
        .testTarget(
            name: "PikaFolioCoreTests",
            dependencies: ["PikaFolioCore", "PikaNative"],
            path: "Tests/PikaFolioCoreTests"
        )
    ]
)
