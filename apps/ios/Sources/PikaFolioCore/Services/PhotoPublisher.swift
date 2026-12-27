import Foundation
import Photos
import PikaNative

extension StudioTask {
    /// 只发布成功合成的新副本，系统读完文件后再回收临时目录。
    public func publish(edge: UInt32, png: Bool, token: ExportToken, displayP3: Bool = false, preserveExif: Bool = true, liveVideo: URL? = nil) async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let url = try render(into: dir, edge: edge, png: png, token: token, displayP3: displayP3, preserveExif: preserveExif)
        try Task.checkCancellation()
        if let liveVideo { return try await LivePhotoExporter.publish(jpeg: url, video: liveVideo) }
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetCreationRequest.forAsset().addResource(with: .photo, fileURL: url, options: nil)
        }
    }
}
