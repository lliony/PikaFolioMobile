import SwiftUI

#if os(iOS)
@main
public struct PikaFolioMobileApp: App {
    public init() {}

    public var body: some Scene {
        WindowGroup {
            MainTabView()
        }
    }
}
#endif
