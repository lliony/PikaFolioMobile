import SwiftUI
import PikaFolioCore
import PikaNative
import PhotosUI
import Photos

struct CropChoices: View {
    let store: PikaStore
    let photo: PhotoAsset

    var body: some View {
        ForEach(CropRatio.allCases, id: \.self) { ratio in
            Button { store.setCrop(ratio, for: photo.id) } label: {
                if ratio.rawValue == photo.cropLabel { Label(ratio.rawValue,systemImage: "checkmark") }
                else { Text(ratio.rawValue) }
            }
        }
    }
}

struct PresetStrip: View {
    let store: PikaStore
    let photo: PhotoAsset
    @State private var name = ""
    @State private var saving = false
    @State private var deleting: Int64?

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack {
                Button("＋ 保存当前为预设") { saving = true }
                ForEach(store.presets, id: \.id) { preset in
                    Button(preset.name) { store.applyPreset(preset, for: photo.id) }
                    Button { deleting = preset.id } label: { Image(systemName: "trash") }
                        .accessibilityLabel("删除 " + preset.name)
                }
            }.buttonStyle(.bordered).buttonBorderShape(.capsule)
        }
        .alert("保存边框预设", isPresented: $saving) {
            TextField("预设名称", text: $name)
            Button("保存") { store.savePreset(name, for: photo.id); name = "" }
                .disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Button("取消", role: .cancel) {}
        }
        .alert("删除此预设？", isPresented: Binding(get: { deleting != nil },set: { if !$0 { deleting = nil } }),
               presenting: deleting) { id in
            Button("删除", role: .destructive) { store.deletePreset(id) }
            Button("取消", role: .cancel) {}
        }
    }
}

struct GalleryTools: View {
    @Bindable var store: PikaStore
    @State private var name = ""
    @State private var adding = false
    @State private var removing: Int64?
    @State private var authorization = PhotoAuthorizationState.notDetermined
    @State private var refresh = 0
    @State private var loading = false
    @Environment(\.scenePhase) private var phase

    private func switchSource(_ system: Bool) {
        store.selectedBatchIds.removeAll()
        store.isMultiSelect = false
        store.systemSource = system
        store.chooseCollection(nil)
        store.activeFilter = .all
        store.filterTags([])
        store.keyword = ""
        refresh += 1
    }

    var body: some View {
        HStack(spacing: 10) {
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                TextField("搜索照片",text: $store.keyword).textFieldStyle(.plain)
                if !store.keyword.isEmpty {
                    Button { store.keyword = "" } label: { Image(systemName: "xmark.circle.fill") }.accessibilityLabel("清除搜索")
                }
            }.padding(.horizontal,12).frame(height: 34).background(store.palette.surfaceSubtle,in: Capsule())
            Menu {
                Picker("排序",selection: $store.order) {
                    Text("拍摄时间").tag(OrderBy.date)
                    Text("名称").tag(OrderBy.name)
                    Text("星级").tag(OrderBy.rating)
                }
                Picker("顺序",selection: $store.descending) {
                    Text("降序").tag(true)
                    Text("升序").tag(false)
                }
            } label: { Image(systemName: "arrow.up.arrow.down").frame(width: 32,height: 44) }.accessibilityLabel("排序")
            tags
            #if os(iOS)
            Menu {
                Button("示例与导入") { switchSource(false) }
                Button("系统相册") { switchSource(true) }
            } label: { Label(store.systemSource ? "系统" : "本地", systemImage: "photo.on.rectangle") }
            #endif
        }.font(.caption).padding(.horizontal,14).foregroundStyle(store.palette.text)
        .onChange(of: phase) { _, value in
            if value == .active && store.systemSource { refresh += 1 }
        }
        .task(id: refresh) {
            guard store.systemSource else { loading = false; return }
            loading = true
            let service = SystemPhotoLibraryService()
            let status = service.currentAuthorization()
            authorization = status == .notDetermined ? await service.requestAuthorization() : status
            guard !Task.isCancelled else { return }
            if authorization != .authorized { store.assets.removeAll { $0.systemID != nil } }
            if authorization != .denied { await store.loadSystemPhotos() }
            if !Task.isCancelled { loading = false }
        }
        #if os(iOS)
        if store.systemSource {
            HStack {
                if authorization == .limited {
                    Text("仅显示已授权的照片")
                    Spacer()
                    Button("添加更多照片") {
                        guard let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene })
                            .first(where: { $0.activationState == .foregroundActive }),
                            let controller = scene.keyWindow?.rootViewController else { return }
                        Task {
                            _ = await PHPhotoLibrary.shared().presentLimitedLibraryPicker(from: controller)
                            refresh += 1
                        }
                    }
                } else if authorization == .denied {
                    Text("相册访问未开启")
                    Spacer()
                    Button("打开设置") { if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) } }
                }
                if loading { ProgressView("正在读取相册") }
            }.font(.caption).padding(.horizontal,14).foregroundStyle(store.palette.accent)
        }
        #endif
    }

    private var tags: some View {
        Menu {
            Button("新建标签") { adding = true }
            if !store.tagIDs.isEmpty { Button("清除标签筛选") { store.filterTags([]) } }
            ForEach(store.tags, id: \.id) { tag in
                if store.selectedBatchIds.isEmpty {
                    let selected = store.tagIDs.contains(tag.id)
                    Button((selected ? "✓ " : "") + tag.name) {
                        store.filterTags(selected ? store.tagIDs.subtracting([tag.id]) : store.tagIDs.union([tag.id]))
                    }
                } else {
                    Menu(tag.name) {
                        Button("添加至所选") { store.tagBatch(tag.id, include: true) }
                        Button("从所选移除") { store.tagBatch(tag.id, include: false) }
                    }
                }
            }
            if !store.tags.isEmpty {
                Menu("删除标签") {
                    ForEach(store.tags,id: \.id) { tag in
                        Button(tag.name,role: .destructive) { removing = tag.id }
                    }
                }
            }
        } label: {
            Label(store.selectedBatchIds.isEmpty ? (store.tagIDs.isEmpty ? "标签" : "标签 \(store.tagIDs.count)") : "打标",systemImage: "tag")
        }
        .alert("新建标签",isPresented: $adding) {
            TextField("标签名称",text: $name)
            Button("创建") { store.createTag(name); name = "" }.disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Button("取消",role: .cancel) {}
        }
        .alert("从全部照片删除此标签？",isPresented: Binding(get: { removing != nil },set: { if !$0 { removing = nil } }),
               presenting: removing) { id in
            Button("删除",role: .destructive) { store.deleteTag(id) }
            Button("取消",role: .cancel) {}
        }
    }
}

struct SettingsView: View {
    @State private var report = ""
    @State private var copied = false
    @Bindable var store: PikaStore
    @State private var feedback = ""
    @State private var confirmDeleteUsage = false
    @State private var usageDeleted = false
    @Environment(DeviceLibrary.self) private var devices

    var body: some View {
        NavigationStack {
            Form {
                Section("PikaFolio  1.0.0") {
                    Picker("主题",selection: $store.themeMode) {
                        Text("浅色").tag(PikaThemeMode.light)
                        Text("深色").tag(PikaThemeMode.dark)
                    }.pickerStyle(.segmented)
                }
                Section {
                    Button { devices.focus = "" } label: {
                        DeviceCard(p: store.palette)
                    }.buttonStyle(.plain)
                }
                if let usage = store.usageStatus, usage.available {
                    Section {
                        Toggle(isOn: Binding(
                            get: { usage.basic },
                            set: { enabled in
                                usageDeleted = false
                                store.configureUsage(basic: enabled, features: enabled && usage.features)
                            }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("基础使用统计")
                                Text("仅记录启动、前台活跃、版本与匿名设备型号/系统版本，不含照片、路径或个人信息")
                                    .font(.caption).foregroundStyle(store.palette.textSub)
                            }
                        }
                        .disabled(usage.deleting)

                        Toggle(isOn: Binding(
                            get: { usage.features },
                            set: { enabled in
                                usageDeleted = false
                                store.configureUsage(basic: usage.basic, features: enabled)
                            }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("功能使用统计")
                                Text("仅统计看图、评分、裁切、调色、导出、拼图与快传的每日汇总次数")
                                    .font(.caption).foregroundStyle(store.palette.textSub)
                            }
                        }
                        .disabled(!usage.basic || usage.deleting)

                        if usage.deleting {
                            Text("正在提交删除请求…").font(.caption).foregroundStyle(store.palette.textSub)
                        } else if usage.revoking && !usage.basic {
                            Text("正在撤回上报授权…").font(.caption).foregroundStyle(store.palette.textSub)
                        } else if usageDeleted {
                            Text("已删除已上报统计数据").font(.caption).foregroundStyle(store.palette.keep)
                        }

                        if usage.canDelete {
                            Button("删除已上报数据", role: .destructive) {
                                confirmDeleteUsage = true
                            }
                            .disabled(usage.deleting)
                            .confirmationDialog("删除已上报的统计数据？将关闭统计、撤销授权并清除服务端记录。",
                                                isPresented: $confirmDeleteUsage,
                                                titleVisibility: .visible) {
                                Button("删除已上报数据", role: .destructive) {
                                    usageDeleted = false
                                    store.deleteUsageData()
                                }
                                Button("取消", role: .cancel) {}
                            }
                        }
                    } header: {
                        Text("使用统计")
                    } footer: {
                        Text("默认关闭，免登录使用，可随时关闭撤回授权或删除已上报数据。")
                    }
                    .task(id: "\(usage.revoking)-\(usage.deleting)") {
                        while !Task.isCancelled && (store.usageStatus?.revoking == true || store.usageStatus?.deleting == true) {
                            let wasDeleting = store.usageStatus?.deleting == true
                            try? await Task.sleep(for: .milliseconds(1800))
                            guard !Task.isCancelled else { return }
                            let next = store.refreshUsageStatus()
                            if wasDeleting && next?.deleting == false { usageDeleted = true }
                        }
                    }
                }
                Section {
                    Button("清理预览与临时导出") {
                        Task {
                            do {
                                let count = try await Task.detached { try PreviewCache.clear() }.value
                                feedback = "已释放 \(count) 字节，原图、素材与草稿已保留"
                            } catch { feedback = "清理未完成，请稍后重试" }
                        }
                    }
                    if !feedback.isEmpty { Text(feedback).font(.caption) }
                }
                Section {
                    DisclosureGroup("运行诊断与日志") {
                        Text(report).font(.footnote.monospaced()).textSelection(.enabled)
                            .onAppear {
                                copied = false
                                report = (try? store.catalog?.diagnosticSummary()) ?? "图库暂不可用"
                            }
                        #if os(iOS)
                        Button(copied ? "已复制到本机" : "复制诊断摘要") {
                            UIPasteboard.general.setItems([["public.utf8-plain-text": report]], options: [.localOnly: true])
                            copied = true
                        }
                        #else
                        ShareLink(item: report)
                        #endif
                    }
                } footer: { Text("仅在本机生成，已移除路径、凭据和文件名。") }
                Section("隐私") {
                    Text("照片在本机处理。系统相册可能从 iCloud 下载原图。仅在主动快传时发送所选文件。")
                    Text("导出时关闭「保留 EXIF」可移除拍摄信息与位置，画面中的信息条需单独关闭。")
                }
                Section("开源许可与商标") {
                    NavigationLink("Lato 字体 · SIL OFL 1.1") {
                        ScrollView {
                            Text(Bundle.main.url(forResource: "OFL",withExtension: "txt").flatMap {
                                try? String(contentsOf: $0,encoding: .utf8)
                            } ?? "SIL Open Font License 1.1").font(.caption).padding()
                        }
                    }
                    NavigationLink("Rust 依赖与许可证") {
                        ScrollView {
                            Text(Bundle.main.url(forResource: "Rust-Licenses",withExtension: "txt").flatMap {
                                try? String(contentsOf: $0,encoding: .utf8)
                            } ?? "许可清单不可用").font(.caption).padding()
                        }
                    }
                    Text("相机品牌、名称及标识归各权利人所有，仅用于识别器材，不代表合作或背书。")
                }
            }.navigationTitle("设置")
                .scrollContentBackground(.hidden).background(store.palette.bg)
                .safeAreaInset(edge: .bottom) { Color.clear.frame(height: 70) }
        }.tint(store.palette.accent).preferredColorScheme(store.themeMode == .dark ? .dark : .light)
    }
}
