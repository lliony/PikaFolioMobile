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
    @Bindable var store: PikaStore
    @State private var activeTab: ExportControlTab = .frame
    @State private var activeIndex: Int = 0
    @State private var stageTone: Int = 0
    @State private var showAllBordersSheet = false
    @State private var adjustingMargin = false
    @State private var importingMark = false
    @State private var showExportSheet = false
    public init(store: PikaStore) {
        self.store = store
    }

    private var activePhoto: PhotoAsset {
        let list = store.queuedAssets.isEmpty ? store.assets : store.queuedAssets
        return list[min(activeIndex, max(0, list.count - 1))]
    }

    public var body: some View {
        let p = store.palette
        let photo = activePhoto
        let spec = store.borderSpec(for: photo.id)

        VStack(spacing: 6) {
            // Top Bar: Single/Collage Full Pill + Stage Dots + Export CTA
            HStack(spacing: 8) {
                HStack(spacing: 2) {
                    modeSegmentButton("单图装裱", selected: !store.isCollageMode, palette: p) { store.isCollageMode = false }
                    modeSegmentButton("拼图", selected: store.isCollageMode, palette: p) { store.isCollageMode = true }
                }
                .padding(3)
                .background(Capsule().fill(p.surfaceSubtle))

                Spacer()

                HStack(spacing: 6) {
                    ForEach(0..<3, id: \.self) { idx in
                        let colors: [Color] = [Color(hex: 0xECEAE4), Color(hex: 0xFFFFFF), Color(hex: 0x18191B)]
                        Circle()
                            .fill(colors[idx])
                            .frame(width: 14, height: 14)
                            .overlay(Circle().strokeBorder(stageTone == idx ? p.accent : p.hairline, lineWidth: stageTone == idx ? 2 : 1))
                            .onTapGesture { stageTone = idx }
                    }
                }

                PikaPrimaryPillButton(title: "导出 \(max(1, store.queuedAssets.count))", systemImage: "square.and.arrow.up", palette: p) {
                    showExportSheet = true
                }.disabled(store.isCollageMode && store.work().first?.countIssue != nil)
            }
            .padding(.horizontal, 10)
            .padding(.top, 6)

            // Full-Bleed Wide Matting Preview Stage
            ZStack {
                stageBackground(p)
                NativePreview(job: StudioTask(assets: store.isCollageMode ? store.queuedAssets : [photo],
                                              border: spec, layout: store.layout))
                    .padding(.horizontal, 6)
                    .padding(.top, 47)
                    .padding(.bottom, 12)

                VStack {
                    HStack {
                        // Queue switcher avatars
                        ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 4) {
                            ForEach(Array((store.queuedAssets.isEmpty ? store.assets : store.queuedAssets).enumerated()), id: \.element.id) { idx, q in
                                PhotoArtPlaceholder(asset: q)
                                    .frame(width: 22, height: 22)
                                    .clipShape(Circle())
                                    .overlay(Circle().strokeBorder(idx == activeIndex ? Color(hex: 0xE8CA9C) : .clear, lineWidth: 1.5))
                                    .onTapGesture {
                                        activeIndex = idx
                                        store.exportScope = store.singleOverrides[q.id] == nil ? .global : .single
                                    }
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
            }
            .padding(.horizontal, 8)

            // 4-Tab Tool Bar
            if !store.isCollageMode {
            HStack(spacing: 0) {
                ForEach(ExportControlTab.allCases) { tab in
                    let active = activeTab == tab
                    Button {
                        withAnimation(.spring(response: 0.3, dampingFraction: 0.78)) { activeTab = tab }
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
                if store.isCollageMode {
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
                        HStack(spacing: 7) {
                            ForEach(BorderType.featuredSix) { b in
                                let selected = spec.type == b
                                Button {
                                    store.updateBorderSpec(for: photo.id) { $0.type = b; if b == .none || b == .brand { $0.showCaption = b == .brand } }
                                } label: {
                                    VStack(spacing: 4) {
                                        RoundedRectangle(cornerRadius: 5, style: .continuous)
                                            .strokeBorder(selected ? p.accent : p.textSub, lineWidth: 1.4)
                                            .frame(width: 24, height: 20)
                                        Text(b.displayName)
                                            .font(.system(size: 10.5, weight: selected ? .bold : .medium))
                                            .foregroundStyle(selected ? p.accent : p.text)
                                    }
                                    .frame(width: 66, height: 54)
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
                                VStack(spacing: 4) {
                                    Image(systemName: "square.grid.2x2")
                                        .font(.system(size: 15, weight: .semibold))
                                    Text("全部 14")
                                        .font(.system(size: 10.5, weight: .bold))
                                }
                                .foregroundStyle(p.accent)
                                .frame(width: 66, height: 54)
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
        .fileImporter(isPresented: $importingMark, allowedContentTypes: [.png]) { result in
            do {
                let url = try result.get()
                let access = url.startAccessingSecurityScopedResource()
                Task {
                    defer { if access { url.stopAccessingSecurityScopedResource() } }
                    do {
                        let name = try await Task.detached {
                            try validateWatermark(path: url.path)
                            let name = UUID().uuidString + ".png"
                            try FileManager.default.copyItem(at: url, to: URL.applicationSupportDirectory.appending(path: name))
                            return name
                        }.value
                        store.updateBorderSpec(for: photo.id) { $0.watermarkFile = name; $0.showWatermark = true }
                    } catch { store.issue = "请选择不超过 10 MiB、1600 万像素的 PNG" }
                }
            } catch { store.issue = "请选择不超过 10 MiB、1600 万像素的 PNG" }
        }
        .sheet(isPresented: $showAllBordersSheet) {
            allBordersSheet(photo: photo, spec: spec, palette: p)
                .presentationDetents([.medium, .large])
                .presentationCornerRadius(PikaRadius.sheetTop)
        }
        .sheet(isPresented: $showExportSheet) {
            StudioOutput(jobs: store.work(), palette: p) {
                showExportSheet = false
                activeTab = .watermark
            }
                .presentationDetents([.large])
                .presentationCornerRadius(PikaRadius.sheetTop)
        }
    }

    private func frameControls(_ photo: PhotoAsset, _ spec: BorderSpec, _ p: PikaPalette) -> some View {
        let advanced = [.filmScan, .cameraFlip, .fujiRecipe, .journey, .brand].contains(spec.type)
        return HStack(spacing: 6) {
            if advanced && !adjustingMargin {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 5) {
                        switch spec.type {
                        case .filmScan:
                            choices(photo, \.film120, [false, true], false, p) { $0 ? "120 (1:1)" : "135 (3:2)" }
                        case .cameraFlip:
                            choices(photo, \.phone, [false, true], false, p) { $0 ? "手机机身" : "相机机身" }
                        case .fujiRecipe:
                            choices(photo, \.recipe, FilmRecipe.allCases, .chrome, p) { $0.rawValue }
                        case .journey:
                            choices(photo, \.zoom, [1.0, 1.2, 1.5], 1.0, p) { "\($0)×" }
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

    private func field<T>(_ photo: PhotoAsset, _ path: WritableKeyPath<BorderSpec,T>) -> Binding<T> {
            Binding(get: { store.borderSpec(for: photo.id)[keyPath: path] },
                    set: { value in store.updateBorderSpec(for: photo.id) { $0[keyPath: path] = value } })
        }
    @ViewBuilder private func parameters(_ photo: PhotoAsset, _ spec: BorderSpec) -> some View {
        if activeTab == .caption {
            Toggle("显示信息条", isOn: field(photo, \.showCaption))
            TextField("主标题 / 机型", text: field(photo, \.captionText))
                .textFieldStyle(.roundedBorder).disabled(!spec.showCaption)
            TextField("拍摄参数 / 地点日期", text: Binding(get: { spec.subtitle ?? "" }, set: { value in
                store.updateBorderSpec(for: photo.id) { $0.subtitle = value }
            }))
                .textFieldStyle(.roundedBorder).disabled(!spec.showCaption)
        } else if activeTab == .watermark {
            HStack {
                Toggle("水印", isOn: field(photo, \.showWatermark))
                Button(spec.watermarkFile == nil ? "导入 PNG" : "切回文字") {
                    if spec.watermarkFile == nil { importingMark = true }
                    else { store.updateBorderSpec(for: photo.id) { $0.watermarkFile = nil } }
                }.buttonStyle(.bordered).buttonBorderShape(.capsule)
            }
            HStack {
                if spec.watermarkFile == nil {
                    TextField("文字 · 自动反色", text: field(photo, \.watermarkText)).textFieldStyle(.roundedBorder)
                } else { Text("PNG 图形水印") }
                Toggle("框外", isOn: field(photo, \.outside)).fixedSize()
            }.disabled(!spec.showWatermark)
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

    private func allBordersSheet(photo: PhotoAsset, spec: BorderSpec, palette p: PikaPalette) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("全部 14 款单图边框")
                    .font(.system(size: 16, weight: .bold))
                    .foregroundStyle(p.text)
                Spacer()
                Button("完成") { showAllBordersSheet = false }
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(p.accent)
            }

            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 4), spacing: 10) {
                ForEach(BorderType.allCases) { b in
                    let active = spec.type == b
                    Button {
                        store.updateBorderSpec(for: photo.id) { $0.type = b; if b == .none || b == .brand { $0.showCaption = b == .brand } }
                        showAllBordersSheet = false
                    } label: {
                        VStack(spacing: 5) {
                            RoundedRectangle(cornerRadius: 5, style: .continuous)
                                .strokeBorder(active ? p.accent : p.textSub, lineWidth: 1.4)
                                .frame(width: 26, height: 22)
                            Text(b.displayName)
                                .font(.system(size: 10.5, weight: active ? .bold : .medium))
                                .foregroundStyle(active ? p.accent : p.text)
                                .lineLimit(1)
                        }
                        .frame(maxWidth: .infinity, minHeight: 60)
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
            Spacer()
        }
        .padding(18)
        .background(p.surface.ignoresSafeArea())
    }

}
