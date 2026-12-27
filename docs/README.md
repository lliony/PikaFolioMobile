# 文档索引

## 按意图导航

| 我想… | 看这里 |
| --- | --- |
| 快速上手、本地构建与 CI 概览 | [README.md](../README.md) |
| 查看 AI 协作规则、命令与禁区 | [AGENTS.md](../AGENTS.md) |
| 理解全局分层架构、依赖规则与数据流 | [ARCHITECTURE.md](../ARCHITECTURE.md) |
| 查阅版本变更记录 | [CHANGELOG.md](../CHANGELOG.md) |
| 查阅初始移动端架构方案与分期路线 | [MOBILE_ARCHITECTURE_PLAN.md](MOBILE_ARCHITECTURE_PLAN.md) |
| 查阅方向三「策展装裱画册」UI 与弧度规范 | [MOBILE_UI_SPEC.md](MOBILE_UI_SPEC.md) |
| 查看定稿可交互视觉原型 | [curatorial-studio-final.offline.html](../design-demos/curatorial-studio-final.offline.html) |
| 查历史关键架构决策 | `adr/`（四位递增编号，只增不改） |

## 架构决策索引（ADR）

| 决策 ID | 主题 | 状态 | 影响范围 |
| --- | --- | --- | --- |
| [ADR-0001](adr/0001-dual-native-ui-with-shared-rust-uniffi.md) | 原生双端 UI 共享 Rust 核心（UniFFI） | active | `crates/`、`apps/ios/`、`apps/android/` |
| [ADR-0002](adr/0002-miniprogram-standalone-ts-canvas2d.md) | 微信小程序采用独立纯 TS 核心与 Canvas 2D | active | `apps/miniprogram/` |
| [ADR-0003](adr/0003-curatorial-matting-ui-and-no-retouching.md) | 方向三「策展装裱画册」双主题与去修图边界 | active | 全三端 UI 与产品范围 |
| [ADR-0004](adr/0004-ios-system-sqlite-for-privacy-compliance.md) | iOS 链接系统 SQLite 满足 Apple 隐私合规 | active | `crates/catalog/`、`apps/ios/` |
