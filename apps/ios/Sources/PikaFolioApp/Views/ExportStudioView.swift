import SwiftUI
import PikaNative
import UniformTypeIdentifiers
import PikaFolioCore

private enum ExportControlTab: String, CaseIterable, Identifiable {
    case frame = "边框"
    case caption = "信息条"
    case watermark = "水印"
    case presets = "模板"
    var id: String { rawValue }
}

public struct ExportStudioView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Bindable var store: PikaStore
    @State private var activeTab: ExportControlTab = .frame
    @State private var activeIndex: Int = 0
    @State private var stageTone: Int = 0
    @State private var showAllBordersSheet = false
    @State private var borderGroup = "全部"
    @State private var adjustingMargin = false
    @State private var importingMark = false
    @State private var luts: [LutItem] = []
    @State private var importingLut = false
    @State private var lutError: String?
    @State private var colorParam = 0
    @Environment(DeviceLibrary.self) private var devices
    @State private var axis = 0
    @State private var dragStart: Layer?
    @State private var layerAxis = 0
    @State private var showPosition = false
    @State private var reset = false
    @State private var showExportSheet = false
    let colorOnly: Bool
    let onGoGallery: () -> Void
    public init(store: PikaStore, colorOnly: Bool = false, onGoGallery: @escaping () -> Void = {}) {
        self.store = store
        self.colorOnly = colorOnly
        self.onGoGallery = onGoGallery
    }

    private var effectiveCollage: Bool { !colorOnly && store.isCollageMode }
    private var queue: [PhotoAsset] { effectiveCollage ? store.collageAssets : store.queuedAssets }

    private var activePhoto: PhotoAsset {
        let list = queue.isEmpty ? store.assets : queue
        return list[min(activeIndex, max(0, list.count - 1))]
    }

    public var body: some View {
        let p = store.palette
        let photo = activePhoto
        let spec = store.borderSpec(for: photo.id)

        VStack(spacing: 6) {
            if colorOnly {
                HStack {
                    Text("调色工作台")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(p.text)
                    Spacer()
                    HStack(spacing: 6) {
                        ForEach(0..<3, id: \.self) { idx in
                            Circle()
                                .fill(idx == 0 ? p.stage : (idx == 1 ? .white : Color(hex: 0x161719)))
                                .frame(width: 16, height: 16)
                                .overlay(Circle().strokeBorder(stageTone == idx ? p.accent : p.hairline, lineWidth: stageTone == idx ? 2 : 1))
                                .onTapGesture { stageTone = idx }
                        }
                    }
                    Spacer()
                    Button {
                        if spec.hasColorAdjust {
                            store.updateBorderSpec(for: photo.id) { $0.resetColorAdjust() }
                        }
                    } label: {
                        PikaCeramicPill(palette: p, isActive: spec.hasColorAdjust) {
                            Text(spec.hasColorAdjust ? "重置调色" : "原图")
                                .font(.system(size: 11.5, weight: .semibold))
                                .foregroundStyle(spec.hasColorAdjust ? p.accent : p.textSub)
                        }
                    }
                    .buttonStyle(PikaScaleButtonStyle())
                }
                .padding(.horizontal, 12)
                .padding(.top, 6)
            } else {
                ViewThatFits(in: .horizontal) {
                    exportBar(p, compact: false)
                    exportBar(p, compact: true)
                }
                .padding(.horizontal, 10)
                .padding(.top, 6)
            }

            // Full-Bleed Wide Matting Preview Stage
            ZStack {
                stageBackground(p)
                if effectiveCollage && queue.count < 2 {
                    VStack(spacing: 10) {
                        Text("拼图至少需要 2 张照片")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(p.textSub)
                        Button { onGoGallery() } label: {
                            PikaCeramicPill(palette: p, isActive: true) {
                                Text("前往图库选片")
                                    .font(.system(size: 12, weight: .semibold))
                                    .foregroundStyle(p.accent)
                            }
                        }
                        .buttonStyle(PikaScaleButtonStyle())
                    }
                } else {
                NativePreview(job: effectiveCollage ? store.work()[0] : StudioTask(assets: [photo], border: spec, layout: nil))
                    .id(devices.revision)
                    .overlay {
                        if store.isCollageMode && store.layout == .freeform {
                            GeometryReader { proxy in
                                Color.clear.contentShape(Rectangle()).gesture(
                                    DragGesture().onChanged { value in
                                        let i = min(activeIndex, max(0,queue.count - 1))
                                        let start = dragStart ?? store.layer(i)
                                        dragStart = start
                                        var next = start
                                        let span = max(1,min(proxy.size.width,proxy.size.height) * 0.95)
                                        next.x = min(1,max(0,start.x + value.translation.width / span))
                                        next.y = min(1,max(0,start.y + value.translation.height / span))
                                        store.layerEdits[i] = next
                                    }.onEnded { _ in dragStart = nil }
                                )
                            }
                        }
                    }
                    .padding(.horizontal, 6)
                    .padding(.top, 47)
                    .padding(.bottom, 12)
                }

                VStack {
                    HStack {
                        // Queue switcher avatars
                        ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 4) {
                            ForEach(Array((queue.isEmpty ? store.assets : queue).enumerated()), id: \.element.id) { idx, q in
                                PhotoArtPlaceholder(asset: q)
                                    .frame(width: 22, height: 22)
                                    .clipShape(Circle())
                                    .overlay(Circle().strokeBorder(idx == activeIndex ? Color(hex: 0xE8CA9C) : .clear, lineWidth: 1.5))
                                    .onTapGesture {
                                        activeIndex = idx
                                        store.exportScope = store.singleOverrides[q.id] == nil ? .global : .single
                                    }
                                    .accessibilityAddTraits(.isButton)
                                    .accessibilityLabel("选择第 \(idx+1) 张，" + q.filename)
                            }
                        }
                        }
                        .frame(width: min(145, CGFloat(store.queuedAssets.count) * 26), height: 24)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(Color.black.opacity(0.48)))

                        Spacer()

                        Text(store.isCollageMode ? store.collageLayout.displayName : spec.type.displayName)
                            .font(.system(size: 11.5, weight: .semibold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 4)
                            .background(Capsule().fill(Color.black.opacity(0.48)))
                    }
                    .padding(10)
                    Spacer()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .overlay(alignment: .top) { Divider().opacity(0.25) }
            .overlay(alignment: .bottom) { Divider().opacity(0.25) }

            // Preview Quick Action Strip (Preserves Rotate / Crop / Global-Single Override)
            if store.isCollageMode {
                collageControls(photo, p)
            } else {
                HStack(spacing: 6) {
                    Button { store.rotateCW90(for: photo.id) } label: {
                        PikaCeramicPill(palette: p) {
                            Label("旋转", systemImage: "rotate.right")
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(p.text)
                        }
                    }
                    .buttonStyle(PikaScaleButtonStyle())

                    Menu { CropChoices(store: store, photo: photo) } label: {
                        PikaCeramicPill(palette: p) {
                            Label(photo.cropLabel, systemImage: "crop")
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(p.text)
                        }
                    }
                    .buttonStyle(PikaScaleButtonStyle())

                    Spacer()

                    Button {
                        if store.exportScope == .single { store.singleOverrides.removeValue(forKey: photo.id) }
                        store.exportScope = (store.exportScope == .global) ? .single : .global
                    } label: {
                        PikaCeramicPill(palette: p, isActive: store.exportScope == .single) {
                            HStack(spacing: 5) {
                                Circle()
                                    .fill(store.exportScope == .single ? p.accent : p.keep)
                                    .frame(width: 6, height: 6)
                                Text(store.exportScope.rawValue)
                                    .font(.system(size: 11.5, weight: .semibold))
                                    .foregroundStyle(store.exportScope == .single ? p.accent : p.textSub)
                            }
                        }
                    }
                    .buttonStyle(PikaScaleButtonStyle())

                    Button {
                        store.toggleQueue(for: photo.id)
                        activeIndex = max(0, min(activeIndex, store.queuedAssets.count - 1))
                    } label: {
                        PikaCeramicPill(palette: p) {
                            Text("移出队列")
                                .font(.system(size: 11.5, weight: .medium))
                                .foregroundStyle(p.textSub)
                        }
                    }
                    .buttonStyle(PikaScaleButtonStyle())
                }
                .padding(.horizontal, 8)

            }

            // 4-Tab Tool Bar
            if !effectiveCollage && !colorOnly {
            HStack(spacing: 0) {
                ForEach(ExportControlTab.allCases) { tab in
                    let active = activeTab == tab
                    Button {
                        withAnimation(reduceMotion ? nil : .spring(response: 0.3, dampingFraction: 0.78)) { activeTab = tab }
                    } label: {
                        VStack(spacing: 5) {
                            Text(tab.rawValue)
                                .font(.system(size: 12, weight: active ? .semibold : .medium))
                                .foregroundStyle(active ? p.accent : p.textSub)
                            Capsule()
                                .fill(active ? p.accent : .clear)
                                .frame(height: 2.5)
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 8)

            }

            // Tool Content
            VStack(spacing: 8) {
                if colorOnly {
                    ScrollView {
                        colorPanel(photo, spec)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                    }
                    .frame(maxHeight: 240)
                } else if effectiveCollage {
                    ScrollViewReader { proxy in
                    ScrollView(.horizontal, showsIndicators: false) {
                    HStack {
                        modeSegmentButton("等格网格", selected: store.collageLayout == .grid, palette: p) { store.collageLayout = .grid }
                        modeSegmentButton("横向长图", selected: store.collageLayout == .strip && !store.vertical, palette: p) {
                            store.collageLayout = .strip
                            store.vertical = false
                        }
                        modeSegmentButton("纵向长图", selected: store.collageLayout == .strip && store.vertical, palette: p) {
                            store.collageLayout = .strip
                            store.vertical = true
                        }
                        ForEach(CollageLayout.allCases.filter { $0 != .grid && $0 != .strip }) { layout in
                            modeSegmentButton(layout.displayName, selected: store.collageLayout == layout, palette: p) {
                                store.collageLayout = layout
                            }.id(layout)
                        }
                    }.padding(6).background(Capsule().fill(p.surfaceSubtle))
                    }.onChange(of: store.collageLayout, initial: true) { _, value in
                        if value != .grid && value != .strip { proxy.scrollTo(value, anchor: .center) }
                    }
                    }
                } else if activeTab == .frame {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8) {
                            ForEach(BorderCatalogUI.featured) { b in
                                let selected = spec.type == b
                                Button {
                                    store.updateBorderSpec(for: photo.id) { $0.type = b; if b == .none || b == .brand { $0.showCaption = b == .brand } }
                                } label: {
                                    VStack(spacing: 4) {
                                        BorderSchematicView(type: b, palette: p)
                                            .frame(width: 56, height: 42)
                                        Text(b.displayName)
                                            .font(.system(size: 10.5, weight: selected ? .bold : .medium))
                                            .foregroundStyle(selected ? p.accent : p.text)
                                            .lineLimit(1)
                                    }
                                    .frame(width: 74, height: 74)
                                    .background(
                                        RoundedRectangle(cornerRadius: PikaRadius.frameCard, style: .continuous)
                                            .fill(selected ? p.accentSoft : p.surface)
                                            .overlay(
                                                RoundedRectangle(cornerRadius: PikaRadius.frameCard, style: .continuous)
                                                    .strokeBorder(selected ? p.accent : p.hairline, lineWidth: 1.2)
                                            )
                                    )
                                }
                                .buttonStyle(PikaScaleButtonStyle())
                            }

                            Button { showAllBordersSheet = true } label: {
                                VStack(spacing: 5) {
                                    Image(systemName: "square.grid.2x2")
                                        .font(.system(size: 18, weight: .semibold))
                                    Text("全部 14")
                                        .font(.system(size: 11, weight: .bold))
                                }
                                .foregroundStyle(p.accent)
                                .frame(width: 74, height: 74)
                                .background(
                                    RoundedRectangle(cornerRadius: PikaRadius.frameCard, style: .continuous)
                                        .fill(p.surfaceSubtle)
                                        .overlay(
                                            RoundedRectangle(cornerRadius: PikaRadius.frameCard, style: .continuous)
                                                .strokeBorder(p.accentBorder, style: StrokeStyle(lineWidth: 1.2, dash: [4, 3]))
                                        )
                                )
                            }
                            .buttonStyle(PikaScaleButtonStyle())
                        }
                    }

                    frameControls(photo, spec, p)
                        .onChange(of: spec.type) { adjustingMargin = false }
                } else {
                    VStack(spacing: 8) { parameters(photo, spec) }
                        .tint(p.accent).foregroundStyle(p.text)
                        .font(.system(size: 13)).frame(minHeight: 96)
                }
            }
            .padding(.horizontal, 8)
            .padding(.bottom, 74)
        }
        .background(p.bg.ignoresSafeArea())
        .onChange(of: photo.id, initial: true) { _, id in
            store.exportScope = store.singleOverrides[id] == nil ? .global : .single
        }
        .onDisappear {
            store.resetToneUsageSession()
        }
        .fileImporter(isPresented: $importingMark, allowedContentTypes: [.png]) { result in
            guard case let .success(url) = result else { return }
            let access = url.startAccessingSecurityScopedResource()
            Task {
                defer { if access { url.stopAccessingSecurityScopedResource() } }
                do {
                    let name = try await Task.detached {
                        let name = UUID().uuidString + ".png"
                        let target = URL.applicationSupportDirectory.appending(path: name)
                        let handle = try FileHandle(forReadingFrom: url)
                        defer { try? handle.close() }
                        guard let data = try handle.read(upToCount: 10 * 1024 * 1024 + 1),
                              data.count <= 10 * 1024 * 1024 else { throw StudioIssue.missing }
                        try data.write(to: target, options: .atomic)
                        do {
                            try validateWatermark(path: target.path)
                            return name
                        } catch {
                            try? FileManager.default.removeItem(at: target)
                            throw error
                        }
                    }.value
                    store.updateBorderSpec(for: photo.id) {
                        $0.watermarkFile = name; $0.showWatermark = true
                    }
                } catch { store.issue = "请选择不超过 10 MiB、1600 万像素的 PNG" }
            }
        }
        .sheet(isPresented: $showAllBordersSheet) {
            allBordersSheet(photo: photo, spec: spec, palette: p)
                .presentationDetents([.medium, .large])
                .presentationCornerRadius(PikaRadius.sheetTop)
        }
        .sheet(isPresented: $showExportSheet) {
            StudioOutput(store: store, jobs: store.work(), palette: p) {
                showExportSheet = false
                activeTab = .watermark
            }
                .presentationDetents([.large])
                .presentationCornerRadius(PikaRadius.sheetTop)
        }
    }

    private func exportBar(_ p: PikaPalette, compact: Bool) -> some View {
        HStack(spacing: compact ? 2 : 8) {
            HStack(spacing: 2) {
                modeSegmentButton(compact ? "单图" : "单图装裱", selected: !store.isCollageMode, palette: p) { store.isCollageMode = false }
                modeSegmentButton("拼图", selected: store.isCollageMode, palette: p) { store.isCollageMode = true }
            }
            .fixedSize()
            .padding(3)
            .background(Capsule().fill(p.surfaceSubtle))

            Spacer(minLength: 0)

            if compact {
                Menu {
                    ForEach(0..<3, id: \.self) { idx in
                        Button(["米色舞台", "白色舞台", "深色舞台"][idx]) { stageTone = idx }
                    }
                } label: {
                    Circle().fill(stageBackground(p)).frame(width: 18, height: 18)
                        .overlay(Circle().strokeBorder(p.accent))
                        .frame(width: 38, height: 44)
                }.accessibilityLabel("舞台底色")
            } else {
                HStack(spacing: 6) {
                    ForEach(0..<3, id: \.self) { idx in
                        let colors: [Color] = [Color(hex: 0xECEAE4), Color(hex: 0xFFFFFF), Color(hex: 0x18191B)]
                        Circle()
                            .fill(colors[idx])
                            .frame(width: 14, height: 14)
                            .overlay(Circle().strokeBorder(stageTone == idx ? p.accent : p.hairline, lineWidth: stageTone == idx ? 2 : 1))
                            .onTapGesture { stageTone = idx }
                            .accessibilityAddTraits(.isButton)
                            .accessibilityLabel(["米色舞台","白色舞台","深色舞台"][idx])
                    }
                }
            }
            Button { reset = true } label: {
                Image(systemName: "arrow.counterclockwise.circle").foregroundStyle(p.accent)
                    .frame(width: 40,height: 44).contentShape(Rectangle())
            }.accessibilityLabel("重置草稿")
            .confirmationDialog("重置装裱和输出设置？将保留已选照片。", isPresented: $reset, titleVisibility: .visible) {
                Button("重置草稿", role: .destructive) { store.resetDraft(); activeIndex = 0 }
            }
            PikaPrimaryPillButton(title: "导出 \(max(1, store.queuedAssets.count))", systemImage: compact ? nil : "square.and.arrow.up", palette: p) {
                showExportSheet = true
            }.fixedSize().disabled(store.isCollageMode && store.work().first?.countIssue != nil)
        }
    }

    private func frameControls(_ photo: PhotoAsset, _ spec: BorderSpec, _ p: PikaPalette) -> some View {
        let advanced = [.filmScan, .cameraFlip, .fujiRecipe, .journey, .brand].contains(spec.type)
        return VStack(spacing: 4) {
            if spec.type == .cameraFlip, spec.bodyFile == nil,
               let entry = devices.resolve(spec, photo.exif.camera), entry.status == .missing {
                HStack {
                    Text("\(entry.name) 未安装，已用通用图").lineLimit(1)
                    Spacer()
                    Button("前往导入") { devices.focus = entry.asset }
                        .buttonStyle(.borderedProminent).buttonBorderShape(.capsule).tint(p.accent)
                }.font(PikaTypography.caption).padding(.horizontal, 10).background(p.accentSoft, in: Capsule())
            }
            if spec.type == .journey && !adjustingMargin {
                let paths: [WritableKeyPath<BorderSpec, Double?>] = [\.zoom, \.panX, \.panY]
                let value: Double = spec[keyPath: paths[axis]] ?? (axis == 0 ? 1.0 : 0.0)
                adjustment(["缩放","平移 X","平移 Y"], $axis, value, axis == 0 ? 1...2.3 : -1...1, p) { next in
                    store.updateBorderSpec(for: photo.id) { $0[keyPath: paths[axis]] = next }
                }
            }
            HStack(spacing: 6) {
                if advanced && !adjustingMargin {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 5) {
                            switch spec.type {
                            case .filmScan:
                                choices(photo, \.film120, [false, true], false, p) { $0 ? "120 (1:1)" : "135 (3:2)" }
                            case .cameraFlip:
                                DevicePicker(spec: spec, model: photo.exif.camera, p: p) { selection in
                                    store.updateBorderSpec(for: photo.id) {
                                        $0.bodyFile = nil
                                        $0.cameraID = selection.cameraId
                                        $0.finish = selection.finish
                                        $0.viewMode = selection.viewMode
                                    }
                                }
                            case .fujiRecipe:
                                choices(photo, \.recipe, FilmRecipe.allCases, .chrome, p) { $0.rawValue }
                            case .journey:
                                chip("复位窗景", false, p) {
                                    axis = 0
                                    store.updateBorderSpec(for: photo.id) { $0.zoom = 1; $0.panX = 0; $0.panY = 0 }
                                }
                            case .brand:
                                ForEach(["自动识别","Leica","Fujifilm","Hasselblad","Sony","Canon","Nikon","Apple"], id: \.self) { name in
                                    chip(name, (spec.brand ?? "自动识别") == name, p) {
                                        store.updateBorderSpec(for: photo.id) {
                                            $0.brand = name == "自动识别" ? nil : name
                                            $0.showCaption = true
                                        }
                                    }
                                }
                            default: EmptyView()
                            }
                        }
                    }.id(spec.type)
                    chip("留白 \(Int(spec.marginMm))mm", false, p) { adjustingMargin = true }
                } else {
                    Text("卡纸留白").foregroundStyle(p.textSub)
                    Slider(value: field(photo, \.marginMm), in: 8...30, step: 1).tint(p.accent)
                    Text("\(Int(spec.marginMm))mm").monospacedDigit().foregroundStyle(p.accent)
                    if advanced { chip("完成", true, p) { adjustingMargin = false } }
                }
            }
            .font(.system(size: 12, weight: .semibold))
            .padding(.horizontal, 6).frame(height: 38)
            .background(Capsule().fill(p.surfaceSubtle))
        }
    }

    private func choices<T: Hashable>(_ photo: PhotoAsset, _ key: WritableKeyPath<BorderSpec,T?>,
                                     _ values: [T], _ fallback: T, _ p: PikaPalette,
                                     label: @escaping (T) -> String) -> some View {
        let binding = field(photo, key)
        return ForEach(values, id: \.self) { value in
            chip(label(value), (binding.wrappedValue ?? fallback) == value, p) { binding.wrappedValue = value }
        }
    }

    private func chip(_ title: String, _ active: Bool, _ p: PikaPalette, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).fixedSize().padding(.horizontal, 11).frame(height: 30)
                .foregroundStyle(active ? p.accent : p.textSub)
                .background(Capsule().fill(active ? p.accent.opacity(0.13) : p.surface))
                .frame(height: 38).contentShape(Rectangle())
        }.buttonStyle(PikaScaleButtonStyle()).accessibilityAddTraits(active ? .isSelected : [])
    }

    private func modeSegmentButton(_ title: String, selected: Bool, palette p: PikaPalette, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.system(size: 11.5, weight: selected ? .bold : .medium))
                .foregroundStyle(selected ? p.text : p.textSub)
                .padding(.horizontal, 11)
                .frame(height: 27)
                .background(Capsule().fill(selected ? p.surface : .clear))
        }
        .buttonStyle(.plain)
    }

    private func stageBackground(_ p: PikaPalette) -> Color {
        switch stageTone {
        case 1: return .white
        case 2: return Color(hex: 0x161719)
        default: return p.stage
        }
    }

    private func loadLuts() {
        if let dir = try? lutsDirectory(), let items = try? listLuts(dir: dir.path) {
            luts = items
        }
    }

    @ViewBuilder private func colorPanel(_ photo: PhotoAsset, _ spec: BorderSpec) -> some View {
        let p = store.palette
        let params = ["曝光", "对比度", "高光", "阴影", "色温", "色调", "自然饱和度", "饱和度"]
        let values: [Double] = [
            spec.exposure ?? 0, spec.contrast ?? 0, spec.highlights ?? 0, spec.shadows ?? 0,
            spec.temp ?? 0, spec.tint ?? 0, spec.vibrance ?? 0, spec.saturation ?? 0
        ]
        let ranges: [ClosedRange<Double>] = [-2...2, -100...100, -100...100, -100...100, -100...100, -100...100, -100...100, -100...100]
        let activeLut = luts.first { $0.path == spec.lutPath }

        VStack(alignment: .leading, spacing: 8) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    chip("原图", spec.lutPath == nil, p) {
                        store.updateBorderSpec(for: photo.id) { $0.lutPath = nil }
                    }
                    ForEach(luts, id: \.id) { item in
                        chip(item.name, spec.lutPath == item.path, p) {
                            store.updateBorderSpec(for: photo.id) {
                                $0.lutPath = item.path
                                if $0.lutStrength == nil { $0.lutStrength = 100 }
                            }
                            store.markToneUsed(for: store.exportScope == .single ? photo.id : "global")
                        }
                    }
                    chip("+ 导入 .cube", false, p) { importingLut = true }
                    if let activeLut {
                        chip("删除滤镜", false, p) {
                            if let dir = try? lutsDirectory() {
                                try? deleteLut(dir: dir.path, id: activeLut.id)
                                loadLuts()
                            }
                            if store.globalBorderSpec.lutPath == activeLut.path {
                                store.globalBorderSpec.lutPath = nil
                            }
                            for key in Array(store.singleOverrides.keys) {
                                if store.singleOverrides[key]?.lutPath == activeLut.path {
                                    store.singleOverrides[key]?.lutPath = nil
                                }
                            }
                        }
                    }
                    if spec.hasColorAdjust {
                        chip("重置调色", false, p) {
                            store.updateBorderSpec(for: photo.id) { $0.resetColorAdjust() }
                            store.resetToneUsageSession(for: store.exportScope == .single ? photo.id : "global")
                        }
                    }
                }
            }
            if let lutError {
                Text(lutError).font(.system(size: 11)).foregroundStyle(p.reject)
            }
            if spec.lutPath != nil {
                HStack(spacing: 8) {
                    Text("滤镜强度").font(.system(size: 11.5)).foregroundStyle(p.textSub)
                    Slider(value: Binding(
                        get: { spec.lutStrength ?? 100 },
                        set: { v in
                            store.updateBorderSpec(for: photo.id) { $0.lutStrength = v.rounded() }
                            store.markToneUsed(for: store.exportScope == .single ? photo.id : "global")
                        }
                    ), in: 0...100).tint(p.accent)
                    Text("\(Int((spec.lutStrength ?? 100).rounded()))%")
                        .font(.system(size: 11, design: .monospaced)).foregroundStyle(p.text)
                }
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(Array(params.enumerated()), id: \.offset) { idx, label in
                        let v = values[idx]
                        let tag = abs(v) > 0.01
                            ? (idx == 0 ? "\(label) \(String(format: "%+.1f", v))" : "\(label) \(v > 0 ? "+" : "")\(Int(v.rounded()))")
                            : label
                        chip(tag, colorParam == idx, p) { colorParam = idx }
                    }
                }
            }
            let current = values[colorParam]
            let formatted = colorParam == 0
                ? String(format: "%+.2f EV", current)
                : "\(current > 0 ? "+" : "")\(Int(current.rounded()))"
            HStack(spacing: 8) {
                Text(params[colorParam]).font(.system(size: 11.5)).foregroundStyle(p.textSub)
                Slider(value: Binding(
                    get: { values[colorParam] },
                    set: { raw in
                        let v = colorParam == 0 ? (raw * 20).rounded() / 20 : raw.rounded()
                        store.updateBorderSpec(for: photo.id) {
                            switch colorParam {
                            case 0: $0.exposure = v
                            case 1: $0.contrast = v
                            case 2: $0.highlights = v
                            case 3: $0.shadows = v
                            case 4: $0.temp = v
                            case 5: $0.tint = v
                            case 6: $0.vibrance = v
                            default: $0.saturation = v
                            }
                        }
                        if store.borderSpec(for: photo.id).hasColorAdjust {
                            store.markToneUsed(for: store.exportScope == .single ? photo.id : "global")
                        }
                    }
                ), in: ranges[colorParam]).tint(p.accent)
                Text(formatted).font(.system(size: 11, design: .monospaced)).foregroundStyle(p.text)
            }
        }
        .task { loadLuts() }
        .fileImporter(isPresented: $importingLut, allowedContentTypes: [.data, .item]) { result in
            lutError = nil
            guard case let .success(url) = result else { return }
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            do {
                let dir = try lutsDirectory()
                let name = url.deletingPathExtension().lastPathComponent
                let imported = try importLut(dir: dir.path, sourcePath: url.path, displayName: name)
                loadLuts()
                store.updateBorderSpec(for: photo.id) {
                    $0.lutPath = imported.path
                    $0.lutStrength = 100
                }
                store.markToneUsed(for: store.exportScope == .single ? photo.id : "global")
            } catch {
                lutError = error.localizedDescription
            }
        }
    }

    private func field<T>(_ photo: PhotoAsset, _ path: WritableKeyPath<BorderSpec,T>) -> Binding<T> {
            Binding(get: { store.borderSpec(for: photo.id)[keyPath: path] },
                    set: { value in store.updateBorderSpec(for: photo.id) { $0[keyPath: path] = value } })
        }
    @ViewBuilder private func parameters(_ photo: PhotoAsset, _ spec: BorderSpec) -> some View {
        if activeTab == .caption {
            Toggle("显示信息条", isOn: field(photo, \.showCaption))
            options(["经典","分栏","居中","极简"], spec.captionLayout ?? 0) { index in
                store.updateBorderSpec(for: photo.id) { $0.captionLayout = index; $0.showCaption = true }
            }
            TextField("主标题 / 机型", text: field(photo, \.captionText))
                .textFieldStyle(.roundedBorder).disabled(!spec.showCaption)
            TextField("拍摄参数 / 地点日期", text: Binding(get: { spec.subtitle ?? "" }, set: { value in
                store.updateBorderSpec(for: photo.id) { $0.subtitle = value }
            }))
                .textFieldStyle(.roundedBorder).disabled(!spec.showCaption)
        } else if activeTab == .watermark {
            HStack {
                Toggle("水印", isOn: field(photo, \.showWatermark))
                chip(spec.watermarkFile == nil ? "导入 PNG" : "切回文字", false, store.palette) {
                    if spec.watermarkFile == nil { importingMark = true }
                    else { store.updateBorderSpec(for: photo.id) { $0.watermarkFile = nil } }
                }
                chip(spec.outside ? "框外方位" : "照片内方位", true, store.palette) { showPosition = true }
                    .sheet(isPresented: $showPosition) {
                        positionPicker(photo).presentationDetents([.medium])
                    }
            }
            if spec.watermarkFile == nil {
                options(["文字","胶片日期","胶囊","印章","日历"], spec.watermarkStyle ?? 0) { index in
                    store.updateBorderSpec(for: photo.id) { $0.watermarkStyle = index; $0.showWatermark = true }
                }
                if [1,4].contains(spec.watermarkStyle ?? 0) {
                    Text("使用拍摄日期，缺失时使用今天").foregroundStyle(store.palette.textSub)
                } else {
                    HStack {
                        TextField("文字 · 自动反色", text: field(photo, \.watermarkText)).textFieldStyle(.roundedBorder)
                        Menu("摄影短语") {
                            ForEach(["光影留白","胶片纪行","慢门时光"], id: \.self) { phrase in
                                Button(phrase) { store.updateBorderSpec(for: photo.id) {
                                    $0.watermarkText = phrase; $0.showWatermark = true
                                } }
                            }
                        }.fixedSize()
                    }
                }
            }
        } else {
            PresetStrip(store: store, photo: photo)
            HStack {
                Button("经典留白") { store.updateBorderSpec(for: photo.id) { $0 = .default } }
                Button("极简白边") { store.updateBorderSpec(for: photo.id) {
                    $0 = BorderSpec(type: .solid, marginMm: 12, showCaption: false, showWatermark: false)
                } }
            }
        }
    }

    private func options(_ names: [String], _ selected: Int, action: @escaping (Int) -> Void) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 5) {
                ForEach(names.indices, id: \.self) { i in
                    chip(names[i], i == selected, store.palette) { action(i) }
                }
            }
        }
    }

    private func positionPicker(_ photo: PhotoAsset) -> some View {
        let spec = store.borderSpec(for: photo.id)
        let names = spec.outside ? ["左上","上中","右上","左下","下中","右下"] :
            ["左上","上中","右上","左中","居中","右中","左下","下中","右下"]
        return VStack(spacing: 12) {
            Picker("水印位置", selection: field(photo, \.outside)) {
                Text("照片内").tag(false)
                Text("边框外").tag(true)
            }.pickerStyle(.segmented)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: 3)) {
                ForEach(names.indices, id: \.self) { i in
                    chip(names[i], min(spec.watermarkSlot ?? 8, names.count - 1) == i, store.palette) {
                        store.updateBorderSpec(for: photo.id) { $0.watermarkSlot = i; $0.showWatermark = true }
                        showPosition = false
                    }
                }
            }
            if spec.outside { Text("边框不足时自动移到照片内").font(.caption) }
        }.padding().background(store.palette.surface)
    }

    private func adjustment(_ names: [String], _ axis: Binding<Int>, _ value: Double,
                            _ range: ClosedRange<Double>, _ p: PikaPalette, change: @escaping (Double) -> Void) -> some View {
        HStack {
            Menu {
                ForEach(names.indices, id: \.self) { i in Button(names[i]) { axis.wrappedValue = i } }
            } label: {
                HStack(spacing: 4) {
                    Text(names[axis.wrappedValue])
                    Image(systemName: "chevron.down").font(.caption2)
                }.padding(.horizontal, 10).frame(height: 38).background(p.surfaceSubtle, in: Capsule())
            }.fixedSize().accessibilityHint("切换调整项目")
            Slider(value: Binding(get: { value }, set: change), in: range, step: range.upperBound > 10 ? 1 : 0.01)
                .accessibilityLabel(names[axis.wrappedValue])
            Text(range.upperBound > 10 ? "\(Int(value))°" : "\(Int((value * 100).rounded()))%")
                .monospacedDigit().frame(width: 50)
        }.font(.caption).padding(.horizontal).tint(p.accent)
    }

    private func collageControls(_ photo: PhotoAsset, _ p: PikaPalette) -> some View {
        let i = queue.firstIndex(where: { $0.id == photo.id }) ?? 0
        let layer = store.layer(i)
        let keys: [WritableKeyPath<Layer, Double>] = [\.x, \.y, \.scale, \.degrees]
        let ranges: [ClosedRange<Double>] = [0...1, 0...1, 0.05...1, -180...180]
        return VStack(spacing: 4) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack {
                    Text("第 \(i+1) 格")
                    chip("左移", false, p) { store.swapCells(i, i-1); activeIndex = i-1 }.disabled(i == 0)
                    chip("右移", false, p) { store.swapCells(i, i+1); activeIndex = i+1 }.disabled(i+1 >= queue.count)
                    chip("顺转 90°", false, p) { store.rotateCell(photo.id) }
                    if store.layout == .freeform {
                        chip("复位", false, p) { store.layerEdits[i] = nil }
                    }
                }
            }
            if store.layout == .freeform {
                adjustment(["位置 X","位置 Y","缩放","角度"], $layerAxis, layer[keyPath: keys[layerAxis]], ranges[layerAxis], p) { value in
                    var next = layer
                    next[keyPath: keys[layerAxis]] = value
                    store.layerEdits[i] = next
                }
            }
        }.font(.caption).padding(.horizontal, 10)
    }

    private func allBordersSheet(photo: PhotoAsset, spec: BorderSpec, palette p: PikaPalette) -> some View {
        let items = borderGroup == "全部" ? BorderCatalogUI.all : BorderCatalogUI.all.filter { $0.group == borderGroup }
        return VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("全部单图边框 · \(items.count)")
                    .font(.system(size: 16, weight: .bold))
                    .foregroundStyle(p.text)
                Spacer()
                Button("完成") { showAllBordersSheet = false }
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(p.accent)
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 7) {
                    ForEach(BorderCatalogUI.groups, id: \.self) { g in
                        let active = borderGroup == g
                        Button { borderGroup = g } label: {
                            PikaCeramicPill(palette: p, isActive: active) {
                                Text(g)
                                    .font(.system(size: 12, weight: active ? .bold : .medium))
                                    .foregroundStyle(active ? p.accent : p.text)
                            }
                        }
                        .buttonStyle(PikaScaleButtonStyle())
                    }
                }
            }

            ScrollView(.vertical, showsIndicators: false) {
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 3), spacing: 10) {
                    ForEach(items) { meta in
                        let b = meta.type
                        let active = spec.type == b
                        Button {
                            store.updateBorderSpec(for: photo.id) { $0.type = b; if b == .none || b == .brand { $0.showCaption = b == .brand } }
                            showAllBordersSheet = false
                        } label: {
                            VStack(spacing: 4) {
                                BorderSchematicView(type: b, palette: p)
                                    .frame(width: 72, height: 54)
                                Text(b.displayName)
                                    .font(.system(size: 11.5, weight: active ? .bold : .semibold))
                                    .foregroundStyle(active ? p.accent : p.text)
                                    .lineLimit(1)
                                Text(meta.subtitle)
                                    .font(.system(size: 9.5))
                                    .foregroundStyle(p.textSub)
                                    .lineLimit(1)
                            }
                            .padding(.vertical, 8)
                            .padding(.horizontal, 6)
                            .frame(maxWidth: .infinity)
                            .background(
                                RoundedRectangle(cornerRadius: PikaRadius.frameCard, style: .continuous)
                                    .fill(active ? p.accentSoft : p.surfaceSubtle)
                                    .overlay(
                                        RoundedRectangle(cornerRadius: PikaRadius.frameCard, style: .continuous)
                                            .strokeBorder(active ? p.accent : p.hairline, lineWidth: 1.2)
                                    )
                            )
                        }
                        .buttonStyle(PikaScaleButtonStyle())
                    }
                }
            }
        }
        .padding(18)
        .background(p.surface.ignoresSafeArea())
    }

}
