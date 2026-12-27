---
id: ADR-0002
title: 微信小程序采用独立纯 TS 核心与 Canvas 2D
status: active
updated: 2026-12-27
---

# ADR-0002：微信小程序采用独立纯 TS 核心与 Canvas 2D

## 背景
在原生双端之外，项目需要提供微信小程序版本以覆盖微信生态内即开即用的摄影装裱与分享场景。小程序平台存在 2 MB 主包体积上限、无法直接链接原生 `.so`/`.a` 动态库，且引入 Rust WebAssembly 胶水与字体包极易超出主包预算并增加运行时复杂度。

## 决策
在 `apps/miniprogram/` 采用 **零运行时 npm 依赖的独立纯 TypeScript 核心（`miniprogram/core/`）+ 微信原生 Canvas 2D 渲染管线**：

- 纯逻辑层（EXIF 解析、`exifWriter.ts` JPEG APP1 写回、64 位 dHash、裁切旋转变换、14 款边框与 7 类拼图渲染、图库筛选/草稿与 PikaSync 客户端）与 `wx.*` API 彻底解耦，可在 Node.js 22 中独立运行全部 42 项单元测试。
- 主包内置轻量程序化示例图与 7 相机品牌矢量/PNG 资源，CI 强制校验主包总字节数 `< 1,500,000` 字节（当前约 `405 KB`）。
- 导出后封装 `wx.showShareImageMenu` 直发微信好友，不支持时回退 `wx.previewImage`。

## 影响
- **正面**：主包极轻（约 27% 阈值），微信开发者工具零额外打包步骤即可编译运行，且导出的 JPG 可通过纯 TS 写回关键 EXIF 参数。
- **代价**：小程序与 Rust 内核分别维护一份边框/拼图渲染实现，且受 Canvas 2D 平台限制仅支持默认色域与静态图导出（不含 Display P3 ICC、16-bit TIFF 或 Live Photo 动态部分）。
