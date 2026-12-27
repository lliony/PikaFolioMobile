import Foundation
import ImageIO
import UniformTypeIdentifiers

extension PhotoAsset {
    /// 只写入用户所选照片的私有副本。利用缩略图转换统一 HEIC / JPEG 的方向。
    public static func imported(_ data: Data) throws -> Self {
        let options: [CFString:Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 4096
        ]
        guard let src = CGImageSourceCreateWithData(data as CFData, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(src, 0, options as CFDictionary) else {
            throw StudioIssue.missing
        }
        let attrs = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString:Any]
        let exif = attrs?[kCGImagePropertyExifDictionary] as? [CFString:Any]
        let tiff = attrs?[kCGImagePropertyTIFFDictionary] as? [CFString:Any]
        let iso = (exif?[kCGImagePropertyExifISOSpeedRatings] as? [Int])?.first
        let time = exif?[kCGImagePropertyExifExposureTime] as? Double
        let lens = exif?[kCGImagePropertyExifLensModel] as? String
        let summary = ExifSummary(
            make: tiff?[kCGImagePropertyTIFFMake] as? String,
            camera: tiff?[kCGImagePropertyTIFFModel] as? String ?? "PikaFolio",
            lens: lens ?? "",
            focalLength: (exif?[kCGImagePropertyExifFocalLength] as? NSNumber).map { "\($0)mm" } ?? "",
            aperture: (exif?[kCGImagePropertyExifFNumber] as? NSNumber).map { "f/\($0)" } ?? "",
            shutter: time.map { $0 > 0 && $0 < 1 ? String(format: "1/%.0fs",1/$0) : "\($0)s" } ?? "",
            iso: iso.map { "ISO \($0)" } ?? "", colorSpace: "sRGB")
        let id = UUID().uuidString
        let dir = URL.applicationSupportDirectory.appending(path: "PikaPhotos")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let name = id + ".png"
        let file = dir.appending(path: name)
        guard let dest = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil),
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
                                      bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { throw StudioIssue.missing }
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        guard let normalized = context.makeImage() else { throw StudioIssue.missing }
        var metadata: [CFString:Any] = [kCGImagePropertyOrientation: 1]
        for key in [kCGImagePropertyExifDictionary, kCGImagePropertyGPSDictionary, kCGImagePropertyTIFFDictionary] {
            metadata[key] = attrs?[key]
        }
        var tiffInfo = tiff ?? [:]
        tiffInfo[kCGImagePropertyTIFFOrientation] = 1
        metadata[kCGImagePropertyTIFFDictionary] = tiffInfo
        CGImageDestinationAddImage(dest, normalized, metadata as CFDictionary)
        guard CGImageDestinationFinalize(dest) else {
            try? FileManager.default.removeItem(at: file)
            throw StudioIssue.render("导入失败，请检查剩余空间")
        }
        return PhotoAsset(id: id, localIdentifier: name, title: summary.camera, filename: name,
                          dateDay: Date.now.formatted(.dateTime.day()), dateGroupLabel: "已导入", formatBadge: "PNG",
                          width: image.width, height: image.height, rotationDeg: 0, exifOriented: true, crop: .full,
                          rating: 0, flag: .none, queuedForExport: false, availability: .ready, exif: summary,
                          previewHexTop: 0x3D2E2A, previewHexBottom: 0x171312)
    }
}
