import ImageIO
import Foundation
import Observation
import PikaNative

public enum GalleryFilter: String, CaseIterable, Identifiable, Sendable {
    case all = "全部"
    case picked = "留旗"
    case fourStars = "四星+"
    case queued = "待导出"
    case rawPair = "RAW+JPG"

    public var id: String { rawValue }
}

public enum ExportScope: String, Sendable {
    case global = "全局生效"
    case single = "单图覆写"
}

@Observable
public final class PikaStore {
    public var themeMode: PikaThemeMode = .light
    public var assets: [PhotoAsset]
    public var activeFilter: GalleryFilter = .all
    public var isMultiSelect: Bool = false
    public var selectedBatchIds: Set<String> = []

    public var viewerAssetId: String?
    public var globalBorderSpec: BorderSpec = .default {
        didSet { saveSettings("frame", globalBorderSpec) }
    }
    public var singleOverrides: [String: BorderSpec] = [:] {
        didSet { saveSettings("overrides", singleOverrides) }
    }
    private func saveSettings<T: Encodable>(_ key: String, _ settings: T) {
        do {
            let data = try JSONEncoder().encode(settings)
            try catalog?.savePreference(name: key, value: String(decoding: data, as: UTF8.self))
        } catch { issue = error.localizedDescription }
    }
    public var exportScope: ExportScope = .global
    public var collageLayout: CollageLayout = .grid
    public var vertical = false
    public var collections: [Album] = []
    public var collectionID: Int64?
    public var issue: String?
    private var membership: Set<String> = []
    private var keys: [String:String] = [:]
    private var catalog: CatalogHandle?
    public var layout: CollageKind? {
        guard isCollageMode else { return nil }
        switch collageLayout {
        case .grid: return .grid
        case .strip: return vertical ? .vertical : .horizontal
        case .auto: return .auto
        case .masonry: return .masonry
        case .freeform: return .freeform
        case .magazine: return .magazine
        case .backdropStrip: return .backdropStrip
        }
    }
    public func work() -> [StudioTask] {
        if isCollageMode { return [StudioTask(assets: queuedAssets, border: globalBorderSpec, layout: layout)] }
        return queuedAssets.map { StudioTask(assets: [$0], border: borderSpec(for: $0.id), layout: nil) }
    }
    public static func live() -> PikaStore {
        let dir = URL.applicationSupportDirectory
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            return PikaStore(catalogPath: dir.appending(path: "pika.sqlite").path)
        } catch {
            let store = PikaStore()
            store.issue = error.localizedDescription
            return store
        }
    }
    private func register(_ asset: PhotoAsset) throws -> PhotoAsset {
        var photo = asset
        guard let db = catalog else { throw StudioIssue.missing }
        let row = try db.upsert(sourceId: asset.localIdentifier.map { "file:" + $0 } ?? "sample:" + asset.id,
                                filename: asset.filename, takenAt: Int64(asset.dateDay) ?? 0, initial: asset.nativeEdits)
        keys[asset.id] = row.id
        photo.restore(row.edits)
        return photo
    }
    public func addImported(_ photo: PhotoAsset) throws {
        let item = try register(photo)
        let list = [item] + assets
        let data = try JSONEncoder().encode(list.filter { $0.localIdentifier != nil })
        try catalog?.savePreference(name: "imports", value: String(decoding: data, as: UTF8.self))
        assets = list
    }
    private func edit(_ index: Int, _ change: (inout PhotoAsset) -> Void) {
        var photo = assets[index]
        change(&photo)
        do {
            guard let key = keys[photo.id], let db = catalog else { throw StudioIssue.missing }
            photo.restore(try db.saveEdits(id: key, edits: photo.nativeEdits))
            assets[index] = photo
        } catch { issue = error.localizedDescription }
    }
    public func toggleCrop(for id: String) {
        guard let i = assets.firstIndex(where: { $0.id == id }) else { return }
        edit(i) { photo in
            let rotated = photo.rotationDeg % 180 != 0
            let w = Double(rotated ? photo.height : photo.width)
            let h = Double(rotated ? photo.width : photo.height)
            let x = min(w,h)/w, y = min(w,h)/h
            photo.crop = photo.crop == .full ? .init(x: (1-x)/2, y: (1-y)/2, w: x, h: y) : .full
        }
    }
    public func chooseCollection(_ id: Int64?) {
        do {
            let filter = SearchFilter(minRating: 0, flag: nil, queued: nil, format: "", collection: id, keyword: "", order: .date, descending: true)
            let rows = try catalog?.search(filter: filter) ?? []
            membership = Set(rows.map(\.id))
            collectionID = id
        } catch { issue = error.localizedDescription }
    }
    public func createCollection(_ name: String) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            let id = try db.createCollection(name: name)
            collections = try db.collections()
            changeMembership(id, include: true)
            chooseCollection(id)
        } catch { issue = error.localizedDescription }
    }
    public func changeMembership(_ id: Int64, include: Bool) {
        do {
            for asset in selectedBatchIds {
                if let key = keys[asset] { try catalog?.membership(collection: id, id: key, include: include) }
            }
            selectedBatchIds.removeAll()
            chooseCollection(collectionID)
        } catch { issue = error.localizedDescription }
    }
    public var isCollageMode: Bool = false

    public let renderBridge: PikaRenderBridge

    public init(
        assets: [PhotoAsset] = PikaStore.sampleAssets,
        renderBridge: PikaRenderBridge = NativeRenderBridge(), catalogPath: String = ":memory:"
    ) {
        self.assets = assets
        self.renderBridge = renderBridge
        do {
            let db = try CatalogHandle(path: catalogPath)
            catalog = db
            var photos = assets
            if let text = try db.preference(name: "imports") {
                photos = try JSONDecoder().decode([PhotoAsset].self, from: Data(text.utf8)) + assets
            }
            self.assets = try photos.map(register)
            collections = try db.collections()
            if let text = try db.preference(name: "frame") {
                globalBorderSpec = try JSONDecoder().decode(BorderSpec.self, from: Data(text.utf8))
            }
            if let text = try db.preference(name: "overrides") {
                singleOverrides = try JSONDecoder().decode([String:BorderSpec].self, from: Data(text.utf8))
            }
        } catch { issue = error.localizedDescription }
    }

    public var palette: PikaPalette { PikaPalette.forMode(themeMode) }

    public var queuedAssets: [PhotoAsset] {
        assets.filter(\.queuedForExport)
    }

    public var filteredAssets: [PhotoAsset] {
        let assets = self.assets.filter { collectionID == nil || membership.contains(keys[$0.id] ?? "") }
        switch activeFilter {
        case .all: return assets
        case .picked: return assets.filter { $0.flag == .picked }
        case .fourStars: return assets.filter { $0.rating >= 4 }
        case .queued: return assets.filter(\.queuedForExport)
        case .rawPair: return assets.filter { $0.formatBadge.contains("RAW") }
        }
    }

    public func borderSpec(for assetId: String) -> BorderSpec {
        if let override = singleOverrides[assetId] {
            return override
        }
        return globalBorderSpec
    }

    public func updateBorderSpec(for assetId: String, mutate: (inout BorderSpec) -> Void) {
        if exportScope == .single {
            var current = singleOverrides[assetId] ?? globalBorderSpec
            mutate(&current)
            singleOverrides[assetId] = current
        } else {
            mutate(&globalBorderSpec)
        }
    }

    public func toggleQueue(for assetId: String) {
        guard let idx = assets.firstIndex(where: { $0.id == assetId }) else { return }
        edit(idx) { $0.queuedForExport.toggle() }
    }

    public func setRating(_ rating: Int, for assetId: String) {
        guard let idx = assets.firstIndex(where: { $0.id == assetId }) else { return }
        edit(idx) { $0.rating = max(0, min(5, rating)) }
    }

    public func setFlag(_ flag: AssetFlag, for assetId: String) {
        guard let idx = assets.firstIndex(where: { $0.id == assetId }) else { return }
        edit(idx) { $0.flag = ($0.flag == flag) ? .none : flag }
    }

    public func rotateCW90(for assetId: String) {
        guard let idx = assets.firstIndex(where: { $0.id == assetId }) else { return }
        edit(idx) { $0.rotateCW90() }
    }

    public func batchPickSelected() {
        for idx in assets.indices where selectedBatchIds.contains(assets[idx].id) {
            edit(idx) { $0.flag = .picked }
        }
    }

    public func batchAddSelectedToQueue() {
        for idx in assets.indices where selectedBatchIds.contains(assets[idx].id) {
            edit(idx) { $0.queuedForExport = true }
        }
        isMultiSelect = false
        selectedBatchIds.removeAll()
    }

    public static let sampleAssets: [PhotoAsset] = [
        PhotoAsset(
            id: "p1", localIdentifier: nil, title: "岚山渡月晨雾", filename: "L1002914.DNG",
            dateDay: "24", dateGroupLabel: "十月 · 京都岚山", formatBadge: "RAW+JPG",
            width: 960, height: 720, rotationDeg: 0, exifOriented: true, crop: .full,
            rating: 5, flag: .picked, queuedForExport: true, availability: .ready,
            exif: ExifSummary(camera: "LEICA M11", lens: "Summilux 35mm f/1.4", focalLength: "35mm", aperture: "f/1.4", shutter: "1/1000s", iso: "ISO 160"),
            previewHexTop: 0x3D2E2A, previewHexBottom: 0x171312
        ),
        PhotoAsset(
            id: "p2", localIdentifier: nil, title: "雪岭暮色回声", filename: "A0019284.3FR",
            dateDay: "24", dateGroupLabel: "十月 · 京都岚山", formatBadge: "RAW+JPG",
            width: 960, height: 720, rotationDeg: 0, exifOriented: true, crop: .full,
            rating: 5, flag: .picked, queuedForExport: true, availability: .ready,
            exif: ExifSummary(camera: "HASSELBLAD X2D 100C", lens: "XCD 55mm f/2.5V", focalLength: "55mm", aperture: "f/5.6", shutter: "1/500s", iso: "ISO 64"),
            previewHexTop: 0x4A637D, previewHexBottom: 0x1D252E
        ),
        PhotoAsset(
            id: "p3", localIdentifier: nil, title: "光影几何廊道", filename: "DSCF4821.RAF",
            dateDay: "24", dateGroupLabel: "十月 · 京都岚山", formatBadge: "RAW+JPG",
            width: 960, height: 720, rotationDeg: 0, exifOriented: true, crop: .full,
            rating: 4, flag: .picked, queuedForExport: true, availability: .ready,
            exif: ExifSummary(camera: "FUJIFILM GFX100 II", lens: "GF 45mm f/2.8", focalLength: "45mm", aperture: "f/4.0", shutter: "1/250s", iso: "ISO 200"),
            previewHexTop: 0x9C9387, previewHexBottom: 0x3A3733
        ),
        PhotoAsset(
            id: "p4", localIdentifier: nil, title: "蓝调礁石潮汐", filename: "IMG_9042.HEIC",
            dateDay: "18", dateGroupLabel: "十月 · 湘南海岸", formatBadge: "LIVE",
            width: 960, height: 720, rotationDeg: 0, exifOriented: true, crop: .full,
            rating: 4, flag: .none, queuedForExport: false, availability: .ready,
            exif: ExifSummary(camera: "FUJIFILM X100VI", lens: "Fujinon 23mm f/2", focalLength: "23mm", aperture: "f/2.8", shutter: "1/1600s", iso: "ISO 125"),
            previewHexTop: 0x2B4961, previewHexBottom: 0x111A24
        )
    ]
}

extension PikaStore {
    @MainActor public func receive(_ item: QuickFile, from client: QuickClient) async throws {
        guard let catalog else { throw StudioIssue.missing }
        let dir = URL.applicationSupportDirectory.appending(path: "PikaPhotos")
        let photo = try await Task.detached {
            let path = try client.receive(item: item, directory: dir.path, catalog: catalog)
            let file = URL(fileURLWithPath: path)
            guard let source = CGImageSourceCreateWithURL(file as CFURL, nil),
                  let info = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString:Any],
                  let w = info[kCGImagePropertyPixelWidth] as? Int, let h = info[kCGImagePropertyPixelHeight] as? Int
            else { throw StudioIssue.missing }
            let rotated = (info[kCGImagePropertyOrientation] as? Int ?? 1) >= 5
            let tiff = info[kCGImagePropertyTIFFDictionary] as? [CFString:Any]
            let model = tiff?[kCGImagePropertyTIFFModel] as? String
            return PhotoAsset(id: file.deletingPathExtension().lastPathComponent, localIdentifier: file.lastPathComponent,
                              title: item.name, filename: item.name, dateDay: Date.now.formatted(.dateTime.day()),
                              dateGroupLabel: "局域网快传", formatBadge: file.pathExtension.uppercased(),
                              width: rotated ? h : w, height: rotated ? w : h, rotationDeg: 0, exifOriented: false,
                              crop: .full, rating: 0, flag: .none, queuedForExport: false, availability: .ready,
                              exif: ExifSummary(make: tiff?[kCGImagePropertyTIFFMake] as? String,
                                                camera: model ?? "", lens: "", focalLength: "", aperture: "", shutter: "", iso: ""),
                              previewHexTop: 0x343434, previewHexBottom: 0x202020)
        }.value
        try addImported(photo)
        chooseCollection(nil)
        activeFilter = .all
    }
}
