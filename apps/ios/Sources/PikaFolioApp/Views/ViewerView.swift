import SwiftUI
import AVKit
import PikaFolioCore

public struct ViewerView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Bindable var store: PikaStore
    @State private var currentId: String
    @State private var isZoomed = false
    @State private var showAB = false
    @State private var showExif = true
    @State private var immersive = false
    @GestureState private var original = false
    @State private var quick = false
    @State private var playing = false
    let onClose: () -> Void

    public init(store: PikaStore, initialAssetId: String, onClose: @escaping () -> Void) {
        self.store = store
        self._currentId = State(initialValue: initialAssetId)
        self.onClose = onClose
    }

    private var currentAsset: PhotoAsset {
        store.assets.first(where: { $0.id == currentId }) ?? store.assets[0]
    }

    public var body: some View {
        let asset = currentAsset
        let accent = Color(hex: 0xDDBD8B)

        VStack(spacing: 8) {
            if !immersive {
            HStack {
                Button(action: onClose) {
                    HStack(spacing: 4) {
                        Image(systemName: "chevron.left")
                        Text("画册")
                    }
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(.white.opacity(0.9))
                    .padding(.horizontal, 12)
                    .frame(height: 30)
                    .background(Capsule().fill(Color.white.opacity(0.10)))
                }
                .buttonStyle(PikaScaleButtonStyle())

                Spacer()

                VStack(spacing: 1) {
                    Text(asset.title).lineLimit(1)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.white)
                    Text("\(asset.filename) · \(asset.formatBadge)").lineLimit(1)
                        .font(.system(size: 10, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.62))
                }

                Spacer()

                Button {
                    store.sendIDs.insert(asset.id)
                    quick = true
                } label: { Image(systemName: "arrow.left.arrow.right.circle").frame(width: 32,height: 40).foregroundStyle(accent) }
                .accessibilityLabel("快传")
                if asset.video != true {
                Button {
                    store.toggleQueue(for: asset.id)
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: asset.queuedForExport ? "checkmark" : "plus")
                        Text(asset.queuedForExport ? "待导出" : "入队")
                    }
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(asset.queuedForExport ? Color(hex: 0x141516) : .white)
                    .padding(.horizontal, 12)
                    .frame(height: 30)
                    .background(Capsule().fill(asset.queuedForExport ? accent : Color.white.opacity(0.12)))
                }
                .buttonStyle(PikaScaleButtonStyle())
                }
            }
            .padding(.horizontal, 12)
            }
            // Main Darkroom Photo Stage
            ZStack {
                if playing || asset.video == true {
                    MovieStage(asset: asset).id(asset.id)
                } else if original && !isZoomed {
                    PhotoArtPlaceholder(asset: asset,fill: false)
                } else if showAB, let other = store.sourceAssets.first(where: { $0.id != asset.id }) {
                    HStack(spacing: 2) {
                        PhotoArtPlaceholder(asset: asset)
                        PhotoArtPlaceholder(asset: other)
                    }
                } else {
                    FocusPreview(asset: asset, zoomed: $isZoomed)
                        .id("\(asset.id)-\(asset.rotationDeg)-\(asset.crop)")
                }

                if asset.crop != .full && !showAB && !isZoomed && !original && !immersive && !playing {
                    Canvas { ctx, size in
                        var grid = Path()
                        for i in 1...2 {
                            let v = size.width * CGFloat(i) / 3
                            grid.move(to: CGPoint(x: v, y: 0))
                            grid.addLine(to: CGPoint(x: v, y: size.height))
                            grid.move(to: CGPoint(x: 0, y: size.height * CGFloat(i) / 3))
                            grid.addLine(to: CGPoint(x: size.width, y: size.height * CGFloat(i) / 3))
                        }
                        ctx.stroke(grid, with: .color(.white.opacity(0.7)), lineWidth: 0.5)
                    }.aspectRatio(asset.croppedAspect, contentMode: .fit)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .padding(.horizontal, 8)
            .contentShape(Rectangle())
            .onTapGesture {
                if !playing && asset.video != true && !original { withAnimation(reduceMotion ? nil : .easeInOut(duration: 0.22)) { immersive.toggle() } }
            }
            .simultaneousGesture(LongPressGesture(minimumDuration: 0.22)
                .sequenced(before: DragGesture(minimumDistance: 0))
                .updating($original) { phase, held, _ in
                    if case .second(true, _) = phase { held = true }
                })

            if !immersive {
            if asset.live == true {
                Button(playing ? "返回照片" : "LIVE 播放") { playing.toggle() }.foregroundStyle(accent)
            }
            if asset.video != true {
            if showExif {
                HStack(spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(asset.exif.camera)
                            .font(.system(size: 11.5, weight: .semibold, design: .monospaced))
                            .foregroundStyle(.white)
                        Text("\(asset.exif.lens) · \(asset.exif.aperture) · \(asset.exif.shutter) · \(asset.exif.iso)")
                            .font(.system(size: 10, design: .monospaced))
                            .foregroundStyle(.white.opacity(0.68))
                            .lineLimit(2).fixedSize(horizontal: false, vertical: true)
                    }
                    Spacer()
                    PikaRGBHistogramView(asset: asset)
                        .frame(width: 84, height: 36)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(Color.white.opacity(0.06))
                        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Color.white.opacity(0.08)))
                )
                .padding(.horizontal, 12)
            }

            // Bottom Stars + 6 Circular Darkroom Tools
            HStack {
                HStack(spacing: 4) {
                    ForEach(1...5, id: \.self) { star in
                        Button {
                            store.setRating(star, for: asset.id)
                        } label: {
                            Image(systemName: star <= asset.rating ? "star.fill" : "star")
                                .font(.system(size: 12))
                                .foregroundStyle(star <= asset.rating ? accent : .white.opacity(0.35))
                        }
                        .buttonStyle(PikaScaleButtonStyle())
                        .accessibilityLabel("评分 \(star) 星")
                    }
                }
                .padding(.horizontal, 10)
                .frame(height: 32)
                .background(Capsule().fill(Color.white.opacity(0.07)))

                Spacer()

                HStack(spacing: 6) {
                    circleTool("flag", "留旗", active: asset.flag == .picked, tint: Color(hex: 0x6CD3A1)) { store.setFlag(.picked, for: asset.id) }
                    circleTool("xmark", "弃旗", active: asset.flag == .rejected, tint: Color(hex: 0xFF817A)) { store.setFlag(.rejected, for: asset.id) }
                    circleTool("rotate.right", "顺时针旋转九十度", active: asset.rotationDeg != 0, tint: accent) { store.rotateCW90(for: asset.id) }
                    Menu {
                        CropChoices(store: store, photo: asset)
                    } label: {
                        Image(systemName: "crop").font(.system(size: 13)).frame(width: 31,height: 31)
                            .foregroundStyle(asset.crop != .full ? accent : .white)
                            .background(.white.opacity(0.1), in: Circle())
                    }.accessibilityLabel("裁切 · " + asset.cropLabel)
                    circleTool("rectangle.split.2x1", "照片对比", active: showAB, tint: accent) { showAB.toggle() }
                    circleTool("info.circle", "拍摄信息", active: showExif, tint: accent) { showExif.toggle() }
                }
            }
            .padding(.horizontal, 12)

            }
            // Filmstrip
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 8) {
                    ForEach(store.sourceAssets) { item in
                        let active = item.id == asset.id
                        PhotoArtPlaceholder(asset: item)
                            .frame(width: 48, height: 38)
                            .clipShape(RoundedRectangle(cornerRadius: PikaRadius.filmstrip, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: PikaRadius.filmstrip, style: .continuous)
                                    .strokeBorder(active ? accent : .clear, lineWidth: 2)
                            )
                            .opacity(active ? 1.0 : 0.56)
                            .onTapGesture { playing = false; isZoomed = false; currentId = item.id }
                    }
                }
                .padding(.horizontal, 12)
                .padding(.bottom, 8)
            }.frame(height: 46)
            }
        }
        .sheet(isPresented: $quick) { QuickTransferView(store: store) }
        .background(Color(hex: 0x101112).ignoresSafeArea())
    }

    private func circleTool(_ icon: String, _ label: String, active: Bool, tint: Color, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(active ? tint : .white.opacity(0.8))
                .frame(width: 31, height: 31)
                .background(
                    Circle()
                        .fill(active ? Color.white.opacity(0.15) : Color.white.opacity(0.06))
                        .overlay(Circle().strokeBorder(active ? tint : Color.white.opacity(0.10), lineWidth: 1))
                )
        }
        .buttonStyle(PikaScaleButtonStyle())
        .accessibilityLabel(label)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}

private struct MovieStage: View {
    let asset: PhotoAsset
    @State private var player: AVPlayer?
    @State private var failed = false
    @State private var file: URL?

    var body: some View {
        Group {
            if let player { VideoPlayer(player: player) }
            else if failed { Text("视频不可用，请检查相册权限或网络").foregroundStyle(.white) }
            else { ProgressView().tint(.white) }
        }
        .task {
            let url = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString + ".mov")
            do {
                try await asset.copyVideo(to: url)
                try Task.checkCancellation()
                file = url
                player = AVPlayer(url: url)
                player?.play()
            } catch { try? FileManager.default.removeItem(at: url); failed = true }
        }
        .onDisappear {
            player?.pause()
            player = nil
            if let file { try? FileManager.default.removeItem(at: file) }
        }
    }
}

private struct FocusPreview: View {
    let asset: PhotoAsset
    @Binding var zoomed: Bool
    @Environment(\.displayScale) private var displayScale
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var pixels = CGSize.zero
    @State private var scale: CGFloat = 1
    @State private var pan = CGSize.zero
    @State private var startScale: CGFloat?
    @State private var startPan: CGSize?

    var body: some View {
        GeometryReader { proxy in
            let size = proxy.size
            let info = metrics(for: size)
            stageView(size: size, focus: info.focus, fit: info.fit)
        }
    }

    private func metrics(for size: CGSize) -> (focus: CGFloat, fit: CGSize) {
        let ratio = max(pixels.width / max(1, size.width), pixels.height / max(1, size.height))
        let focus: CGFloat = ratio > 0 ? ratio / displayScale : 1
        let safeRatio = max(0.001, ratio)
        let fit = CGSize(width: pixels.width / safeRatio, height: pixels.height / safeRatio)
        return (focus, fit)
    }

    private func stageView(size: CGSize, focus: CGFloat, fit: CGSize) -> some View {
        let job = StudioTask(
            assets: [asset],
            border: BorderSpec(type: .none, marginMm: 0, showCaption: false, showWatermark: false),
            layout: nil
        )
        return NativePreview(job: job, edge: 0, loaded: { pixels = $0 })
            .frame(width: size.width, height: size.height)
            .scaleEffect(scale)
            .offset(pan)
            .contentShape(Rectangle())
            .onTapGesture(count: 2) { point in
                handleDoubleTap(point: point, size: size, focus: focus, fit: fit)
            }
            .gesture(magnifyGesture(focus: focus, fit: fit, size: size))
            .simultaneousGesture(dragGesture(fit: fit, size: size))
            .onChange(of: scale) { _, value in zoomed = value != 1 }
            .onChange(of: size) { _, _ in settle(fit, size) }
            .onAppear { zoomed = false }
    }

    private func handleDoubleTap(point: CGPoint, size: CGSize, focus: CGFloat, fit: CGSize) {
        withAnimation(reduced ? nil : .spring(duration: 0.28)) {
            scale = scale == 1 ? focus : 1
            let dx = (size.width / 2 - point.x) * (scale - 1)
            let dy = (size.height / 2 - point.y) * (scale - 1)
            pan = bound(CGSize(width: dx, height: dy), fit, size)
        }
    }

    private func magnifyGesture(focus: CGFloat, fit: CGSize, size: CGSize) -> some Gesture {
        MagnifyGesture()
            .onChanged { value in
                let start = startScale ?? scale
                startScale = start
                let upper: CGFloat = max(8, focus)
                let lower: CGFloat = min(1, focus)
                scale = min(upper, max(lower, start * value.magnification))
            }
            .onEnded { _ in
                startScale = nil
                settle(fit, size)
            }
    }

    private func dragGesture(fit: CGSize, size: CGSize) -> some Gesture {
        DragGesture()
            .onChanged { value in
                guard scale > 1 else { return }
                let start = startPan ?? pan
                startPan = start
                let proposed = CGSize(
                    width: start.width + value.translation.width,
                    height: start.height + value.translation.height
                )
                let limit = bound(proposed, fit, size)
                if reduced {
                    pan = limit
                } else {
                    pan = CGSize(
                        width: limit.width + (proposed.width - limit.width) * 0.2,
                        height: limit.height + (proposed.height - limit.height) * 0.2
                    )
                }
            }
            .onEnded { _ in
                startPan = nil
                settle(fit, size)
            }
    }

    private func bound(_ value: CGSize, _ fit: CGSize, _ size: CGSize) -> CGSize {
        let x = max(0, (fit.width * scale - size.width) / 2)
        let y = max(0, (fit.height * scale - size.height) / 2)
        return CGSize(width: min(x, max(-x, value.width)), height: min(y, max(-y, value.height)))
    }

    private func settle(_ fit: CGSize, _ size: CGSize) {
        withAnimation(reduced ? nil : .spring(duration: 0.25)) { pan = bound(pan, fit, size) }
    }
}
