import SwiftUI
import PhotosUI
import PikaFolioCore

public struct GalleryView: View {
    @Bindable var store: PikaStore
    @State private var title = ""
    @State private var settings = false
    @State private var quick = false
    @State private var creating = false
    @State private var selection: [PhotosPickerItem] = []
    @State private var importing = false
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
                    VStack(alignment: .leading, spacing: 12) {
                        if let first = visible.first {
                            dayHeader(day: first.dateDay, label: first.dateGroupLabel, count: visible.count, palette: p)
                        } else { Text("暂无照片 · 可多选加入集合").foregroundStyle(p.textSub) }

                        if let hero = visible.first {
                            photoCard(hero, height: 228, radius: PikaRadius.heroPhoto, palette: p)
                        }

                        LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)], spacing: 8) {
                            ForEach(Array(visible.dropFirst())) { item in
                                photoCard(item, height: 158, radius: PikaRadius.gridPhoto, palette: p)
                            }
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.top, 6)
                    .padding(.bottom, 96)
                }
            }
            .background(p.bg.ignoresSafeArea())

            if store.isMultiSelect {
                batchCapsuleBar(p)
                    .padding(.horizontal, 14)
                    .padding(.bottom, 76)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.spring(response: 0.34, dampingFraction: 0.78), value: store.isMultiSelect)
        .sheet(isPresented: $settings) { SettingsView(store: store) }
        .sheet(isPresented: $quick) { QuickTransferView(store: store).presentationDetents([.medium,.large]) }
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
                store.filterTags([])
                store.keyword = ""
                store.chooseCollection(nil)
                store.activeFilter = .all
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
            Button { quick = true } label: { Image(systemName: "arrow.left.arrow.right.circle").foregroundStyle(p.accent) }
                .accessibilityLabel("局域网快传")
            PhotosPicker(selection: $selection, maxSelectionCount: 20, matching: .images) {
                Image(systemName: importing ? "hourglass" : "photo.badge.plus").foregroundStyle(p.accent)
            }.disabled(importing).accessibilityLabel("从系统照片导入")
            Button { settings = true } label: {
                Image(systemName: "gearshape").frame(width: 32,height: 36).foregroundStyle(p.accent)
            }.accessibilityLabel("设置与关于")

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

    private func filterStrip(_ p: PikaPalette) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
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

    private func dayHeader(day: String, label: String, count: Int, palette p: PikaPalette) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(day)
                .font(.system(size: 24, weight: .semibold, design: .serif))
                .foregroundStyle(p.text)
            Text(label)
                .font(.system(size: 12.5, weight: .medium))
                .foregroundStyle(p.textSub)
            Spacer()
            Text("\(count) 帧")
                .font(.system(size: 11, design: .monospaced))
                .foregroundStyle(p.textMuted)
        }
    }

    private func photoCard(_ item: PhotoAsset, height: CGFloat, radius: CGFloat, palette p: PikaPalette) -> some View {
        let isBatchSelected = store.selectedBatchIds.contains(item.id)
        return ZStack(alignment: .bottomLeading) {
            PhotoArtPlaceholder(asset: item)
                .frame(maxWidth: .infinity)
                .frame(height: height)
                .overlay(
                    LinearGradient(colors: [.clear, Color.black.opacity(0.56)], startPoint: .center, endPoint: .bottom)
                )

            // 左上圆形香槟金/古铜导出队列徽章
            VStack {
                HStack {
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

                    Spacer()

                    Text(item.formatBadge)
                        .font(.system(size: 9.5, weight: .semibold, design: .monospaced))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(Color.black.opacity(0.55)))
                }
                Spacer()
            }
            .padding(8)

            HStack(alignment: .bottom) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.title)
                        .font(.system(size: 12.5, weight: .semibold))
                        .foregroundStyle(.white)
                    Text(item.exif.camera)
                        .font(.system(size: 9.5, design: .monospaced))
                        .foregroundStyle(.white.opacity(0.78))
                }
                Spacer()
                if item.rating > 0 {
                    Text(String(repeating: "★", count: item.rating))
                        .font(.system(size: 9))
                        .foregroundStyle(Color(hex: 0xDDBD8B))
                }
            }
            .padding(10)
        }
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
    }

    private func batchCapsuleBar(_ p: PikaPalette) -> some View {
        HStack {
            Text("已选 \(store.selectedBatchIds.count) 张")
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundStyle(.white)
            Spacer()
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
        }
        .padding(.horizontal, 14)
        .frame(height: 50)
        .background(
            Capsule()
                .fill(Color(hex: 0x1E1B18))
                .shadow(color: .black.opacity(0.32), radius: 16, y: 6)
        )
    }
}
