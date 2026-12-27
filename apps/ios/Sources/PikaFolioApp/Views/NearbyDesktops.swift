import SwiftUI
import Network

struct NearbyDesktops: View {
    let select: (String) -> Void
    @StateObject private var discovery = DesktopDiscovery()

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("附近桌面端").font(.subheadline.bold())
                Spacer()
                Button("重新扫描") { discovery.start() }.font(.caption)
            }
            if discovery.hosts.isEmpty {
                Text(discovery.status).font(.caption).foregroundStyle(.secondary)
            }
            ForEach(discovery.hosts.keys.sorted(), id: \.self) { name in
                if let address = discovery.hosts[name] {
                    Button { select(address) } label: {
                        Label(name + " · " + address, systemImage: "desktopcomputer")
                    }
                }
            }
        }
        .onAppear { discovery.start() }
        .onDisappear { discovery.stop() }
    }
}

// 浏览和解析均在主运行循环处理。只填入地址，配对仍需用户确认。
private final class DesktopDiscovery: NSObject, ObservableObject, NetServiceDelegate {
    @Published var hosts: [String:String] = [:]
    @Published var status = ""
    private var browser: NWBrowser?
    private var resolving: [String:NetService] = [:]

    func start() {
        stop()
        status = "正在查找同一局域网的桌面端，也可扫码或手动输入"
        let scan = NWBrowser(for: .bonjour(type: "_pikafoliosync._tcp", domain: "local."), using: .tcp)
        browser = scan
        scan.stateUpdateHandler = { [weak self, weak scan] state in
            guard let self, self.browser === scan else { return }
            switch state {
            case .failed, .waiting: self.status = "扫描不可用，请检查本地网络权限或手动输入"
            default: break
            }
        }
        scan.browseResultsChangedHandler = { [weak self, weak scan] results, _ in
            guard let self, self.browser === scan else { return }
            var present = Set<String>()
            for result in results {
                guard case let .service(name, type, domain, _) = result.endpoint else { continue }
                present.insert(name)
                guard self.resolving[name] == nil else { continue }
                let service = NetService(domain: domain, type: type.hasSuffix(".") ? type : type + ".", name: name)
                self.resolving[name] = service
                service.delegate = self
                service.resolve(withTimeout: 5)
            }
            for name in Array(self.resolving.keys) where !present.contains(name) {
                self.resolving.removeValue(forKey: name)?.stop()
                self.hosts[name] = nil
            }
        }
        scan.start(queue: .main)
    }

    func netServiceDidResolveAddress(_ sender: NetService) {
        guard resolving[sender.name] === sender, (1...65535).contains(sender.port) else { return }
        for data in sender.addresses ?? [] where data.count >= MemoryLayout<sockaddr_in>.size {
            let addr = data.withUnsafeBytes { $0.loadUnaligned(as: sockaddr_in.self) }
            guard addr.sin_family == AF_INET else { continue }
            let bytes = withUnsafeBytes(of: addr.sin_addr) { Array($0) }
            guard bytes[0] == 10 || (bytes[0] == 192 && bytes[1] == 168) ||
                (bytes[0] == 172 && (16...31).contains(bytes[1])) ||
                (bytes[0] == 169 && bytes[1] == 254) else { continue }
            hosts[sender.name] = bytes.map(String.init).joined(separator: ".") + ":" + String(sender.port)
            return
        }
        status = "未找到可用的局域网 IPv4 地址，请手动输入"
    }

    func netService(_ sender: NetService, didNotResolve errorDict: [String:NSNumber]) {
        guard resolving[sender.name] === sender else { return }
        status = "地址解析失败，请重新扫描或手动输入"
    }

    func stop() {
        browser?.cancel()
        browser = nil
        resolving.values.forEach { $0.stop() }
        resolving.removeAll()
        hosts.removeAll()
    }
}
