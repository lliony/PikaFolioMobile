import SwiftUI
import PikaFolioCore
import PikaNative
#if os(iOS)
import VisionKit
import AVFoundation
#endif

struct QuickTransferView: View {
    @Bindable var store: PikaStore
    @State private var address = ""
    @State private var pin = ""
    @State private var items: [QuickFile] = []
    @State private var selected = Set<String>()
    @State private var history: [QuickHistory] = []
    @State private var canSend = false
    @State private var scanning = false
    @State private var message = ""
    @State private var tab = 0
    @Environment(\.dismiss) private var dismiss

    private var queue: [PhotoAsset] { store.assets.filter { store.sendIDs.contains($0.id) } }
    var body: some View {
        let p = store.palette
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text("局域网快传").font(.title3.bold())
                if store.online { Circle().fill(.green).frame(width: 8,height: 8) }
                Spacer()
                Button("完成") { dismiss() }.disabled(store.transferring)
            }
            Picker("快传",selection: $tab) {
                Text("连接").tag(0); Text("接收").tag(1); Text("发送 · \(queue.count)").tag(2); Text("历史").tag(3)
            }.pickerStyle(.segmented)
            Label("局域网明文传输，仅在可信网络使用", systemImage: "lock.open").font(.caption).foregroundStyle(p.textSub)
            if !message.isEmpty { Text(message).font(.subheadline) }
            if store.transferring { ProgressView() }
            ScrollView {
                LazyVStack(alignment: .leading,spacing: 14) {
                    switch tab {
                    case 1: receivePane
                    case 2: sendPane
                    case 3: historyPane
                    default: connectPane
                    }
                }.frame(maxWidth: .infinity,alignment: .leading).disabled(store.transferring)
            }.textFieldStyle(.roundedBorder).buttonBorderShape(.capsule).buttonStyle(.bordered)
        }.padding(20).foregroundStyle(p.text).tint(p.accent).background(p.surface.ignoresSafeArea())
        .interactiveDismissDisabled(store.transferring)
        .onAppear {
            loadHistory()
            if store.quickClient != nil { tab = queue.isEmpty ? 1 : 2; refresh() }
        }
        .task(id: tab) {
            while tab == 1 && !Task.isCancelled {
                do { try await Task.sleep(for: .seconds(6)) } catch { return }
                if !store.transferring { refresh() }
            }
        }
    }

    @ViewBuilder private var connectPane: some View {
        if let client = store.quickClient {
            Text(client.peer()).font(.caption.monospaced())
            Text("桌面确认码  " + client.pairingCode()).font(.headline.monospaced())
            Button("刷新授权与列表") { refresh() }.buttonStyle(.borderedProminent)
            Button("断开连接") {
                store.quickClient = nil; store.online = false; canSend = false
                items = []; selected = []; store.failedDownloads = []; store.failedUploads = []; message = ""
            }
        } else {
            NearbyDesktops { address = $0; pin = "" }
            Text("打开桌面端快传，扫码或输入地址与 PIN。").font(.subheadline)
            TextField("桌面地址或二维码链接", text: $address).autocorrectionDisabled()
            SecureField("PIN · 扫码时留空", text: $pin)
            HStack {
                #if os(iOS)
                Button("扫码") {
                    Task {
                        if DataScannerViewController.isSupported, await AVCaptureDevice.requestAccess(for: .video),
                           DataScannerViewController.isAvailable { scanning = true }
                        else { message = "相机不可用，请输入地址与 PIN" }
                    }
                }.sheet(isPresented: $scanning) {
                    Scanner { value in address = value; pin = ""; scanning = false }
                }
                #endif
                Button("请求配对") {
                    let host = address, number = pin
                    run {
                        store.quickClient = try await Task.detached { try QuickClient(address: host, pin: number, token: nil) }.value
                        address = ""; pin = ""; message = "核对确认码后，请在桌面授权并刷新"
                    }
                }.disabled(address.isEmpty).buttonStyle(.borderedProminent)
            }
        }
    }

    @ViewBuilder private var receivePane: some View {
        HStack {
            Button(store.quickClient == nil ? "前往连接" : "刷新列表") {
                if store.quickClient == nil { tab = 0 } else { refresh() }
            }
            if !items.isEmpty {
                Button(selected.count == items.count ? "取消全选" : "全选") {
                    selected = selected.count == items.count ? [] : Set(items.map(\.id))
                }
            }
        }
        if items.isEmpty { Text("暂时没有可接收的照片").font(.subheadline) }
        else {
            Button("接收 \(selected.count) 张至快传收件箱") { receive(items.filter { selected.contains($0.id) }) }
                .buttonStyle(.borderedProminent).disabled(selected.isEmpty)
            ForEach(items,id: \.id) { file in
                Button {
                    if !selected.insert(file.id).inserted { selected.remove(file.id) }
                } label: { Label(file.name,systemImage: selected.contains(file.id) ? "checkmark.circle.fill" : "circle") }
            }
        }
    }

    @ViewBuilder private var sendPane: some View {
        Picker("交付规格", selection: $store.delivery) {
            Text("原片").tag(Delivery.original); Text("当前成片").tag(Delivery.renderedJpg); Text("2048 预览").tag(Delivery.preview2048)
        }.pickerStyle(.segmented)
        if !canSend { Button("前往连接与授权") { tab = 0 } }
        Button("返回图库追加选片") { dismiss() }
        Button("发送 \(queue.count) 项") { send(queue) }
            .buttonStyle(.borderedProminent).disabled(!canSend || queue.isEmpty)
        ForEach(queue) { photo in
            HStack {
                Text(photo.filename).lineLimit(1)
                Spacer()
                Button("移除") { store.sendIDs.remove(photo.id); store.failedUploads.remove(photo.id) }
            }
        }
    }

    @ViewBuilder private var historyPane: some View {
        HStack {
            Text("最近 30 条").font(.headline)
            Spacer()
            Button("清空") { run { try store.catalog?.clearQuickHistory() } }.disabled(history.isEmpty)
        }
        if !store.failedDownloads.isEmpty { Button("重试失败接收") { receive(store.failedDownloads) } }
        if !store.failedUploads.isEmpty { Button("重试失败发送") { send(queue.filter { store.failedUploads.contains($0.id) }) }.disabled(!canSend) }
        if history.isEmpty { Text("暂无传输记录") }
        ForEach(history,id: \.id) { row in
            VStack(alignment: .leading,spacing: 4) {
                Label(row.filename,systemImage: row.direction == "send" ? "arrow.up.circle" : "arrow.down.circle").lineLimit(1)
                Text("\(row.peer) · \(row.bytes) B · " + (row.status == "success" ? "成功" : row.status == "failed" ? "失败" : "已取消")).font(.caption)
                if let error = row.error { Text(error).font(.caption).foregroundStyle(.red) }
            }
            Divider()
        }
    }

    private func refresh() {
        guard let client = store.quickClient else { return }
        run {
            let status = try await Task.detached { try client.status() }.value
            store.online = status.approved
            canSend = status.approved && status.upload
            items = status.approved && status.download ? try await Task.detached { try client.files() }.value : []
            selected.formIntersection(items.map(\.id))
            message = status.approved ? "已授权 · 可接收 \(items.count) 张" : "等待桌面确认"
        }
    }
    private func receive(_ files: [QuickFile]) {
        guard let client = store.quickClient else { return }
        run {
            var failed = 0
            for (i,file) in files.enumerated() {
                message = "正在接收 \(i+1) / \(files.count)"
                store.failedDownloads.removeAll { $0.id == file.id }
                do {
                    try await store.receive(file,from: client)
                    selected.remove(file.id)
                    items.removeAll { $0.id == file.id }
                } catch { store.failedDownloads.append(file); failed += 1 }
            }
            if files.count - failed > 0 { store.markUsageFeature(.transfer) }
            message = "已入收件箱 \(files.count-failed) 张 · 失败 \(failed) 张"
            if failed > 0 { tab = 3 }
        }
    }
    private func send(_ photos: [PhotoAsset]) {
        guard let client = store.quickClient, let db = store.catalog else { return }
        let delivery = store.delivery
        run {
            var failed = 0
            for (i,photo) in photos.enumerated() {
                message = "正在发送 \(i+1) / \(photos.count)"
                let border = store.borderSpec(for: photo.id)
                if await photo.send(to: client,catalog: db,border: border,delivery: delivery) {
                    store.sendIDs.remove(photo.id); store.failedUploads.remove(photo.id)
                } else { store.failedUploads.insert(photo.id); failed += 1 }
            }
            if photos.count - failed > 0 { store.markUsageFeature(.transfer) }
            message = "已发送 \(photos.count-failed) 项 · 失败 \(failed) 项"
            if failed > 0 { tab = 3 }
        }
    }
    private func loadHistory() { history = (try? store.catalog?.listQuickHistory()) ?? [] }
    private func run(_ action: @escaping @MainActor () async throws -> Void) {
        guard !store.transferring else { return }
        store.transferring = true
        Task { @MainActor in
            defer { store.transferring = false; loadHistory() }
            do { try await action() } catch {
                store.online = false; canSend = false
                message = "操作失败，请检查局域网、地址、PIN 和桌面授权"
            }
        }
    }
}

#if os(iOS)
private struct Scanner: UIViewControllerRepresentable {
    let found: (String) -> Void
    func makeCoordinator() -> Delegate { Delegate(found) }
    func makeUIViewController(context: Context) -> DataScannerViewController {
        let view = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])])
        view.delegate = context.coordinator
        try? view.startScanning()
        return view
    }
    func updateUIViewController(_ controller: DataScannerViewController, context: Context) {}
    class Delegate: NSObject, DataScannerViewControllerDelegate {
        let found: (String) -> Void
        init(_ found: @escaping (String) -> Void) { self.found = found }
        func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
            for case .barcode(let code) in items {
                if let text = code.payloadStringValue { scanner.stopScanning(); found(text); return }
            }
        }
    }
}
#endif
