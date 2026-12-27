import SwiftUI
import PikaFolioCore

public struct PikaScaleButtonStyle: ButtonStyle {
    public init() {}

    public func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.93 : 1.0)
            .animation(.spring(response: 0.24, dampingFraction: 0.72), value: configuration.isPressed)
    }
}

public struct PikaCeramicPill<Content: View>: View {
    let palette: PikaPalette
    let isActive: Bool
    let content: Content

    public init(palette: PikaPalette, isActive: Bool = false, @ViewBuilder content: () -> Content) {
        self.palette = palette
        self.isActive = isActive
        self.content = content()
    }

    public var body: some View {
        content
            .padding(.horizontal, 12)
            .frame(height: 30)
            .background(
                Capsule()
                    .fill(isActive ? palette.accentSoft : palette.surface)
                    .overlay(
                        Capsule()
                            .strokeBorder(isActive ? palette.accentBorder : palette.hairline, lineWidth: 1)
                    )
                    .shadow(color: Color.black.opacity(palette.mode == .dark ? 0.28 : 0.06), radius: 5, y: 2)
            )
    }
}

public struct PikaPrimaryPillButton: View {
    let title: String
    let systemImage: String?
    let palette: PikaPalette
    let action: () -> Void

    public init(title: String, systemImage: String? = nil, palette: PikaPalette, action: @escaping () -> Void) {
        self.title = title
        self.systemImage = systemImage
        self.palette = palette
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            HStack(spacing: 5) {
                if let systemImage {
                    Image(systemName: systemImage)
                        .font(.system(size: 12, weight: .semibold))
                }
                Text(title)
                    .font(.system(size: 12.5, weight: .bold))
            }
            .foregroundStyle(palette.accentText)
            .padding(.horizontal, 14)
            .frame(height: 33)
            .background(
                Capsule()
                    .fill(palette.accent)
                    .overlay(
                        Capsule()
                            .strokeBorder(Color.white.opacity(0.32), lineWidth: 0.8)
                    )
                    .shadow(color: palette.accent.opacity(0.28), radius: 10, y: 4)
            )
        }
        .buttonStyle(PikaScaleButtonStyle())
    }
}

public struct PikaRGBHistogramView: View {
    let asset: PhotoAsset
    @State private var bins: [[Int]] = []

    public var body: some View {
        Canvas { context, size in
            let peak = CGFloat(max(1, bins.compactMap { $0.max() }.max() ?? 1))
            for (index, channel) in bins.enumerated() {
                var path = Path()
                path.move(to: CGPoint(x: 0, y: size.height))
                for (i, count) in channel.enumerated() {
                    path.addLine(to: CGPoint(x: CGFloat(i)*size.width/63,
                                             y: size.height * (1 - CGFloat(count)/peak)))
                }
                path.addLine(to: CGPoint(x: size.width, y: size.height))
                path.closeSubpath()
                context.fill(path, with: .color([Color.red, .green, .blue][index].opacity(0.56)))
            }
        }
        .background(Color.black.opacity(0.65))
        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        .task(id: asset.id) {
            guard let url = asset.fileURL else { return }
            let result = await Task.detached { () -> [[Int]] in
                guard let src = CGImageSourceCreateWithURL(url as CFURL, nil),
                      let image = CGImageSourceCreateThumbnailAtIndex(src, 0, [
                        kCGImageSourceCreateThumbnailFromImageAlways:true,
                        kCGImageSourceThumbnailMaxPixelSize:128
                      ] as CFDictionary),
                      let ctx = CGContext(data: nil, width: 96, height: 96, bitsPerComponent: 8, bytesPerRow: 384,
                                          space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
                      let data = ctx.data?.assumingMemoryBound(to: UInt8.self) else { return [] }
                ctx.draw(image, in: CGRect(x: 0, y: 0, width: 96, height: 96))
                var result = Array(repeating: Array(repeating: 0, count: 64), count: 3)
                for pixel in 0..<(96*96) {
                    for channel in 0..<3 { result[channel][Int(data[4*pixel+channel])/4] += 1 }
                }
                return result
            }.value
            if !Task.isCancelled { bins = result }
        }
    }
}

public struct PhotoArtPlaceholder: View {
    @State private var image: CGImage?
    let asset: PhotoAsset

    public init(asset: PhotoAsset) {
        self.asset = asset
    }

    public var body: some View {
        GeometryReader { geo in
            if let image {
                Image(decorative: image, scale: 1).resizable().scaledToFill()
                    .frame(width: geo.size.width, height: geo.size.height).clipped()
            } else {
                LinearGradient(colors: [Color(hex: asset.previewHexTop), Color(hex: asset.previewHexBottom)],
                               startPoint: .topLeading, endPoint: .bottomTrailing)
            }
        }
        .task(id: asset.id) {
            guard let url = asset.fileURL else { return }
            let loaded = await Task.detached {
                guard let src = CGImageSourceCreateWithURL(url as CFURL,nil) else { return nil as CGImage? }
                return CGImageSourceCreateThumbnailAtIndex(src,0,[
                    kCGImageSourceCreateThumbnailFromImageAlways: true,
                    kCGImageSourceThumbnailMaxPixelSize: 1600
                ] as CFDictionary)
            }.value
            if !Task.isCancelled { image = loaded }
        }
    }
}
