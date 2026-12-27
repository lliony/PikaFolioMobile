---
id: ADR-0004
title: iOS 链接系统 SQLite 满足 Apple 隐私合规
status: active
updated: 2026-12-27
---

# ADR-0004：iOS 链接系统 SQLite 满足 Apple 隐私合规

## 背景
在 v1.0.0 发版复核期间，对 iOS 无签名 Release 产物执行 `nm` 符号扫描时发现引用了 `_statfs` 与 `_fstatfs`。排查确认这两个符号来自 Rust `rusqlite` 默认启用的 `bundled` SQLite 源码。Apple 审核要求调用磁盘空间类 Required-Reason API 必须声明合法用途，而 PikaFolio Mobile 并不主动检查设备剩余磁盘空间，直接提审存在被拒风险。

## 决策
在 `crates/catalog/Cargo.toml` 中按目标平台区分 SQLite 链接策略：

- **iOS 目标（`target_os = "ios"`）**：禁用 `rusqlite/bundled`，在 `apps/ios/project.yml` 中显式链接系统 `/usr/lib/libsqlite3.dylib`（`-lsqlite3`）。
- **Android 与主机测试目标**：继续使用 `rusqlite/bundled` 以保证跨版本行为一致与零系统库依赖。
- 同步精简 `apps/ios/Resources/PrivacyInfo.xcprivacy`，移除未实际调用的 `UserDefaults`（`CA92.1`）声明，仅保留应用容器文件时间戳（`C617.1`）。

## 影响
- **正面**：`nm` 与 `otool` 复验确认 iOS Release 产物彻底消除 `_statfs`/`_fstatfs` 引用并直接链接系统 `libsqlite3.dylib`，同时减小了静态库体积，消除 App Store 隐私合规阻塞项。
- **代价**：iOS 运行时依赖系统自带 SQLite 版本（iOS 17+ 内置 SQLite 版本已完整支持 WAL 与本项目的 v1–v3 迁移语法）。
