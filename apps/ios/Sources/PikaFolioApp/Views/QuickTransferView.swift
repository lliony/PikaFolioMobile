import SwiftUI
import PikaFolioCore
import PikaNative
#if os(iOS)
import VisionKit
import AVFoundation
#endif

struct QuickTransferView: View {
    let store: PikaStore
    @State private var address = ""
    @State private var pin = ""
    @State private var session: QuickClient?
    @State private var items: [QuickFile] = []
    @State private var canSend = false
    @State private var busy = false
    @State private var scanning = false
    @State private var message = "请在可信局域网内使用，传输未经加密。"
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        let p = store.palette
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                Text("局域网快传").font(.title3.bold())
                Spacer()
                Button("完成") { dismiss() }.disabled(busy)
            }
            Text(message).font(.subheadline).foregroundStyle(p.textSub)
            if busy { ProgressView() }
            Group {
                if let session {
                    Text("桌面确认码  " + session.pairingCode()).font(.headline.monospaced())
                    HStack {
                        Button("刷新授权与列表") {
                            run {
                                let result = try await Task.detached { try session.status() }.value
                                canSend = result.approved && result.upload
                                items = result.approved && result.download ? try await Task.detached { try session.files() }.value : []
                                message = result.approved ? "已授权 · 可接收 \(items.count) 张" : "请先在桌面端确认"
                            }
                        }
                        Button("返回") { self.session = nil; items = []; canSend = false }
                    }
                    let selected = store.assets.filter { store.selectedBatchIds.contains($0.id) }
                    if canSend {
                        Button("发送图库所选 \(selected.count) 张原文件") {
                            run {
                                for photo in selected {
                                    try await Task.detached {
                                        if let url = photo.fileURL {
                                            try session.sendPhoto(path: url.path, filename: url.lastPathComponent)
                                        } else {
                                            let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
                                            defer { try? FileManager.default.removeItem(at: file) }
                                            try photo.originalData().write(to: file)
                                            try session.sendPhoto(path: file.path, filename: photo.filename)
                                        }
                                    }.value
                                }
                                message = "已发送 \(selected.count) 张"
                            }
                        }.disabled(selected.isEmpty)
                    }
                    ScrollView {
                        ForEach(items, id: \.id) { item in
                            Button { run {
                                try await store.receive(item, from: session)
                                items.removeAll { $0.id == item.id }
                                message = "已加入图库 · " + item.name
                            } } label: { Label(item.name, systemImage: "arrow.down.circle") }
                        }
                    }
                } else {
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
                                session = try await Task.detached { try QuickClient(address: host, pin: number, token: nil) }.value
                                address = ""; pin = ""; message = "核对确认码后，请在桌面授权并刷新"
                            }
                        }.disabled(address.isEmpty).buttonStyle(.borderedProminent)
                    }
                }
            }.disabled(busy).textFieldStyle(.roundedBorder).buttonBorderShape(.capsule).buttonStyle(.bordered)
            Spacer()
        }.padding(22).foregroundStyle(p.text).tint(p.accent).background(p.surface.ignoresSafeArea())
        .interactiveDismissDisabled(busy)
    }
    private func run(_ action: @escaping @MainActor () async throws -> Void) {
        busy = true
        Task { @MainActor in
            defer { busy = false }
            do { try await action() } catch { message = "操作失败，请检查局域网、地址、PIN 和桌面授权" }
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
