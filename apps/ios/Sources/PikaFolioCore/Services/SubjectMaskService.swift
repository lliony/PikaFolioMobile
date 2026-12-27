import Foundation
import Vision
import CoreImage
import PikaNative

public enum SubjectMaskService {
    // 在编辑后的照片坐标系提取主体，避免方向和裁切导致蒙版错位。
    static func generate(_ job: FrameJob, in directory: URL, token: ExportToken) throws -> String? {
        #if targetEnvironment(simulator)
        return nil
        #else
        let work = directory.appending(path: UUID().uuidString)
        var clean = job
        clean.frame = FrameSpec(kind: .none, widthPercent: 0, rgba: 0xffffffff, bottomRatio: 1, captionEnabled: false)
        clean.style = nil
        clean.watermark = ""
        let rows = try exportBatch(jobs: [clean], directory: work.path, global: clean.frame!,
                                   output: .init(format: .png, jpegQuality: 90, longEdge: 2048, preserveExif: false),
                                   previous: nil, token: token)
        guard let path = rows.first?.outputPath else { return nil }
        let handler = VNImageRequestHandler(url: URL(fileURLWithPath: path))
        let request = VNGenerateForegroundInstanceMaskRequest()
        try handler.perform([request])
        guard let subjects = request.results?.first, !subjects.allInstances.isEmpty else { return nil }
        let buffer = try subjects.generateScaledMaskForImage(forInstances: subjects.allInstances, from: handler)
        let file = work.appending(path: "subject.png")
        let image = CIImage(cvPixelBuffer: buffer).applyingFilter("CIMaskToAlpha")
        try CIContext().writePNGRepresentation(of: image, to: file, format: .RGBA8,
                                              colorSpace: CGColorSpaceCreateDeviceRGB())
        try validateWatermark(path: file.path)
        return file.path
        #endif
    }
}
