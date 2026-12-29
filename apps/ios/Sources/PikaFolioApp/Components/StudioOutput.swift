import SwiftUI
import Photos
import UniformTypeIdentifiers
import PikaFolioCore
import PikaNative

struct NativePreview: View {
    let job: StudioTask
    var edge: UInt32 = 1080
    var loaded: ((CGSize) -> Void)?
    @State private var image: CGImage?
    @State private var fallback = false
    @State private var problem: String?

    var body: some View {
        ZStack {
            if let problem { Text(problem).font(.caption) }
            else if let image {
                Image(decorative: image, scale: 1).resizable().scaledToFit()
                    .shadow(color: .black.opacity(0.18), radius: 14, y: 6)
            } else { ProgressView() }
        }
        .overlay(alignment: .bottom) {
            if fallback { Text("未检测到主体，已使用悬框").font(.caption).padding(6).background(.thinMaterial, in: Capsule()) }
        }
        .task(id: job) {
            fallback = false
            problem = nil
            if let issue = job.countIssue {
                problem = issue
                return
            }
            let token = ExportToken()
            do {
                try await Task.sleep(for: .milliseconds(100))
                let result = try await withTaskCancellationHandler {
                    try await Task.detached(priority: .userInitiated) {
                        let dir = PreviewCache.directory.appending(path: UUID().uuidString)
                        defer { try? FileManager.default.removeItem(at: dir) }
                        var missing = false
                        let url = try job.render(into: dir, edge: edge, png: true, token: token, preserveExif: false) { missing = true }
                        // SwiftUI 可能延迟显示，清理临时目录前完成解码。
                        let data = try Data(contentsOf: url)
                        guard let source = CGImageSourceCreateWithData(data as CFData, nil),
                              let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceShouldCacheImmediately:true] as CFDictionary) else { throw StudioIssue.missing }
                        return (image, missing)
                    }.value
                } onCancel: { token.cancel() }
                try Task.checkCancellation()
                (image, fallback) = result
                loaded?(CGSize(width: result.0.width, height: result.0.height))
            } catch { if !Task.isCancelled { problem = error.localizedDescription } }
        }
    }
}

struct StudioOutput: View {
    @Bindable var store: PikaStore
    @State private var sharing = false
    let jobs: [StudioTask]
    let palette: PikaPalette
    var editWatermark: () -> Void = {}
    @State private var pickVideo = false
    @State private var video: URL?
    private var fileOutput: Bool { store.output.format == .webp || store.output.format == .tiff16 }
    @State private var files: [URL] = []
    @State private var directory = PreviewCache.exports.appending(path: UUID().uuidString)
    @State private var completed: Set<String> = []
    @State private var failures: [String:String] = [:]
    @State private var active: ExportToken?
    @State private var cancelled = false
    @State private var recordedOutput = false
    @State private var operation: Task<Void, Never>?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("输出设置 · \(jobs.count) 张作品").font(.headline)
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    Group {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack {
                                Button("小红书 · 2048px · P3") { store.output.edge = 2048; store.output.p3 = true; store.output.adobe = false }
                                Button("微信 · 2560px · sRGB") { store.output.edge = 2560; store.output.p3 = false; store.output.adobe = false }
                                if jobs.first?.layout == nil {
                                    Button("原画归档 · 原尺寸 · P3") { store.output.edge = 0; store.output.p3 = true; store.output.adobe = false }
                                }
                            }.buttonStyle(.bordered).buttonBorderShape(.capsule).font(.caption)
                        }
                        if jobs.first?.layout == nil {
                            Text("命名模板 · 原名、拍摄日期、序号").font(.caption).foregroundStyle(palette.textSub)
                            TextField("命名模板 · {name} {date} {index}", text: $store.output.template).textFieldStyle(.roundedBorder)
                            ScrollView(.horizontal, showsIndicators: false) {
                                HStack {
                                    ForEach(["{name}-PikaFolio", "{date}-{index}", "{name}-{index}"], id: \.self) { pattern in
                                        Button(pattern) { store.output.template = pattern }
                                    }
                                }.buttonStyle(.bordered).buttonBorderShape(.capsule).font(.caption)
                            }
                        }
                        Picker("格式", selection: $store.output.format) {
                            Text("JPG 92%").tag(StudioOutputSettings.Format.jpg)
                            Text("PNG").tag(StudioOutputSettings.Format.png)
                            if jobs.first?.layout == nil { Text("WebP").tag(StudioOutputSettings.Format.webp) }
                            if jobs.allSatisfy(\.isClean) { Text("16-bit TIFF").tag(StudioOutputSettings.Format.tiff16) }
                        }
                        if store.output.format == .tiff16 { Toggle("Adobe RGB", isOn: $store.output.adobe) }
                        if !store.output.adobe { Picker("色彩空间", selection: $store.output.p3) {
                            Text("sRGB").tag(false)
                            Text("Display P3").tag(true)
                        } }
                        if jobs.first?.layout == nil && store.output.format != .tiff16 {
                            Toggle("保留 EXIF（可能含位置）", isOn: $store.output.preserve)
                        }
                        if jobs.count == 1 && jobs.first?.layout == nil && store.output.format == .jpg {
                            Button(video == nil ? "为实况照片选择配对视频" : "移除配对视频") {
                                if video == nil { pickVideo = true } else { video = nil }
                            }
                        }
                        Picker("长边（像素）", selection: $store.output.edge) {
                            if jobs.first?.layout == nil { Text("原尺寸").tag(UInt32(0)) }
                            ForEach([UInt32(1080),2048,2560,4096], id: \.self) { value in Text(String(value)).tag(value) }
                        }
                    }.pickerStyle(.segmented).disabled(active != nil || !completed.isEmpty)
                    if jobs.first?.layout == nil && active == nil && completed.isEmpty {
                        Button("文字或 PNG 水印", action: editWatermark).buttonStyle(.bordered).buttonBorderShape(.capsule)
                    }
                    Text(fileOutput ? "生成后请分享或存储到文件" : (store.output.preserve && jobs.first?.layout == nil ? "保留可用拍摄信息" : "新副本不保留 EXIF")).font(.caption).foregroundStyle(palette.textSub)
                }
            }
            ProgressView(value: Double(completed.count), total: Double(max(1,jobs.count)))
            ScrollView {
                ForEach(jobs) { job in
                    HStack {
                        Text(job.layout == nil ? job.assets.first?.filename ?? "" : "拼图").lineLimit(1)
                        Spacer()
                        Text(completed.contains(job.id) ? (fileOutput ? "已生成" : "已保存") : failures[job.id] ?? "待处理")
                            .foregroundStyle(failures[job.id] == nil ? palette.keep : palette.reject)
                    }.font(.caption)
                }
            }
            .frame(maxHeight: 100)
            if !files.isEmpty && active == nil {
                #if os(iOS)
                PikaPrimaryPillButton(title: "分享", systemImage: "square.and.arrow.up", palette: palette) { sharing = true }
                    .sheet(isPresented: $sharing) { ShareSheet(files: files) }
                #else
                ShareLink(items: files) { Label("分享或存储到文件", systemImage: "square.and.arrow.up") }
                #endif
            }
            if let active {
                Button(cancelled ? "正在停止…" : "停止") { cancelled = true; active.cancel(); operation?.cancel() }
            } else if completed.count == jobs.count {
                Button(fileOutput ? "关闭" : "已保存至系统相册 · 完成") { dismiss() }
            } else {
                PikaPrimaryPillButton(title: failures.isEmpty && !cancelled ? "开始导出" : "继续 / 重试未完成项",
                                      systemImage: "square.and.arrow.up", palette: palette) {
                    let token = ExportToken()
                    active = token
                    cancelled = false
                    operation = Task { await run(token) }
                }
            }
        }
        .preferredColorScheme(palette.mode == .dark ? .dark : .light)
        .padding(20).tint(palette.accent).foregroundStyle(palette.text)
        .background(palette.surface.ignoresSafeArea()).interactiveDismissDisabled(active != nil)
        .onAppear {
            if (store.output.format == .tiff16 && !jobs.allSatisfy(\.isClean)) ||
               (store.output.format == .webp && jobs.first?.layout != nil) {
                store.output.format = .jpg
                store.output.adobe = false
            }
            if jobs.first?.layout != nil && store.output.edge == 0 { store.output.edge = 2048 }
        }
        .onChange(of: store.output.format) { _, _ in store.output.adobe = false; video = nil }
        .fileImporter(isPresented: $pickVideo, allowedContentTypes: [.movie]) { result in
            if let url = try? result.get() { video = url }
        }
        .onDisappear { try? FileManager.default.removeItem(at: directory) }
    }

    @MainActor private func run(_ token: ExportToken) async {
        defer { active = nil; operation = nil }
        let access: PHAuthorizationStatus = fileOutput ? .authorized : await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard access == .authorized || access == .limited else {
            for job in jobs where !completed.contains(job.id) { failures[job.id] = "请在设置中授权添加照片" }
            return
        }
        for (index, original) in jobs.enumerated() where !completed.contains(original.id) {
            var configured = original
            configured.nameTemplate = store.output.template
            configured.sequence = UInt32(index + 1)
            let job = configured
            if cancelled { return }
            do {
                if fileOutput {
                    let destination = directory, size = store.output.edge, wide = store.output.p3, keep = store.output.preserve, useTiff = store.output.format == .tiff16, useAdobe = store.output.adobe
                    let file = try await Task.detached {
                        try job.render(into: destination, edge: size, png: false, token: token, displayP3: wide, webp: !useTiff, preserveExif: keep, tiff: useTiff, adobe: useAdobe)
                    }.value
                    files.append(file)
                } else {
                    let access = video?.startAccessingSecurityScopedResource() ?? false
                    defer { if access { video?.stopAccessingSecurityScopedResource() } }
                    let file = try await job.publish(into: directory, edge: store.output.edge, png: store.output.format == .png, token: token, displayP3: store.output.p3, preserveExif: store.output.preserve, liveVideo: video)
                    files.append(file)
                }
                completed.insert(job.id)
                failures.removeValue(forKey: job.id)
                if !recordedOutput {
                    recordedOutput = true
                    if let layout = job.layout {
                        let layoutId: String
                        switch layout {
                        case .grid: layoutId = "grid"
                        case .horizontal, .vertical: layoutId = "strip"
                        case .auto: layoutId = "auto"
                        case .masonry: layoutId = "masonry"
                        case .freeform: layoutId = "freeform"
                        case .magazine: layoutId = "magazine"
                        case .backdropStrip: layoutId = "backdrop-strip"
                        }
                        store.markUsageFeature(.collage, category: layoutId)
                    } else {
                        let frames = Set(jobs.map(\.border.type.rawValue))
                        let frameId = frames.count == 1 ? frames.first : "mixed"
                        store.markUsageFeature(.export, category: frameId)
                    }
                }
            } catch { failures[job.id] = cancelled ? "已停止" : error.localizedDescription }
        }
    }
}

#if os(iOS)
private struct ShareSheet: UIViewControllerRepresentable {
    let files: [URL]
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: files, applicationActivities: nil)
    }
    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}
#endif
