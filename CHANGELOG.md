# Changelog

本文件遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) 风格与 [SemVer](https://semver.org/) 版本规范。

## [1.0.0] - 2026-12-27

### Added
- **Rust 共享内核（`crates/{domain,catalog,render,export,ffi}`）**：
  - SQLite WAL 目录持久化（v1 → v2 → v3 平滑迁移），支持虚拟集合、标签、搜索排序、64 位 dHash 连拍分组、边框预设、30 条快传历史与跨重启工作台草稿。
  - 单源 `RenderPlan` 与像素合成引擎：14 款单图边框、7 类拼图布局、4 种信息条版式、5 种水印 × 15 方位、7 相机品牌矢量标、中文字形回退与 D65 线性矩阵广色域转换（sRGB / Display P3 / Adobe RGB）。
  - 多格式导出（JPG / PNG / WebP / 净图 16-bit TIFF）、EXIF 保留或剥离、Apple Live Photo / Android Motion Photo 支持、批量暂停继续与失败逐项重试、PikaSync 局域网快传协议与白名单脱敏诊断。
- **iOS 客户端（`apps/ios/`）**：SwiftUI 五屏界面（画册图库、暗房查焦、装裱工作台、局域网快传、设置诊断）、方向三「策展装裱画册」明暗双主题、PhotoKit 原生接入与有限授权、Vision 破框蒙版、NWBrowser mDNS 发现、`UIActivityViewController` 系统分享与无障碍适配。
- **Android 客户端（`apps/android/`）**：Jetpack Compose 五屏界面（禁用系统 Dynamic Color）、MediaStore 读写与 Android 14+ 部分授权、NsdManager 局域网发现、`FileProvider` 系统分享、Release R8/ProGuard 规则与环境变量 Keystore 签名支持。
- **微信小程序端（`apps/miniprogram/`）**：独立纯 TypeScript 核心 + Canvas 2D 渲染（对齐 14 款边框、7 类拼图、方向三明暗双主题与悬浮 2-Tab 岛）、纯 TS JPEG APP1 EXIF 写回器、`wx.showShareImageMenu` 原生分享与预览回退、跨重启草稿与批量逻辑重命名（主包 `< 410 KB`）。
- **工程与持续集成**：GitHub Actions 4 项并行门禁（`rust-core` / `ios-swift` / `android-apk` / `miniprogram`）及项目文档治理标准与校验器。

### Fixed
- iOS 链接系统 `/usr/lib/libsqlite3.dylib` 消除内置 SQLite 引入的 `_statfs`/`_fstatfs` 符号，并精简 `PrivacyInfo.xcprivacy` 与同步 Bonjour 声明。
- 修复小程序快传退出配对后的迟到响应竞态、拼图 24 MP 位图预算与损坏草稿容错、持久化失败回滚。
