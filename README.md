# PikaFolio Mobile

PikaFolio 移动端（iOS & Android 同仓库）——面向摄影师的移动图库选片、暗房查焦与博物馆级摄影边框/拼图导出工作台。

## 技术路线（方案 A）

- **iOS**：SwiftUI + PhotoKit + CoreGraphics / Metal（[apps/ios](apps/ios)）
- **Android**：Jetpack Compose + MediaStore + Canvas / Hardware Bitmap（[apps/android](apps/android)）
- **共享核心**：Rust Workspace + UniFFI（[crates/](crates)），统一承载领域契约、SQLite 选片与配对、14 款边框与 7 大拼图几何渲染（`RenderPlan`）以及有界内存导出引擎。

## 核心文档

- [移动端架构与实施方案](docs/MOBILE_ARCHITECTURE_PLAN.md)
- [移动端 UI 与交互设计规范（策展装裱画册）](docs/MOBILE_UI_SPEC.md)
- [定稿可交互设计原型（离线单文件）](design-demos/curatorial-studio-final.offline.html)

## 目录结构

```text
PikaFolioMobile/
├── apps/
│   ├── ios/              # iOS SwiftUI 应用
│   └── android/          # Android Jetpack Compose 应用
├── crates/
│   ├── domain/           # 版本化领域模型、BorderSpec、RenderPlan、能力矩阵
│   ├── catalog/          # SQLite 索引、选片、配对、连拍 dHash、筛选排序
│   ├── render/           # 边框与拼图几何/像素合成引擎
│   ├── export/           # 编码、ICC 色彩管理、队列任务与重试
│   └── ffi/              # UniFFI 跨端绑定唯一出口
├── docs/                 # 架构方案与 UI/交互设计规范
├── assets/               # 字体、品牌矢量标、边框素材
├── fixtures/             # 规格样本与双端一致黄金样图
└── tools/bindings/       # Swift / Kotlin UniFFI 绑定生成脚本
```
