import AVFoundation
import Foundation
import ImageIO
import Photos
import PikaNative
import UniformTypeIdentifiers

public enum LivePhotoExporter {
    public static func publish(jpeg: URL, video: URL) async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let still = dir.appending(path: "photo.jpg")
        let movie = dir.appending(path: "paired.mov")
        let identifier = UUID().uuidString
        try makeStill(jpeg, output: still, identifier: identifier)
        try await makeMovie(video, output: movie, identifier: identifier)
        try Task.checkCancellation()
        try await PHPhotoLibrary.shared().performChanges {
            let request = PHAssetCreationRequest.forAsset()
            request.addResource(with: .photo, fileURL: still, options: nil)
            request.addResource(with: .pairedVideo, fileURL: movie, options: nil)
        }
    }

    static func makeStill(_ jpeg: URL, output: URL, identifier: String) throws {
        let tagged = output.deletingLastPathComponent().appending(path: UUID().uuidString + ".jpg")
        defer { try? FileManager.default.removeItem(at: tagged) }
        try tagLivePhotoStill(jpegPath: jpeg.path, outputPath: tagged.path, assetIdentifier: identifier)
        guard let src = CGImageSourceCreateWithURL(tagged as CFURL, nil),
              let dst = CGImageDestinationCreateWithURL(output as CFURL, UTType.jpeg.identifier as CFString, 1, nil)
        else { throw StudioIssue.missing }
        CGImageDestinationAddImageFromSource(dst, src, 0, [kCGImagePropertyMakerAppleDictionary: ["17": identifier]] as CFDictionary)
        guard CGImageDestinationFinalize(dst) else { throw StudioIssue.render("无法写入实况照片标识") }
    }

    // 无重编码封装视频与音轨，并写入静帧所在时刻的专用元数据轨道。
    static func makeMovie(_ video: URL, output: URL, identifier: String) async throws {
        let source = AVURLAsset(url: video)
        let tracks = try await source.loadTracks(withMediaType: .video)
        guard let first = tracks.first else { throw StudioIssue.missing }
        let reader = try AVAssetReader(asset: source)
        let writer = try AVAssetWriter(outputURL: output, fileType: .mov)
        let id = AVMutableMetadataItem()
        id.identifier = .quickTimeMetadataContentIdentifier
        id.value = identifier as NSString
        id.dataType = kCMMetadataBaseDataType_UTF8 as String
        writer.metadata = [id]
        var channels: [(AVAssetReaderTrackOutput, AVAssetWriterInput)] = []
        let sound = try await source.loadTracks(withMediaType: .audio)
        for track in [first] + sound.prefix(1) {
            let read = AVAssetReaderTrackOutput(track: track, outputSettings: nil)
            let hint = try await track.load(.formatDescriptions).first
            let write = AVAssetWriterInput(mediaType: track.mediaType, outputSettings: nil, sourceFormatHint: hint)
            if track.mediaType == .video { write.transform = try await track.load(.preferredTransform) }
            guard reader.canAdd(read), writer.canAdd(write) else { throw StudioIssue.render("视频编码不兼容") }
            reader.add(read)
            writer.add(write)
            channels.append((read, write))
        }
        let key = "com.apple.quicktime.still-image-time"
        let spec = [kCMMetadataFormatDescriptionMetadataSpecificationKey_Identifier as String: "mdta/" + key,
                    kCMMetadataFormatDescriptionMetadataSpecificationKey_DataType as String: kCMMetadataBaseDataType_SInt8 as String]
        var desc: CMFormatDescription?
        guard CMMetadataFormatDescriptionCreateWithMetadataSpecifications(allocator: kCFAllocatorDefault,
                metadataType: kCMMetadataFormatType_Boxed, metadataSpecifications: [spec] as CFArray,
                formatDescriptionOut: &desc) == noErr else { throw StudioIssue.missing }
        let input = AVAssetWriterInput(mediaType: .metadata, outputSettings: nil, sourceFormatHint: desc)
        let adaptor = AVAssetWriterInputMetadataAdaptor(assetWriterInput: input)
        guard writer.canAdd(input) else { throw StudioIssue.missing }
        writer.add(input)
        let duration = try await source.load(.duration)
        guard duration.isNumeric, duration.seconds > 0, writer.startWriting(), reader.startReading() else { throw StudioIssue.missing }
        writer.startSession(atSourceTime: .zero)
        let marker = AVMutableMetadataItem()
        marker.keySpace = .quickTimeMetadata
        marker.key = key as NSString
        marker.value = NSNumber(value: Int8(0))
        marker.dataType = kCMMetadataBaseDataType_SInt8 as String
        let time = CMTimeRange(start: CMTimeMultiplyByFloat64(duration, multiplier: 0.5), duration: CMTime(value: 1, timescale: 600))
        guard adaptor.append(AVTimedMetadataGroup(items: [marker], timeRange: time)) else { throw StudioIssue.missing }
        input.markAsFinished()
        while !channels.isEmpty {
            try Task.checkCancellation()
            guard writer.status == .writing, reader.status != .failed else { throw writer.error ?? reader.error ?? StudioIssue.missing }
            var progressed = false
            for i in channels.indices.reversed() where channels[i].1.isReadyForMoreMediaData {
                let (read, write) = channels[i]
                if let sample = read.copyNextSampleBuffer() {
                    guard write.append(sample) else { throw writer.error ?? StudioIssue.missing }
                } else {
                    write.markAsFinished()
                    channels.remove(at: i)
                }
                progressed = true
            }
            if !progressed { try await Task.sleep(for: .milliseconds(5)) }
        }
        guard reader.status == .completed else { throw reader.error ?? StudioIssue.missing }
        await writer.finishWriting()
        guard writer.status == .completed else { throw writer.error ?? StudioIssue.missing }
    }
}
