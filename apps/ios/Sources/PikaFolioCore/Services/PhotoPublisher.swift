import Foundation
import Photos
import PikaNative

extension StudioTask {
    /// 只发布成功合成的新副本，由输出面板在分享结束后回收目录。
    public func publish(into dir: URL, edge: UInt32, png: Bool, token: ExportToken, displayP3: Bool = false, preserveExif: Bool = true, liveVideo: URL? = nil) async throws -> URL {
        let url = try render(into: dir, edge: edge, png: png, token: token, displayP3: displayP3, preserveExif: preserveExif)
        try Task.checkCancellation()
        if let liveVideo { try await LivePhotoExporter.publish(jpeg: url, video: liveVideo); return url }
        try await PHPhotoLibrary.shared().performChanges {
            PHAssetCreationRequest.forAsset().addResource(with: .photo, fileURL: url, options: nil)
        }
        return url
    }
}
