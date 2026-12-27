---
id: ADR-0001
title: 原生双端 UI 共享 Rust 核心（UniFFI）
status: active
updated: 2026-12-27
---

# ADR-0001：原生双端 UI 共享 Rust 核心（UniFFI）

## 背景
PikaFolio Mobile 需要同时交付 iOS 与 Android，并复刻桌面端图库选片、64 位 dHash 连拍、非破坏性旋转裁切、14 款摄影边框、7 类拼图、Display P3 / Adobe RGB 色彩管理、Live Photo / Motion Photo 以及局域网快传能力。跨端方案需在系统相册生命周期、广色域、大图内存与双端像素一致性之间取得平衡。

## 决策
采用 **SwiftUI（iOS）+ Jetpack Compose（Android）+ 共享 Rust Workspace（经由 UniFFI 生成 Swift / Kotlin 强类型绑定）** 的方案，而不是 Flutter 或 React Native / Tauri Mobile。

- 系统权限（iOS `PHPhotoLibrary` 有限授权与 `pairedVideo`、Android `MediaStore` / `FileProvider`）、原生手势、mDNS 发现与系统分享由双端原生层直接掌控。
- 目录数据库（SQLite WAL）、渲染几何（`RenderPlan`）、像素合成、D65 广色域转换、编码导出与 PikaSync 协议统一沉淀在 `crates/{domain,catalog,render,export,ffi}` 中。
- UniFFI 只传递规格、令牌与轻量状态，像素数据走本地文件或受控缓冲。

## 影响
- **正面**：消除双端算法漂移，单图与拼图跨语言输出可逐字节验证一致；零 FFmpeg 子进程与零 WebView 大图内存开销。
- **代价**：双端需分别维护 SwiftUI 与 Compose 视图代码，且每次修改 FFI 需运行 `tools/bindings/generate_bindings.sh` 重新生成绑定。
