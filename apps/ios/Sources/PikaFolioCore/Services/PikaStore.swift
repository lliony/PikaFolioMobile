import ImageIO
import Foundation
import Observation
import PikaNative
#if canImport(UIKit)
import UIKit
#endif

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
    public var systemSource = false { didSet { scheduleDraft() } }
    public var sourceAssets: [PhotoAsset] { assets.filter { ($0.systemID != nil) == systemSource } }
    public var keyword = ""
    public var order: OrderBy = .date
    public var descending = true
    public var tags: [Album] = []
    public var tagIDs = Set<Int64>()
    public var presets: [SavedPreset] = []
    public var activeFilter: GalleryFilter = .all
    public var isMultiSelect: Bool = false
    public var selectedBatchIds: Set<String> = []

    public var viewerAssetId: String?
    public var globalBorderSpec: BorderSpec = .default { didSet { scheduleDraft() } }
    public var singleOverrides: [String: BorderSpec] = [:] { didSet { scheduleDraft() } }
    public var output = StudioOutputSettings() { didSet { scheduleDraft() } }
    @ObservationIgnored private var pendingDraft: Task<Void,Never>?
    @ObservationIgnored private var restoring = true
    private var queueOrder: [String] = []

    private func scheduleDraft() {
        guard !restoring else { return }
        pendingDraft?.cancel()
        pendingDraft = Task { @MainActor [weak self] in
            do { try await Task.sleep(for: .milliseconds(300)) } catch { return }
            self?.flushDraft()
        }
    }

    public func flushDraft() {
        guard pendingDraft != nil, let catalog else { return }
        pendingDraft?.cancel()
        pendingDraft = nil
        let draft = StudioDraft(system: systemSource, queue: queuedAssets.map(\.id),
            collage: isCollageMode, layout: collageLayout, vertical: vertical, order: collageOrder,
            turns: turns, layers: layerEdits.mapValues(DraftLayer.init), frame: globalBorderSpec,
            overrides: singleOverrides, output: output)
        do {
            let data = try JSONEncoder().encode(draft)
            try catalog.saveStudioDraft(draft: String(decoding: data, as: UTF8.self))
        } catch { issue = "草稿保存失败，" + error.localizedDescription }
    }

    public func resetDraft() {
        guard let catalog else { return }
        do {
            // 防止清空草稿后重新载入 v2 的旧边框。
            try catalog.savePreference(name: "frame", value: String(decoding: JSONEncoder().encode(BorderSpec.default), as: UTF8.self))
            try catalog.savePreference(name: "overrides", value: "{}")
            try catalog.clearStudioDraft()
            restoring = true
            pendingDraft?.cancel()
            pendingDraft = nil
            globalBorderSpec = .default
            singleOverrides = [:]
            isCollageMode = false
            collageLayout = .grid
            exportScope = .global
            vertical = false
            queueOrder = []
            collageOrder = []
            turns = [:]
            layerEdits = [:]
            output = StudioOutputSettings()
            restoring = false
        } catch { issue = error.localizedDescription }
    }
    public var exportScope: ExportScope = .global
    public var collageLayout: CollageLayout = .grid { didSet { scheduleDraft() } }
    public var vertical = false { didSet { scheduleDraft() } }
    public var collections: [Album] = []
    public var collectionID: Int64?
    public var issue: String?
    private var membership: Set<String> = []
    private var tagged: Set<String> = []
    private var keys: [String:String] = [:]
    public private(set) var catalog: CatalogHandle?
    public private(set) var usage: UsageHandle?
    public var usageStatus: UsageStatus?
    @ObservationIgnored private var usageEpoch = 0
    @ObservationIgnored private var toneMarkedKeys = Set<String>()
    public var quickClient: QuickClient?
    public var online = false
    public var transferring = false
    public var sendIDs = Set<String>()
    public var failedDownloads: [QuickFile] = []
    public var failedUploads = Set<String>()
    public var delivery: Delivery = .original
    public var timeline = true
    public var fill = true
    public var columns = 2
    public var collapse = true
    public var hideRejected = false
    public var camera = ""
    public var lens = ""
    public var kind = "all"
    public var expanded = Set<String>()
    public func resetFilters() {
        camera = ""; lens = ""; kind = "all"; hideRejected = false
        activeFilter = .all; filterTags([]); chooseCollection(nil); keyword = ""
    }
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
    private var collageOrder: [String] = [] { didSet { scheduleDraft() } }
    private var turns: [String: Int] = [:] { didSet { scheduleDraft() } }
    public var layerEdits: [Int: Layer] = [:] { didSet { scheduleDraft() } }

    public var collageAssets: [PhotoAsset] {
        let queued = queuedAssets
        let order = collageOrder.filter { id in queued.contains { $0.id == id } }
        let sorted = order.compactMap { id in queued.first { $0.id == id } } + queued.filter { !order.contains($0.id) }
        return sorted.map { asset in
            var copy = asset
            for _ in 0..<(turns[asset.id] ?? 0) { copy.rotateCW90() }
            return copy
        }
    }

    public func rotateCell(_ id: String) { turns[id] = ((turns[id] ?? 0) + 1) % 4 }

    public func swapCells(_ a: Int, _ b: Int) {
        var ids = collageAssets.map(\.id)
        guard ids.indices.contains(a), ids.indices.contains(b) else { return }
        ids.swapAt(a, b)
        collageOrder = ids
    }

    public func layer(_ index: Int) -> Layer {
        let cols = max(1, Int(ceil(sqrt(Double(queuedAssets.count)))))
        return layerEdits[index] ?? Layer(x: (Double(index % cols) + 0.5) / Double(cols),
                                          y: (Double(index / cols) + 0.5) / Double(cols),
                                          scale: 0.92 / Double(cols), degrees: 0)
    }

    public func work() -> [StudioTask] {
        if isCollageMode {
            let photos = collageAssets
            return [StudioTask(assets: photos, border: globalBorderSpec, layout: layout,
                               layers: layout == .freeform ? photos.indices.map(layer) : nil)]
        }
        return queuedAssets.map { StudioTask(assets: [$0], border: borderSpec(for: $0.id), layout: nil) }
    }
    public static func anonymousDeviceModel() -> String? {
        var info = utsname()
        guard uname(&info) == 0 else { return nil }
        let capacity = MemoryLayout.size(ofValue: info.machine)
        let value = withUnsafePointer(to: &info.machine) {
            $0.withMemoryRebound(to: CChar.self, capacity: capacity) {
                String(cString: $0)
            }
        }.trimmingCharacters(in: .whitespacesAndNewlines)
        return value.isEmpty ? nil : value
    }

    public static func anonymousOSVersion() -> String? {
        #if os(iOS) && canImport(UIKit)
        let version: String = if Thread.isMainThread {
            MainActor.assumeIsolated { UIDevice.current.systemVersion }
        } else {
            DispatchQueue.main.sync {
                MainActor.assumeIsolated { UIDevice.current.systemVersion }
            }
        }
        let trimmed = version.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : "iOS " + trimmed
        #else
        let v = ProcessInfo.processInfo.operatingSystemVersion
        return "macOS \(v.majorVersion).\(v.minorVersion)"
        #endif
    }

    public static func live() -> PikaStore {
        let dir = URL.applicationSupportDirectory
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let usage = try? UsageHandle(
                storagePath: dir.appending(path: "usage.json").path,
                platform: .ios,
                device: anonymousDeviceModel(),
                osVersion: anonymousOSVersion()
            )
            return PikaStore(catalogPath: dir.appending(path: "pika.sqlite").path, usage: usage)
        } catch {
            let store = PikaStore()
            store.issue = error.localizedDescription
            return store
        }
    }

    @discardableResult
    public func refreshUsageStatus() -> UsageStatus? {
        guard let usage else { return nil }
        do {
            let next = try usage.status()
            applyUsageStatus(next)
            return next
        } catch {
            return usageStatus
        }
    }

    public func configureUsage(basic: Bool, features: Bool) {
        guard let usage else { return }
        do {
            let next = try usage.configure(basic: basic, features: features)
            applyUsageStatus(next)
        } catch { issue = "无法更新统计设置，请稍后重试" }
    }

    public func deleteUsageData() {
        guard let usage else { return }
        do {
            let next = try usage.requestDelete()
            applyUsageStatus(next)
        } catch { issue = "无法提交删除请求，请稍后重试" }
    }

    public func markUsageReady() {
        guard let usage else { return }
        if let next = try? usage.markReady() { applyUsageStatus(next) }
    }

    public func markUsageActive() {
        guard let usage else { return }
        if let next = try? usage.markActive() { applyUsageStatus(next) }
    }

    public func flushUsage() {
        usage?.flush()
    }

    public func markUsageFeature(_ feature: UsageFeature, category: String? = nil) {
        guard let usage, usageStatus?.features == true else { return }
        if let next = try? usage.markFeature(feature: feature, category: category) {
            applyUsageStatus(next)
        }
    }

    public func markToneUsed(for key: String) {
        guard usageStatus?.features == true else { return }
        let token = "\(usageEpoch):\(key)"
        guard toneMarkedKeys.insert(token).inserted else { return }
        markUsageFeature(.tone)
    }

    public func resetToneUsageSession(for key: String? = nil) {
        if let key { toneMarkedKeys.remove("\(usageEpoch):\(key)") }
        else { toneMarkedKeys.removeAll() }
    }

    private func applyUsageStatus(_ next: UsageStatus) {
        if usageStatus?.basic != next.basic || usageStatus?.features != next.features {
            usageEpoch += 1
            toneMarkedKeys.removeAll()
        }
        usageStatus = next
    }
    private func register(_ asset: PhotoAsset) throws -> PhotoAsset {
        var photo = asset
        guard let db = catalog else { throw StudioIssue.missing }
        let row = try db.upsert(sourceId: asset.systemID ?? asset.localIdentifier.map { "file:" + $0 } ?? "sample:" + asset.id,
                                filename: asset.filename, takenAt: asset.takenAt ?? Int64(asset.dateDay) ?? 0, initial: asset.nativeEdits)
        keys[asset.id] = row.id
        photo.restore(row.edits)
        photo.filename = row.filename
        photo.dhash = row.dhash ?? photo.dhash
        try db.setMetadata(id: row.id, camera: photo.exif.camera, lens: photo.exif.lens, kind: photo.kind, dhash: photo.dhash)
        return photo
    }
    public func addImported(_ photo: PhotoAsset) throws {
        let item = try register(photo)
        let list = [item] + assets
        let data = try JSONEncoder().encode(list.filter { $0.localIdentifier != nil })
        try catalog?.savePreference(name: "imports", value: String(decoding: data, as: UTF8.self))
        assets = list
    }
    @discardableResult
    private func edit(_ index: Int, _ change: (inout PhotoAsset) -> Void) -> Bool {
        var photo = assets[index]
        change(&photo)
        do {
            guard let key = keys[photo.id], let db = catalog else { throw StudioIssue.missing }
            photo.restore(try db.saveEdits(id: key, edits: photo.nativeEdits))
            if assets[index].queuedForExport != photo.queuedForExport { scheduleDraft() }
            assets[index] = photo
            return true
        } catch {
            issue = error.localizedDescription
            return false
        }
    }
    public func toggleCrop(for id: String) {
        setCrop(assets.first { $0.id == id }?.crop == .full ? .square : .original, for: id)
    }
    public func setCrop(_ ratio: CropRatio, for id: String) {
        guard let i = assets.firstIndex(where: { $0.id == id }) else { return }
        let before = assets[i].crop
        let next = assets[i].centerCrop(ratio)
        if edit(i, { $0.crop = next }), before != next {
            markUsageFeature(.crop)
        }
    }
    public func filterTags(_ ids: Set<Int64>) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            let filter = SearchFilter(minRating: 0, flag: nil, queued: nil, format: "", collection: nil,
                                      keyword: "", tags: Array(ids), order: .date, descending: true)
            tagged = ids.isEmpty ? [] : Set(try db.search(filter: filter).map(\.id))
            tagIDs = ids
        } catch { issue = error.localizedDescription }
    }
    public func createTag(_ name: String) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            _ = try db.createTag(name: name)
            tags = try db.tags(asset: nil)
        } catch { issue = "无法新建标签，请检查名称是否重复" }
    }
    public func deleteTag(_ id: Int64) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            try db.deleteTag(id: id)
            tags = try db.tags(asset: nil)
            filterTags(tagIDs.subtracting([id]))
        } catch { issue = error.localizedDescription }
    }
    public func tagBatch(_ tag: Int64, include: Bool) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            let ids = selectedBatchIds.compactMap { keys[$0] }
            guard ids.count == selectedBatchIds.count else { throw StudioIssue.missing }
            try db.tagAssets(tag: tag, ids: ids, include: include)
            filterTags(tagIDs)
            selectedBatchIds.removeAll()
            isMultiSelect = false
        } catch { issue = error.localizedDescription }
    }
    public func savePreset(_ name: String, for id: String) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            let data = try JSONEncoder().encode(borderSpec(for: id))
            _ = try db.savePreset(name: name, spec: String(decoding: data, as: UTF8.self))
            presets = try db.listPresets()
        } catch { issue = error.localizedDescription }
    }
    public func applyPreset(_ item: SavedPreset, for id: String) {
        do {
            let spec = try JSONDecoder().decode(BorderSpec.self, from: Data(item.spec.utf8))
            if exportScope == .global { singleOverrides.removeValue(forKey: id) }
            updateBorderSpec(for: id) { $0 = spec }
        } catch { issue = error.localizedDescription }
    }
    public func deletePreset(_ id: Int64) {
        do {
            guard let db = catalog else { throw StudioIssue.missing }
            try db.deletePreset(id: id)
            presets = try db.listPresets()
        } catch { issue = error.localizedDescription }
    }
    @MainActor public func loadSystemPhotos() async {
        guard let db = catalog else { return }
        do {
            let fetch = Task.detached { try SystemPhotoLibraryService.photos(db) }
            let photos = try await withTaskCancellationHandler {
                try await fetch.value
            } onCancel: { fetch.cancel() }
            try Task.checkCancellation()
            guard systemSource else { return }
            assets.removeAll { $0.systemID != nil }
            for (photo,key) in photos { keys[photo.id] = key }
            assets += photos.map { $0.0 }
            selectedBatchIds.formIntersection(sourceAssets.map(\.id))
        } catch is CancellationError { }
        catch { issue = error.localizedDescription }
    }
    public func chooseCollection(_ id: Int64?) {
        guard let id else {
            membership.removeAll()
            collectionID = nil
            return
        }
        do {
            let filter = SearchFilter(minRating: 0, flag: nil, queued: nil, format: "", collection: id, keyword: "", tags: [], order: .date, descending: true)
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
    public var isCollageMode: Bool = false { didSet { scheduleDraft() } }

    public let renderBridge: PikaRenderBridge

    public init(
        assets: [PhotoAsset] = PikaStore.sampleAssets,
        renderBridge: PikaRenderBridge = NativeRenderBridge(),
        catalogPath: String = ":memory:",
        usage: UsageHandle? = nil
    ) {
        self.assets = assets
        self.renderBridge = renderBridge
        self.usage = usage
        self.usageStatus = try? usage?.status()
        defer { restoring = false }
        do {
            let db = try CatalogHandle(path: catalogPath)
            catalog = db
            var photos = assets
            if let text = try db.preference(name: "imports") {
                photos = try JSONDecoder().decode([PhotoAsset].self, from: Data(text.utf8)) + assets
            }
            self.assets = try photos.map(register)
            collections = try db.collections()
            tags = try db.tags(asset: nil)
            presets = try db.listPresets()
            if let text = try db.loadStudioDraft() {
                let draft = try JSONDecoder().decode(StudioDraft.self, from: Data(text.utf8))
                systemSource = draft.system
                queueOrder = draft.queue
                isCollageMode = draft.collage
                collageLayout = draft.layout
                vertical = draft.vertical
                collageOrder = NSOrderedSet(array: draft.order).array as? [String] ?? []
                turns = draft.turns.mapValues { max(0,$0 % 4) }
                layerEdits = draft.layers.mapValues(\.layer)
                globalBorderSpec = draft.frame
                singleOverrides = draft.overrides
                output = draft.output
                return
            }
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
        let queued = sourceAssets.filter { $0.queuedForExport && $0.video != true }
        guard !queueOrder.isEmpty else { return queued }
        // 图库中即时保存的入队标记优先，草稿只恢复仍可访问的顺序。
        var available = Dictionary(queued.map { ($0.id, $0) }, uniquingKeysWith: { first,_ in first })
        let ordered = queueOrder.compactMap { available.removeValue(forKey: $0) }
        return ordered + queued.filter { available[$0.id] != nil }
    }

    public var filteredAssets: [PhotoAsset] {
        let query = keyword.trimmingCharacters(in: .whitespacesAndNewlines)
        let assets = sourceAssets.filter { photo in
            let key = keys[photo.id] ?? ""
            return (!hideRejected || photo.flag != .rejected)
                && (camera.isEmpty || photo.exif.camera == camera)
                && (lens.isEmpty || photo.exif.lens == lens)
                && (kind == "all" || photo.kind == kind)
                && (collectionID == nil || membership.contains(key)) && (tagIDs.isEmpty || tagged.contains(key))
                && (query.isEmpty || [photo.title,photo.filename,photo.exif.camera,photo.dateGroupLabel].contains { $0.localizedCaseInsensitiveContains(query) })
        }.sorted { a,b in
            let (lhs,rhs) = descending ? (b,a) : (a,b)
            switch order {
            case .date: return (lhs.takenAt ?? Int64(lhs.dateDay) ?? 0) < (rhs.takenAt ?? Int64(rhs.dateDay) ?? 0)
            case .rating: return lhs.rating < rhs.rating
            case .name: return lhs.filename.localizedStandardCompare(rhs.filename) == .orderedAscending
            }
        }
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
        let clamped = max(0, min(5, rating))
        let before = assets[idx].rating
        if edit(idx, { $0.rating = clamped }), before != clamped {
            markUsageFeature(.rate)
        }
    }

    public func batchSetRating(_ rating: Int) {
        let clamped = max(0, min(5, rating))
        var changed = false
        for idx in assets.indices where selectedBatchIds.contains(assets[idx].id) {
            let before = assets[idx].rating
            if edit(idx, { $0.rating = clamped }), before != clamped {
                changed = true
            }
        }
        if changed { markUsageFeature(.rate) }
    }

    public func setFlag(_ flag: AssetFlag, for assetId: String) {
        guard let idx = assets.firstIndex(where: { $0.id == assetId }) else { return }
        let before = assets[idx].flag
        let next: AssetFlag = (before == flag) ? .none : flag
        if edit(idx, { $0.flag = next }), before != next {
            markUsageFeature(.rate)
        }
    }

    public func rotateCW90(for assetId: String) {
        guard let idx = assets.firstIndex(where: { $0.id == assetId }) else { return }
        edit(idx) { $0.rotateCW90() }
    }

    public func batchPickSelected() {
        var changed = false
        for idx in assets.indices where selectedBatchIds.contains(assets[idx].id) {
            let before = assets[idx].flag
            if edit(idx, { $0.flag = .picked }), before != .picked {
                changed = true
            }
        }
        if changed { markUsageFeature(.rate) }
    }

    public func batchAddSelectedToQueue() {
        for idx in assets.indices where selectedBatchIds.contains(assets[idx].id) {
            if assets[idx].video != true { edit(idx) { $0.queuedForExport = true } }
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
            let exif = info[kCGImagePropertyExifDictionary] as? [CFString:Any]
            let model = tiff?[kCGImagePropertyTIFFModel] as? String
            return PhotoAsset(id: file.deletingPathExtension().lastPathComponent, localIdentifier: file.lastPathComponent, takenAt: Int64(Date.now.timeIntervalSince1970),
                              title: item.name, filename: item.name, dateDay: Date.now.formatted(.dateTime.day()),
                              dateGroupLabel: "局域网快传", formatBadge: file.pathExtension.uppercased(),
                              width: rotated ? h : w, height: rotated ? w : h, rotationDeg: 0, exifOriented: false,
                              crop: .full, rating: 0, flag: .none, queuedForExport: false, availability: .ready,
                              exif: ExifSummary(make: tiff?[kCGImagePropertyTIFFMake] as? String,
                                                camera: model ?? "", lens: exif?[kCGImagePropertyExifLensModel] as? String ?? "", focalLength: "", aperture: "", shutter: "", iso: ""),
                              previewHexTop: 0x343434, previewHexBottom: 0x202020)
        }.value
        try addImported(photo)
        collections = try catalog.collections()
        resetFilters()
        systemSource = false
        selectedBatchIds.removeAll()
    }
}

extension PikaStore {
    @MainActor public func indexLocalPhotos() async {
        guard let catalog else { return }
        let pending = assets.filter { $0.systemID == nil && $0.dhash == nil }
        for photo in pending {
            guard !Task.isCancelled else { return }
            let hash = await Task.detached { photo.thumbnailHash() }.value
            guard let hash, let key = keys[photo.id], let index = assets.firstIndex(where: { $0.id == photo.id }) else { continue }
            do {
                try catalog.setMetadata(id: key, camera: photo.exif.camera, lens: photo.exif.lens, kind: photo.kind, dhash: hash)
                assets[index].dhash = hash
            } catch { issue = error.localizedDescription }
        }
    }

    public var selectedPhotos: [PhotoAsset] { filteredAssets.filter { selectedBatchIds.contains($0.id) } }
    public func rename(_ template: String) {
        do {
            guard let catalog else { throw StudioIssue.missing }
            let selected = selectedPhotos
            let ids = selected.compactMap { keys[$0.id] }
            guard ids.count == selected.count else { throw StudioIssue.missing }
            let names = try catalog.batchRename(ids: ids, template: template)
            let renamed = Dictionary(uniqueKeysWithValues: zip(selected.map(\.id),names))
            for index in assets.indices {
                if let name = renamed[assets[index].id] { assets[index].filename = name }
            }
            selectedBatchIds.removeAll()
        } catch { issue = "无法重命名，请检查模板、文件名长度与占位符" }
    }
    public func removeImports() {
        let ids = Set(selectedPhotos.filter { $0.localIdentifier != nil }.map(\.id))
        let remaining = assets.filter { !ids.contains($0.id) }
        do {
            guard let catalog else { throw StudioIssue.missing }
            let data = try JSONEncoder().encode(remaining.filter { $0.localIdentifier != nil })
            try catalog.savePreference(name: "imports", value: String(decoding: data, as: UTF8.self))
            assets = remaining
            sendIDs.subtract(ids)
            selectedBatchIds.removeAll()
            isMultiSelect = false
        } catch { issue = error.localizedDescription }
    }
}
