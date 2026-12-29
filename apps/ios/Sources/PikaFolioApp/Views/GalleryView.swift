import SwiftUI
import PhotosUI
import PikaNative
import PikaFolioCore

private struct GalleryCardFramesKey: PreferenceKey {
    static var defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue()) { _, new in new }
    }
}

public struct GalleryView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Bindable var store: PikaStore
    @State private var renaming = false
    @State private var removing = false
    @State private var template = "{date}-{index}"
    @State private var title = ""
    @State private var quick = false
    @State private var creating = false
    @State private var selection: [PhotosPickerItem] = []
    @State private var importing = false
    @State private var cardFrames: [String: CGRect] = [:]
    @State private var dragStartIdx: Int?
    @State private var dragSelecting = true
    @State private var dragBaseSelection: Set<String> = []
    let onOpenViewer: (String) -> Void

    public init(store: PikaStore, onOpenViewer: @escaping (String) -> Void) {
        self.store = store
        self.onOpenViewer = onOpenViewer
    }

    public var body: some View {
        let p = store.palette
        let visible = store.filteredAssets
        ZStack(alignment: .bottom) {
            VStack(spacing: 0) {
                headerBar(p)
                GalleryTools(store: store)
                filterStrip(p)

                ScrollView(.vertical, showsIndicators: false) {
                    gallery(visible, p)
                    .padding(.horizontal, 12)
                    .padding(.top, 6)
                    .padding(.bottom, store.isMultiSelect ? 148 : 96)
                }
            }
            .background(p.bg.ignoresSafeArea())

            if store.isMultiSelect {
                batchCapsuleBar(p)
                    .padding(.horizontal, 14)
                    .padding(.bottom, 16)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(reduceMotion ? nil : .spring(response: 0.34, dampingFraction: 0.78), value: store.isMultiSelect)
        .task(id: store.assets.count) { await store.indexLocalPhotos() }
        .onChange(of: visible.map(\.id)) { _, ids in store.selectedBatchIds.formIntersection(ids) }
        .alert("模板重命名", isPresented: $renaming) {
            TextField("{date}-{name}-{index}", text: $template)
            Button("应用") { store.rename(template) }.disabled(template.isEmpty)
            Button("取消", role: .cancel) {}
        } message: { Text("可用 {date}、{name}、{index}。保留扩展名和原始文件。") }
        .alert("移除所选本地导入？", isPresented: $removing) {
            Button("移除导入", role: .destructive) { store.removeImports() }
            Button("取消", role: .cancel) {}
        } message: { Text("只从图库移除导入记录，系统照片和文件保留。") }
        .sheet(isPresented: $quick) { QuickTransferView(store: store).presentationDetents([.large]) }
        .alert("新建集合", isPresented: $creating) {
            TextField("名称", text: $title)
            Button("创建") { store.createCollection(title); title = "" }
                .disabled(title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Button("取消", role: .cancel) {}
        }
        .onChange(of: selection) { _, items in
            guard !items.isEmpty else { return }
            importing = true
            Task {
                defer { importing = false; selection = [] }
                for item in items {
                    do {
                        guard let data = try await item.loadTransferable(type: Data.self) else { throw StudioIssue.missing }
                        let photo = try await Task.detached { try PhotoAsset.imported(data) }.value
                        do { try store.addImported(photo) }
                        catch {
                            if let url = photo.fileURL { try? FileManager.default.removeItem(at: url) }
                            throw error
                        }
                    } catch { store.issue = error.localizedDescription }
                }
                store.systemSource = false
                store.selectedBatchIds.removeAll()
                store.resetFilters()
            }
        }
    }

    private func headerBar(_ p: PikaPalette) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 1) {
                Text("PikaFolio")
                    .font(.system(size: 19, weight: .semibold, design: .serif))
                    .foregroundStyle(p.text)
                Text("随身影册 · \(store.sourceAssets.count) 帧")
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(p.textSub)
            }
            Spacer()
            Button { enqueue() } label: {
                Image(systemName: "arrow.left.arrow.right.circle").foregroundStyle(p.accent).frame(width: 32,height: 40)
                    .overlay(alignment: .topTrailing) {
                        if store.transferring { ProgressView().controlSize(.mini) }
                        else if store.online { Circle().fill(.green).frame(width: 8,height: 8).padding(.top,5) }
                    }
            }
                .accessibilityLabel("局域网快传")
            PhotosPicker(selection: $selection, maxSelectionCount: 20, matching: .images) {
                Image(systemName: importing ? "hourglass" : "photo.badge.plus").foregroundStyle(p.accent)
            }.disabled(importing).accessibilityLabel("从系统照片导入")
            Button {
                store.isMultiSelect.toggle()
                if !store.isMultiSelect { store.selectedBatchIds.removeAll() }
            } label: {
                PikaCeramicPill(palette: p, isActive: store.isMultiSelect) {
                    Text(store.isMultiSelect ? "完成" : "多选")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(store.isMultiSelect ? p.accent : p.text)
                }
            }
            .buttonStyle(PikaScaleButtonStyle())
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
    }

    private func enqueue() {
        store.sendIDs.formUnion(store.selectedBatchIds)
        quick = true
    }

    private func gallery(_ photos: [PhotoAsset], _ p: PikaPalette) -> some View {
        let bursts = store.collapse ? groupBursts(assets: photos.compactMap { photo -> BurstInput? in
            guard let time = photo.takenAt else { return nil }
            return BurstInput(id: photo.id, seconds: time, dhash: photo.dhash, picked: photo.flag == .picked, video: photo.video == true)
        }) : []
        let counts = Dictionary(uniqueKeysWithValues: bursts.map { ($0.cover,$0.ids.count) })
        let hidden = Set(bursts.filter { !store.expanded.contains($0.cover) }.flatMap { group in group.ids.filter { $0 != group.cover } })
        let items = photos.filter { !hidden.contains($0.id) }
        var groups: [String:[PhotoAsset]] = [:]
        var days: [String] = []
        for item in items {
            let date = item.takenAt.map { Date(timeIntervalSince1970: Double($0)) }
            let label = date?.formatted(.dateTime.year().month().day()) ?? item.dateGroupLabel + " · " + item.dateDay
            let key = store.timeline ? label : ""
            if groups[key] == nil { days.append(key) }
            groups[key, default: []].append(item)
        }
        return LazyVStack(alignment: .leading, spacing: 10) {
            if items.isEmpty { Text("暂无照片 · 请调整筛选或画册").foregroundStyle(p.textSub) }
            ForEach(days, id: \.self) { day in
                let section = groups[day] ?? []
                if store.timeline { dayHeader(label: day, count: section.count, palette: p) }
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: store.columns), spacing: 6) {
                    ForEach(section) { item in
                        photoCard(item, height: CGFloat(312 / store.columns), radius: PikaRadius.gridPhoto, palette: p)
                            .background(GeometryReader { geo in
                                Color.clear.preference(key: GalleryCardFramesKey.self, value: [item.id: geo.frame(in: .named("galleryGrid"))])
                            })
                            .overlay(alignment: .center) {
                                if let count = counts[item.id] {
                                    Button(store.expanded.contains(item.id) ? "收起" : "连拍 \(count)") {
                                        if !store.expanded.insert(item.id).inserted { store.expanded.remove(item.id) }
                                    }.font(.caption.bold()).padding(7).background(.black.opacity(0.7), in: Capsule()).foregroundStyle(.white)
                                }
                            }
                    }
                }
            }
        }
        .coordinateSpace(name: "galleryGrid")
        .onPreferenceChange(GalleryCardFramesKey.self) { cardFrames = $0 }
        .simultaneousGesture(
            DragGesture(minimumDistance: 14, coordinateSpace: .named("galleryGrid"))
                .onChanged { value in
                    guard store.isMultiSelect else { return }
                    let hit = items.firstIndex { cardFrames[$0.id]?.contains(value.location) == true }
                    guard let idx = hit else { return }
                    if dragStartIdx == nil {
                        let startHit = items.firstIndex { cardFrames[$0.id]?.contains(value.startLocation) == true } ?? idx
                        dragStartIdx = startHit
                        dragBaseSelection = store.selectedBatchIds
                        dragSelecting = !dragBaseSelection.contains(items[startHit].id)
                    }
                    if let anchor = dragStartIdx {
                        let lo = min(anchor, idx)
                        let hi = max(anchor, idx)
                        let rangeIds = Set(items[lo...hi].map(\.id))
                        store.selectedBatchIds = dragSelecting
                            ? dragBaseSelection.union(rangeIds)
                            : dragBaseSelection.subtracting(rangeIds)
                    }
                }
                .onEnded { _ in dragStartIdx = nil }
        )
    }

    private var options: some View {
        Menu {
            Picker("视图",selection: $store.timeline) { Text("时间轴").tag(true); Text("网格").tag(false) }
            Picker("缩略图",selection: $store.fill) { Text("填满").tag(true); Text("完整").tag(false) }
            Picker("列数",selection: $store.columns) { ForEach(2...4,id: \.self) { Text("\($0) 列").tag($0) } }
            Toggle("隐藏淘汰片", isOn: $store.hideRejected)
            Toggle("折叠连拍", isOn: $store.collapse)
            Menu("类型") {
                Picker("类型", selection: $store.kind) {
                    Text("全部").tag("all"); Text("照片").tag("photo"); Text("RAW").tag("raw")
                    Text("实况").tag("live"); Text("视频").tag("video")
                }
            }
            equipment("相机", $store.camera, store.sourceAssets.map(\.exif.camera))
            equipment("镜头", $store.lens, store.sourceAssets.map(\.exif.lens))
            Button("清除筛选") { store.resetFilters() }
        } label: { Label("视图与筛选", systemImage: "slider.horizontal.3").font(.caption).frame(height: 36) }
    }

    private func equipment(_ label: String, _ value: Binding<String>, _ values: [String]) -> some View {
        Menu(label) {
            Picker(label,selection: value) {
                Text("全部").tag("")
                ForEach(Set(values).subtracting([""]).sorted(),id: \.self) { Text($0).tag($0) }
            }
        }
    }

    private func filterStrip(_ p: PikaPalette) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                options.foregroundStyle(p.accent)
                Menu {
                    Button("全部画册") { store.chooseCollection(nil) }
                    ForEach(store.collections,id: \.id) { album in
                        Button(album.name) { store.chooseCollection(album.id) }
                    }
                    Button("新建集合") { creating = true }
                } label: {
                    Label(store.collections.first { $0.id == store.collectionID }?.name ?? "集合", systemImage: "folder")
                        .font(.caption).foregroundStyle(p.accent)
                }
                ForEach(GalleryFilter.allCases) { f in
                    let active = store.activeFilter == f
                    Button {
                        store.activeFilter = f
                    } label: {
                        PikaCeramicPill(palette: p, isActive: active) {
                            Text(f.rawValue)
                                .font(.system(size: 11.5, weight: active ? .semibold : .medium))
                                .foregroundStyle(active ? p.accent : p.textSub)
                        }
                    }
                    .buttonStyle(PikaScaleButtonStyle())
                }
            }
            .padding(.horizontal, 14)
            .padding(.bottom, 6)
        }
    }

    private func dayHeader(label: String, count: Int, palette p: PikaPalette) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(label)
                .font(.system(size: 18, weight: .semibold, design: .serif))
                .foregroundStyle(p.text)
            Spacer()
            Text("\(count) 帧")
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(p.textMuted)
        }
    }

    private func photoCard(_ item: PhotoAsset, height: CGFloat, radius: CGFloat, palette p: PikaPalette) -> some View {
        let isBatchSelected = store.selectedBatchIds.contains(item.id)
        return ZStack(alignment: .bottomLeading) {
            PhotoArtPlaceholder(asset: item, fill: store.fill)
                .frame(maxWidth: .infinity)
                .frame(height: height)
                .overlay(
                    LinearGradient(colors: [.clear, Color.black.opacity(0.56)], startPoint: .center, endPoint: .bottom)
                )

            // 多选态仅在右上角显示单一勾选框，非多选态在左上角显示入队徽章
            VStack {
                HStack {
                    if !store.isMultiSelect {
                        if item.video == true {
                            Image(systemName: "play.circle.fill").foregroundStyle(.white)
                        } else {
                            Button {
                                store.toggleQueue(for: item.id)
                            } label: {
                                Circle()
                                    .fill(item.queuedForExport ? p.accent : Color.black.opacity(0.38))
                                    .frame(width: 22, height: 22)
                                    .overlay(
                                        Image(systemName: item.queuedForExport ? "checkmark" : "plus")
                                            .font(.system(size: 10, weight: .bold))
                                            .foregroundStyle(item.queuedForExport ? p.accentText : .white)
                                    )
                            }
                            .buttonStyle(PikaScaleButtonStyle())
                            .accessibilityLabel(item.queuedForExport ? "移出导出队列" : "加入导出队列")
                        }
                    }
                    Spacer()

                    if store.isMultiSelect {
                        Circle()
                            .fill(isBatchSelected ? p.accent : Color.black.opacity(0.42))
                            .frame(width: 22, height: 22)
                            .overlay(Circle().strokeBorder(isBatchSelected ? p.accent : Color.white.opacity(0.9), lineWidth: 1.5))
                            .overlay {
                                if isBatchSelected {
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 10, weight: .bold))
                                        .foregroundStyle(p.accentText)
                                }
                            }
                    } else if store.columns < 4 { Text(item.formatBadge)
                        .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(Color.black.opacity(0.55))) }
                }
                Spacer()
            }
            .padding(8)

            if store.columns < 4 {
            HStack(alignment: .bottom) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.filename).lineLimit(1)
                        .font(.system(size: 12.5, weight: .semibold))
                        .foregroundStyle(.white)
                    if store.columns == 2 { Text(item.exif.camera).lineLimit(1)
                        .font(.system(size: 9.5, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.78)) }
                }
                Spacer()
                if item.rating > 0 && store.columns == 2 {
                    Text(String(repeating: "★", count: item.rating))
                        .font(.system(size: 9))
                        .foregroundStyle(Color(hex: 0xDDBD8B))
                }
            }
            .padding(10)
            }
        }
        .background(p.surfaceSubtle)
        .clipShape(RoundedRectangle(cornerRadius: radius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: radius, style: .continuous)
                .strokeBorder(isBatchSelected ? p.accent : Color.clear, lineWidth: 2.5)
        )
        .onTapGesture {
            if store.isMultiSelect {
                if isBatchSelected { store.selectedBatchIds.remove(item.id) }
                else { store.selectedBatchIds.insert(item.id) }
            } else {
                onOpenViewer(item.id)
            }
        }
        .onLongPressGesture {
            store.isMultiSelect = true
            store.selectedBatchIds.insert(item.id)
        }
    }

    private func batchCapsuleBar(_ p: PikaPalette) -> some View {
        let allSelected = !store.filteredAssets.isEmpty && store.selectedBatchIds.count >= store.filteredAssets.count
        return ScrollView(.horizontal, showsIndicators: false) {
        HStack(spacing: 14) {
            Button(allSelected ? "取消全选" : "全选") {
                if allSelected { store.selectedBatchIds.removeAll() }
                else { store.selectedBatchIds = Set(store.filteredAssets.map(\.id)) }
            }
            Text("已选 \(store.selectedBatchIds.count) 张")
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundStyle(.white)
            Group {
            Button("快传") { enqueue() }
            Menu("评分") {
                ForEach(0...5,id: \.self) { score in
                    Button("\(score) 星") { store.batchSetRating(score) }
                }
            }
            Menu("打标") {
                if store.tags.isEmpty { Text("请先在顶部新建标签") }
                ForEach(store.tags,id: \.id) { tag in
                    Button(tag.name) { store.tagBatch(tag.id,include: true) }
                }
            }
            Menu("集合") {
                Button("新建并加入") { creating = true }
                ForEach(store.collections, id: \.id) { album in
                    Button("加入 " + album.name) { store.changeMembership(album.id, include: true) }
                }
                if let id = store.collectionID {
                    Button("从当前集合移出") { store.changeMembership(id, include: false) }
                }
            }.foregroundStyle(.white).disabled(store.selectedBatchIds.isEmpty)
            Button {
                store.batchPickSelected()
            } label: {
                Text("留旗")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(Color(hex: 0x6CD3A1))
                    .padding(.horizontal, 12)
                    .frame(height: 32)
                    .background(Capsule().fill(Color(hex: 0x6CD3A1).opacity(0.18)))
            }
            .buttonStyle(PikaScaleButtonStyle())

            Button {
                store.batchAddSelectedToQueue()
            } label: {
                Text("加入导出")
                    .font(.system(size: 12, weight: .bold))
                    .foregroundStyle(Color(hex: 0x141516))
                    .padding(.horizontal, 14)
                    .frame(height: 32)
                    .background(Capsule().fill(Color(hex: 0xDDBD8B)))
            }
            .buttonStyle(PikaScaleButtonStyle())
            Button("移出导出") {
                for id in store.selectedBatchIds where store.queuedAssets.contains(where: { $0.id == id }) {
                    store.toggleQueue(for: id)
                }
                store.selectedBatchIds.removeAll()
                store.isMultiSelect = false
            }
            Button("模板重命名") { renaming = true }
            Button("移除导入") { removing = true }.disabled(!store.selectedPhotos.contains { $0.localIdentifier != nil })
            }.disabled(store.selectedBatchIds.isEmpty)
        }.font(.caption.bold()).foregroundStyle(.white).padding(.horizontal, 14).frame(height: 50)
        }
        .frame(height: 50)
        .background(
            Capsule()
                .fill(Color(hex: 0x1E1B18))
                .shadow(color: .black.opacity(0.32), radius: 16, y: 6)
        )
    }
}
