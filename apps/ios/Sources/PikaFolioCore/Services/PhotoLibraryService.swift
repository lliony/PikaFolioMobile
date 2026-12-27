import Foundation
#if canImport(Photos)
import Photos
#endif

public enum PhotoAuthorizationState: String, Sendable {
    case notDetermined
    case authorized
    case limited
    case denied
}

/// PhotoKit 系统相册抽象层：显式区分完整授权、有限授权与拒绝态，绝不因撤权清空本地 SQLite 编辑
public protocol PhotoLibraryServicing: Sendable {
    func currentAuthorization() -> PhotoAuthorizationState
    func requestAuthorization() async -> PhotoAuthorizationState
}

public struct SystemPhotoLibraryService: PhotoLibraryServicing {
    public init() {}

    public func currentAuthorization() -> PhotoAuthorizationState {
        #if canImport(Photos)
        return mapStatus(PHPhotoLibrary.authorizationStatus(for: .readWrite))
        #else
        return .authorized
        #endif
    }

    public func requestAuthorization() async -> PhotoAuthorizationState {
        #if canImport(Photos)
        let status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        return mapStatus(status)
        #else
        return .authorized
        #endif
    }

    #if canImport(Photos)
    private func mapStatus(_ status: PHAuthorizationStatus) -> PhotoAuthorizationState {
        switch status {
        case .authorized: return .authorized
        case .limited: return .limited
        case .notDetermined: return .notDetermined
        case .denied, .restricted: return .denied
        @unknown default: return .denied
        }
    }
    #endif
}
