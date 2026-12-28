import Foundation

public enum PreviewCache {
    public static var directory: URL { FileManager.default.temporaryDirectory.appending(path: "PikaPreviews") }

    public static var exports: URL { FileManager.default.temporaryDirectory.appending(path: "PikaTempExports") }
    public static func clear() throws -> Int64 { try clear(directory) + clear(exports) }

    static func clear(_ root: URL) throws -> Int64 {
        let manager = FileManager.default
        guard manager.fileExists(atPath: root.path) else { return 0 }
        guard let files = manager.enumerator(at: root, includingPropertiesForKeys: [.fileSizeKey,.isRegularFileKey])
        else { throw CocoaError(.fileReadUnknown) }
        var bytes: Int64 = 0
        for case let url as URL in files {
            let values = try url.resourceValues(forKeys: [.isRegularFileKey,.fileSizeKey])
            if values.isRegularFile == true { bytes += Int64(values.fileSize ?? 0) }
        }
        try manager.removeItem(at: root)
        return bytes
    }
}
