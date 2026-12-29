import SwiftUI
import PikaFolioCore

public enum MainTab: Hashable {
    case gallery
    case color
    case export
    case settings
}

public struct MainTabView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var store = PikaStore.live()
    @State private var selectedTab: MainTab = .gallery
    @State private var presentedViewerId: String?
    @Environment(\.scenePhase) private var phase
    @State private var devices = DeviceLibrary()
    @Namespace private var tabAnim

    public init() {}

    public var body: some View {
        let p = store.palette

        ZStack(alignment: .bottom) {
            Group {
                switch selectedTab {
                case .gallery:
                    GalleryView(store: store) { id in
                        presentedViewerId = id
                    }
                case .settings:
                    SettingsView(store: store)
                case .color:
                    if store.queuedAssets.isEmpty {
                        Button("队列为空 · 前往图库选片") { selectedTab = .gallery }.tint(p.accent)
                    } else { ExportStudioView(store: store, colorOnly: true, onGoGallery: { selectedTab = .gallery }) }
                case .export:
                    if store.queuedAssets.isEmpty {
                        Button("队列为空 · 前往图库选片") { selectedTab = .gallery }.tint(p.accent)
                    } else { ExportStudioView(store: store, colorOnly: false, onGoGallery: { selectedTab = .gallery }) }
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .allowsHitTesting(devices.focus == nil)
            .accessibilityHidden(devices.focus != nil)
            if let focus = devices.focus {
                DeviceLibraryView(p: p, focus: focus)
            } else if presentedViewerId == nil && !(selectedTab == .gallery && store.isMultiSelect) {
                HStack(spacing: 2) {
                    tabButton(.gallery, title: "图库", icon: "photo.on.rectangle.angled", badge: nil, palette: p)
                    tabButton(.color, title: "调色", icon: "slider.horizontal.3", badge: nil, palette: p)
                    tabButton(.export, title: "导出", icon: "rectangle.inset.filled", badge: store.queuedAssets.count, palette: p)
                    tabButton(.settings, title: "设置", icon: "gearshape", badge: nil, palette: p)
                }
                .padding(5)
                .frame(height: 54)
                .background(
                    Capsule()
                        .fill(p.surface.opacity(0.94))
                        .overlay(Capsule().strokeBorder(p.hairline, lineWidth: 1))
                        .shadow(color: Color.black.opacity(p.mode == .dark ? 0.44 : 0.10), radius: 22, y: 8)
                )
                .frame(maxWidth: 420)
                .padding(.horizontal, 10)
                .padding(.bottom, 10)
            }
        }
        .environment(devices)
        .task {
            store.markUsageReady()
            await devices.reload()
        }
        .onChange(of: phase) { _, value in
            if value == .active {
                store.markUsageActive()
            } else {
                store.flushDraft()
                store.flushUsage()
            }
        }
        .alert("画册操作失败", isPresented: Binding(get: { store.issue != nil }, set: { _ in store.issue = nil })) {
            Button("关闭") { store.issue = nil }
        } message: { Text(store.issue ?? "") }
        .preferredColorScheme(store.themeMode == .dark ? .dark : .light)
        #if os(iOS)
        .fullScreenCover(item: Binding(
            get: { presentedViewerId.map { ViewerItem(id: $0) } },
            set: { presentedViewerId = $0?.id }
        )) { item in
            ViewerView(store: store, initialAssetId: item.id) {
                presentedViewerId = nil
            }
        }
        #else
        .sheet(item: Binding(
            get: { presentedViewerId.map { ViewerItem(id: $0) } },
            set: { presentedViewerId = $0?.id }
        )) { item in
            ViewerView(store: store, initialAssetId: item.id) {
                presentedViewerId = nil
            }
        }
        #endif
    }

    private func tabButton(_ tab: MainTab, title: String, icon: String, badge: Int?, palette p: PikaPalette) -> some View {
        let active = selectedTab == tab
        return Button {
            withAnimation(reduceMotion ? nil : .spring(response: 0.36, dampingFraction: 0.76)) {
                selectedTab = tab
            }
        } label: {
            HStack(spacing: 3) {
                Image(systemName: icon)
                    .font(.system(size: 14, weight: .semibold))
                Text(title)
                    .font(.system(size: 13, weight: active ? .bold : .medium))
                if let badge {
                    Text(badge > 99 ? "99+" : "\(badge)")
                        .font(.system(size: 10.5, weight: .bold, design: .monospaced))
                        .foregroundStyle(p.accentText)
                        .padding(.horizontal, 3)
                        .frame(minWidth: 20, minHeight: 20)
                        .fixedSize()
                        .background(Capsule().fill(p.accent))
                }
            }
            .lineLimit(1).minimumScaleFactor(0.8)
            .foregroundStyle(active ? p.accent : p.textSub)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background {
                if active {
                    Capsule()
                        .fill(p.accentSoft)
                        .matchedGeometryEffect(id: "pika_tab_pill", in: tabAnim)
                }
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(title + (badge.map { "，队列 \($0) 张" } ?? ""))
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}

private struct ViewerItem: Identifiable {
    let id: String
}
