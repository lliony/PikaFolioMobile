import SwiftUI
import ImageIO
import UniformTypeIdentifiers
import PikaFolioCore
import PikaNative

private func sizeLabel(_ bytes: UInt64) -> String {
    String(format: "%.2f MiB", Double(bytes) / 1_048_576)
}

extension DeviceEntry {
    var selection: DeviceSelection {
        DeviceSelection(cameraId: cameraId, finish: finish, viewMode: viewMode)
    }
}

@Observable final class DeviceLibrary {
    var rows = [DeviceEntry]()
    var focus: String?
    var revision = 0
    var error = ""
    private var db: DeviceStoreHandle?

    func reload() async {
        do {
            let result = try await Task.detached {
                let db = try openDeviceStore()
                return (db, try db.listDevices())
            }.value
            db = result.0
            rows = result.1
            revision += 1
            error = ""
        } catch { self.error = "机身库不可用，请检查剩余空间后重试" }
    }

    func resolve(_ spec: BorderSpec, _ model: String) -> DeviceEntry? {
        do { return try db?.resolveDevice(selection: spec.deviceSelection, model: model) }
        catch { return rows.first { $0.cameraId == spec.deviceSelection.cameraId } }
    }
}

struct DevicePicker: View {
    @Environment(DeviceLibrary.self) private var library
    let spec: BorderSpec
    let model: String
    let p: PikaPalette
    let select: (DeviceSelection) -> Void

    var body: some View {
        let current = library.resolve(spec, model)
        let auto = spec.deviceSelection.cameraId == "auto"
        Menu {
            Button("自动识别") { select(.init(cameraId: "auto", finish: nil, viewMode: "base")) }
            let groups = Dictionary(grouping: library.rows.filter { $0.viewMode == "base" }, by: \.brand)
            ForEach(groups.keys.sorted(), id: \.self) { brand in
                Menu(brand) {
                    ForEach(groups[brand] ?? [], id: \.asset) { item in
                        Button(item.name) { select(item.selection) }
                    }
                }
            }
        } label: {
            Label(spec.bodyFile != nil ? "旧机身" : auto ? "自动识别 · \(current?.name ?? "相机")" : current?.name ?? "选择机型",
                  systemImage: "camera").fixedSize()
        }.tint(p.accent)
        if let current {
            let variants = library.rows.filter { $0.cameraId == current.cameraId }
            if variants.count > 1 {
                ForEach(variants, id: \.asset) { item in
                    Button(item.viewTitle) {
                        var next = item.selection
                        if auto { next.cameraId = "auto" }
                        select(next)
                    }.buttonStyle(.bordered).buttonBorderShape(.capsule)
                        .tint(item.asset == current.asset ? p.accent : p.textSub)
                }
            }
        }
    }
}

struct DeviceCard: View {
    @Environment(DeviceLibrary.self) private var library
    let p: PikaPalette
    var link = true
    var body: some View {
        let installed = library.rows.filter { $0.status == .installed }
        let count = installed.filter(\.isCustom).count
        let bytes = installed.reduce(UInt64(0)) { $0 + $1.bytes }
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Label("设备边框素材库", systemImage: "camera.viewfinder").font(PikaTypography.sectionTitle)
                Spacer()
                if link { Image(systemName: "chevron.right").foregroundStyle(p.accent) }
            }
            if !library.error.isEmpty { Text(library.error).foregroundStyle(p.reject) }
            else {
                Text("已装 \(installed.count - count) / 117 视图  ·  自定义 \(count)").font(PikaTypography.body)
                ProgressView(value: Double(bytes), total: 71 * 1_048_576).tint(p.accent)
                Text("\(sizeLabel(bytes)) / 71 MiB").font(PikaTypography.mono).foregroundStyle(p.textSub)
            }
        }.padding(.vertical, 6).foregroundStyle(p.text).contentShape(Rectangle())
    }
}

private struct PackDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.data] }
    let data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws {
        guard let bytes = configuration.file.regularFileContents else { throw CocoaError(.fileReadCorruptFile) }
        data = bytes
    }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: data)
    }
}

private struct Calibration: Identifiable {
    let id = UUID()
    let entry: DeviceEntry?
    let png: Data
    let image: CGImage
}

struct DeviceLibraryView: View {
    @Environment(DeviceLibrary.self) private var library
    let p: PikaPalette
    let focus: String
    @State private var query = ""
    @State private var installedOnly = false
    @State private var picking = false
    @State private var pack = false
    @State private var target: DeviceEntry?
    @State private var deleting: DeviceEntry?
    @State private var calibration: Calibration?
    @State private var pending: URL?
    @State private var summary: PackSummary?
    @State private var document: PackDocument?
    @State private var exporting = false
    @State private var feedback = ""
    @State private var busy = false

    private var filtered: [DeviceEntry] {
        library.rows.filter { row in
            (!installedOnly || row.status == .installed) &&
            (query.isEmpty || [row.brand, row.name, row.asset].joined(separator: " ").localizedCaseInsensitiveContains(query))
        }
    }

    var body: some View {
        NavigationStack {
            ScrollViewReader { proxy in
                List {
                    Section {
                        DeviceCard(p: p, link: false)
                        HStack {
                            Button("导入素材包") { pack = true; picking = true }
                            Spacer()
                            Button("导出素材包") { exportPack() }
                                .disabled(!library.rows.contains { $0.status == .installed && !$0.isCustom })
                        }.buttonStyle(.bordered).buttonBorderShape(.capsule)
                        Button("添加自定义机身", systemImage: "plus.circle") { pick(nil) }
                        Text("桌面 .pikabodies 仅包含登记视图，自定义机身仅保留在本机。")
                            .font(PikaTypography.caption).foregroundStyle(p.textSub)
                        Toggle("只看已装", isOn: $installedOnly)
                    }
                    if filtered.isEmpty { Text("没有符合条件的机身") }
                    ForEach(filtered, id: \.asset) { row in
                        deviceRow(row).id(row.asset).listRowBackground(row.asset == focus ? p.accentSoft : p.surface)
                    }
                }.scrollContentBackground(.hidden).background(p.bg)
                    .task(id: focus) {
                        if !focus.isEmpty { proxy.scrollTo(focus, anchor: .center) }
                    }
            }
            .searchable(text: $query, prompt: "搜索品牌或机型")
            .navigationTitle("设备边框素材库")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("返回") { library.focus = nil } }
            }
            .safeAreaInset(edge: .bottom) {
                if !feedback.isEmpty {
                    Button(feedback + "  ×") { feedback = "" }.font(PikaTypography.body)
                        .padding().frame(maxWidth: .infinity).background(p.surface)
                }
            }
            .disabled(busy).overlay { if busy { ProgressView().padding().background(.regularMaterial, in: Capsule()) } }
        }
        .tint(p.accent)
        .fileImporter(isPresented: $picking, allowedContentTypes: pack ? [.data] : [.png]) { result in
            do { accept(try result.get()) } catch { feedback = "未能读取所选文件，请重试" }
        }
        .fileExporter(isPresented: $exporting, document: document, contentType: .data, defaultFilename: "PikaFolio.pikabodies") { result in
            if case .failure = result { feedback = "保存失败，请检查空间后重试" }
            document = nil
        }
        .sheet(item: $calibration) { draft in
            CalibrationView(draft: draft, p: p) {
                calibration = nil
                feedback = "机身已保存"
                Task { await library.reload() }
            }
        }
        .alert("确认导入素材包？", isPresented: Binding(get: { summary != nil }, set: { _ in summary = nil })) {
            Button("取消", role: .cancel) { discard() }
            Button("导入") { install() }
        } message: {
            if let s = summary { Text("新增 \(s.added) · 覆盖 \(s.replaced) · 导入后占用 \(sizeLabel(s.netBytes))") }
        }
        .alert("删除机身视图？", isPresented: Binding(get: { deleting != nil }, set: { _ in deleting = nil })) {
            Button("取消", role: .cancel) {}
            Button("删除", role: .destructive) {
                if let row = deleting {
                    perform {
                        try await Task.detached { try openDeviceStore().removeDeviceBody(asset: row.asset) }.value
                        await library.reload()
                        feedback = "已删除 \(row.name)"
                    }
                }
            }
        } message: { Text(deleting.map { "\($0.name) · \($0.viewTitle)" } ?? "") }
        .onDisappear { if summary == nil && !busy { discard() } }
    }

    private func deviceRow(_ row: DeviceEntry) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                Text(row.name).font(PikaTypography.sectionTitle)
                Text("\(row.brand) · \(row.viewTitle)").font(PikaTypography.caption).foregroundStyle(p.textSub)
            }
            Spacer()
            if row.status == .builtin { Text("内置").foregroundStyle(p.textSub) }
            else if row.isCustom { Text("私有").foregroundStyle(p.accent) }
            else {
                Button(row.status == .installed ? "已装 · 替换" : "未装 · 导入") { pick(row) }
                    .buttonStyle(.borderless).frame(minHeight: 44)
            }
            if row.status == .installed {
                Button(role: .destructive) { deleting = row } label: {
                    Image(systemName: "trash").frame(width: 44, height: 44)
                }.buttonStyle(.borderless).accessibilityLabel("删除 \(row.name) \(row.viewTitle)")
            }
        }.font(PikaTypography.caption)
    }

    private func pick(_ entry: DeviceEntry?) { target = entry; pack = false; picking = true }
    private func discard() {
        if let pending { try? FileManager.default.removeItem(at: pending) }
        pending = nil
    }

    private func perform(_ action: @escaping @MainActor () async throws -> Void) {
        busy = true
        feedback = ""
        Task { @MainActor in
            defer { busy = false }
            do { try await action() }
            catch let CoreError.Invalid(detail) { feedback = detail }
            catch { feedback = "操作失败，请检查文件格式和可用空间" }
        }
    }

    private func accept(_ url: URL) {
        let isPack = pack
        perform {
            let copy = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
            let data = try await Task.detached {
                let access = url.startAccessingSecurityScopedResource()
                defer { if access { url.stopAccessingSecurityScopedResource() } }
                let file = try FileHandle(forReadingFrom: url)
                defer { try? file.close() }
                let limit = (isPack ? 96 : 18) * 1_048_576
                if isPack {
                    guard FileManager.default.createFile(atPath: copy.path, contents: nil) else { throw CocoaError(.fileWriteUnknown) }
                    do {
                        let out = try FileHandle(forWritingTo: copy)
                        defer { try? out.close() }
                        var size = 0
                        while let chunk = try file.read(upToCount: 65536), !chunk.isEmpty {
                            size += chunk.count
                            guard size <= limit else { throw CoreError.Invalid(detail: "素材包超过 96 MiB") }
                            try out.write(contentsOf: chunk)
                        }
                        return Data()
                    } catch { try? FileManager.default.removeItem(at: copy); throw error }
                }
                guard let data = try file.read(upToCount: limit + 1), data.count <= limit else {
                    throw CoreError.Invalid(detail: "PNG 超过 18 MiB")
                }
                return data
            }.value
            if isPack {
                pending = copy
                do {
                    summary = try await Task.detached {
                        return try openDeviceStore().inspectPikabodies(path: copy.path)
                    }.value
                } catch { discard(); throw error }
            } else {
                guard let src = CGImageSourceCreateWithData(data as CFData, nil),
                      CGImageSourceGetType(src) as String? == UTType.png.identifier,
                      let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString:Any],
                      let w = props[kCGImagePropertyPixelWidth] as? Int, (2...2048).contains(w),
                      let h = props[kCGImagePropertyPixelHeight] as? Int, (2...2048).contains(h),
                      let image = CGImageSourceCreateImageAtIndex(src, 0, nil) else {
                    throw CoreError.Invalid(detail: "请选择 2–2048 像素的透明 PNG")
                }
                calibration = Calibration(entry: target, png: data, image: image)
            }
        }
    }
    private func install() {
        guard let pending else { return }
        perform {
            defer { discard() }
            let s = try await Task.detached { try openDeviceStore().importPikabodies(path: pending.path) }.value
            await library.reload()
            feedback = "已导入 \(s.added + s.replaced) 个视图"
        }
    }
    private func exportPack() {
        perform {
            let (data, result) = try await Task.detached {
                let url = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
                defer { try? FileManager.default.removeItem(at: url) }
                let result = try openDeviceStore().exportPikabodies(path: url.path)
                return (try Data(contentsOf: url, options: .mappedIfSafe), result)
            }.value
            document = PackDocument(data: data)
            feedback = "打包 \(result.exportedCount) 个视图，跳过 \(result.skippedCustomCount) 个本机私有机身"
            exporting = true
        }
    }
}

private struct CalibrationView: View {
    @Environment(\.dismiss) private var dismiss
    let draft: Calibration
    let p: PikaPalette
    let saved: () -> Void
    @State private var name = ""
    @State private var family = "camera"
    @State private var rect = ScreenRect(x: 0.1, y: 0.1, w: 0.8, h: 0.8, radius: 0.04)
    @State private var error = ""
    @State private var busy = false

    private func reset() {
        rect = draft.entry?.rect ?? deviceRegistry().first { $0.family == family }!.rect
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 12) {
                    if draft.entry == nil {
                        TextField("自定义机身名称", text: $name).textFieldStyle(.roundedBorder)
                        Picker("类型", selection: $family) {
                            Text("相机").tag("camera")
                            Text("手机").tag("phone")
                        }.pickerStyle(.segmented).onChange(of: family) { reset() }
                    }
                    Image(decorative: draft.image, scale: 1).resizable().scaledToFit()
                        .frame(maxHeight: 210)
                        .overlay {
                            GeometryReader { proxy in
                                let s = proxy.size
                                let w = s.width * rect.w, h = s.height * rect.h
                                RoundedRectangle(cornerRadius: min(w,h) * rect.radius)
                                    .fill(p.accent.opacity(0.28)).stroke(p.accent, lineWidth: 2)
                                    .frame(width: w, height: h).offset(x: s.width * rect.x, y: s.height * rect.y)
                            }
                        }.background(p.stage)
                    axis("横向 X", $rect.x, 0...max(0, 1 - rect.w))
                    axis("纵向 Y", $rect.y, 0...max(0, 1 - rect.h))
                    axis("宽度", $rect.w, 0.02...max(0.02, 1 - rect.x))
                    axis("高度", $rect.h, 0.02...max(0.02, 1 - rect.y))
                    axis("圆角", $rect.radius, 0...0.5)
                    Button("重置标定", action: reset)
                    if busy { ProgressView() }
                    if !error.isEmpty { Text(error).foregroundStyle(p.reject) }
                }.padding()
            }.background(p.bg)
                .navigationTitle(draft.entry?.name ?? "自定义机身")
                .interactiveDismissDisabled(busy)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() }.disabled(busy) }
                    ToolbarItem(placement: .confirmationAction) {
                        Button("保存") { save() }.disabled(busy || (draft.entry == nil && name.trimmingCharacters(in: .whitespaces).isEmpty))
                    }
                }
        }.onAppear { reset() }.tint(p.accent)
    }

    private func axis(_ title: String, _ value: Binding<Double>, _ range: ClosedRange<Double>) -> some View {
        HStack {
            Text(title).font(PikaTypography.caption).frame(width: 48)
            Slider(value: value, in: range).accessibilityLabel(title)
            Text(String(format: "%.1f%%", value.wrappedValue * 100)).font(PikaTypography.mono).frame(width: 50)
        }
    }

    private func save() {
        busy = true
        let asset = draft.entry?.asset ?? "", png = draft.png, custom = draft.entry == nil ? name : nil
        let bounds = rect, type = family
        Task {
            defer { busy = false }
            do {
                _ = try await Task.detached {
                    try openDeviceStore().importDevicePng(asset: asset, rect: bounds, png: png, customName: custom, family: type)
                }.value
                saved()
            } catch let CoreError.Invalid(detail) { error = detail }
            catch { self.error = "保存失败，请检查剩余空间" }
        }
    }
}
