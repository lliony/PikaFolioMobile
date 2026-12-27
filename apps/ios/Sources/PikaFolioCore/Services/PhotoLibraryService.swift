import Foundation
#if canImport(Photos)
import Photos
#endif

public enum PhotoAuthorizationState: String, Sendable {
    case notDetermined
    case authorized
    case limited
    case denied
}

/// PhotoKit 系统相册抽象层：显式区分完整授权、有限授权与拒绝态，绝不因撤权清空本地 SQLite 编辑
public protocol PhotoLibraryServicing: Sendable {
    func currentAuthorization() -> PhotoAuthorizationState
    func requestAuthorization() async -> PhotoAuthorizationState
}

public struct SystemPhotoLibraryService: PhotoLibraryServicing {
    public init() {}

    public func currentAuthorization() -> PhotoAuthorizationState {
        #if canImport(Photos)
        return mapStatus(PHPhotoLibrary.authorizationStatus(for: .readWrite))
        #else
        return .authorized
        #endif
    }

    public func requestAuthorization() async -> PhotoAuthorizationState {
        #if canImport(Photos)
        let status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        return mapStatus(status)
        #else
        return .authorized
        #endif
    }

    #if canImport(Photos)
    private func mapStatus(_ status: PHAuthorizationStatus) -> PhotoAuthorizationState {
        switch status {
        case .authorized: return .authorized
        case .limited: return .limited
        case .notDetermined: return .notDetermined
        case .denied, .restricted: return .denied
        @unknown default: return .denied
        }
    }
    #endif
}

import PikaNative
import ImageIO
#if os(iOS)
import UIKit
#endif

extension SystemPhotoLibraryService {
    static func photos(_ db: CatalogHandle) throws -> [(PhotoAsset,String)] {
        let options = PHFetchOptions()
        options.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        let results = PHAsset.fetchAssets(with: options)
        var rows: [(PhotoAsset,String)] = []
        for index in 0..<results.count {
            try Task.checkCancellation()
            try autoreleasepool {
                let asset = results.object(at: index)
                guard asset.mediaType == .image || asset.mediaType == .video, asset.pixelWidth > 0, asset.pixelHeight > 0 else { return }
                let date = asset.creationDate ?? Date(timeIntervalSince1970: 0)
                let name = PHAssetResource.assetResources(for: asset).first { $0.type == .photo || $0.type == .video }?.originalFilename ?? "照片"
                let key = asset.localIdentifier
                let timestamp = Int64(date.timeIntervalSince1970)
                var photo = PhotoAsset(id: "photos:" + key, localIdentifier: nil, takenAt: timestamp, systemID: key,
                    title: name, filename: name, dateDay: date.formatted(.dateTime.day()),
                    dateGroupLabel: date.formatted(.dateTime.year().month()), formatBadge: (name as NSString).pathExtension.uppercased(),
                    width: asset.pixelWidth, height: asset.pixelHeight, rotationDeg: 0, exifOriented: true, crop: .full,
                    rating: 0, flag: .none, queuedForExport: false, availability: .ready,
                    exif: ExifSummary(camera: "", lens: "", focalLength: "", aperture: "", shutter: "", iso: ""),
                    previewHexTop: 0x363534, previewHexBottom: 0x222120)
                let row = try db.upsert(sourceId: key, filename: name, takenAt: timestamp, initial: photo.nativeEdits)
                photo.restore(row.edits)
                photo.filename = row.filename
                photo.video = asset.mediaType == .video
                photo.live = asset.mediaSubtypes.contains(.photoLive)
                if photo.live == true { photo.formatBadge = "LIVE" }
                photo.dhash = row.dhash
                if photo.video != true {
                    let request = PHImageRequestOptions()
                    request.isSynchronous = true
                    request.isNetworkAccessAllowed = false
                    PHImageManager.default().requestImageDataAndOrientation(for: asset, options: request) { data,_,_,_ in
                        guard let data, let src = CGImageSourceCreateWithData(data as CFData,nil),
                              let info = CGImageSourceCopyPropertiesAtIndex(src,0,nil) as? [CFString:Any] else { return }
                        let tiff = info[kCGImagePropertyTIFFDictionary] as? [CFString:Any]
                        let exif = info[kCGImagePropertyExifDictionary] as? [CFString:Any]
                        photo.exif = ExifSummary(make: tiff?[kCGImagePropertyTIFFMake] as? String,
                            camera: tiff?[kCGImagePropertyTIFFModel] as? String ?? "",
                            lens: exif?[kCGImagePropertyExifLensModel] as? String ?? "",
                            focalLength: "", aperture: "", shutter: "", iso: "")
                    }
                    if photo.dhash == nil { photo.dhash = photo.thumbnailHash() }
                }
                try db.setMetadata(id: row.id, camera: photo.exif.camera, lens: photo.exif.lens, kind: photo.kind, dhash: photo.dhash)
                rows.append((photo,row.id))
            }
        }
        return rows
    }
}

extension PhotoAsset {
    private var systemAsset: PHAsset? {
        guard let systemID else { return nil }
        return PHAsset.fetchAssets(withLocalIdentifiers: [systemID], options: nil).firstObject
    }

    // 仅在后台渲染或用户主动发送时请求完整数据，不把授权资产写进永久导入目录。
    public func originalData() throws -> Data {
        guard let asset = systemAsset else { throw StudioIssue.missing }
        let options = PHImageRequestOptions()
        options.isSynchronous = true
        options.isNetworkAccessAllowed = true
        options.version = .original
        var result: Data?
        PHImageManager.default().requestImageDataAndOrientation(for: asset, options: options) { data,_,_,_ in
            result = data
        }
        guard let result else { throw StudioIssue.render("无法读取原图，请检查相册授权或 iCloud 网络连接") }
        return result
    }

    public func thumbnail(edge: Int) -> CGImage? {
        #if os(iOS)
        if let asset = systemAsset {
            let options = PHImageRequestOptions()
            options.isSynchronous = true
            options.deliveryMode = .highQualityFormat
            options.isNetworkAccessAllowed = edge > 96
            var result: CGImage?
            PHImageManager.default().requestImage(for: asset, targetSize: CGSize(width: edge,height: edge),
                contentMode: .aspectFit, options: options) { image,_ in
                    guard let image else { return }
                    if image.imageOrientation == .up, let cgImage = image.cgImage {
                        result = cgImage
                    } else {
                        result = UIGraphicsImageRenderer(size: image.size, format: image.imageRendererFormat)
                            .image { _ in image.draw(at: .zero) }.cgImage
                    }
                }
            return result
        }
        #endif
        guard let url = fileURL, let src = CGImageSourceCreateWithURL(url as CFURL,nil) else { return nil }
        return CGImageSourceCreateThumbnailAtIndex(src,0,[
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: edge
        ] as CFDictionary)
    }
}

extension PhotoAsset {
    public var kind: String {
        if video == true { return "video" }
        if live == true || formatBadge == "LIVE" { return "live" }
        if formatBadge.contains("RAW") { return "raw" }
        return mediaKind(filename: filename)
    }

    func thumbnailHash() -> Int64? {
        guard let image = thumbnail(edge: 96) else { return nil }
        let data = NSMutableData()
        guard let dest = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(dest, image, nil)
        guard CGImageDestinationFinalize(dest) else { return nil }
        return try? computeDhash(thumbnail: data as Data)
    }

    public func copyVideo(to url: URL) async throws {
        guard let asset = systemAsset,
              let resource = PHAssetResource.assetResources(for: asset).first(where: {
                  $0.type == .pairedVideo || $0.type == .video || $0.type == .fullSizePairedVideo
              }) else { throw StudioIssue.missing }
        let options = PHAssetResourceRequestOptions()
        options.isNetworkAccessAllowed = true
        try await PHAssetResourceManager.default().writeData(for: resource, toFile: url, options: options)
    }
}
