# PikaFolio Mobile · 系统架构（ARCHITECTURE.md）

> 适用版本：`v1.0.0`（2026-12-27）  
> 定位：面向摄影师的跨端图库选片、暗房查焦、装裱拼图导出与局域网快传工作台  
> 覆盖端：iOS（SwiftUI）· Android（Jetpack Compose）· 微信小程序（TypeScript + Canvas 2D）

---

## 1. 总体架构与分层全景

PikaFolio Mobile 采用 **「原生双端共享 Rust 内核 + 微信小程序轻量独立 TS 内核」** 的多端同仓（Monorepo）架构。所有端严格遵守同一套领域模型与视觉交互规范（见 [docs/MOBILE_UI_SPEC.md](docs/MOBILE_UI_SPEC.md)），并明确**排除修图、调色、蒙版消除、人像精修与 AI 助手**功能。

```mermaid
flowchart TB
    subgraph Clients["客户端表现与系统适配层 (apps/)"]
        IOS["apps/ios\nSwiftUI · PhotoKit · Vision · NWBrowser"]
        AND["apps/android\nCompose · MediaStore · FileProvider · NsdManager"]
        MP["apps/miniprogram\nWXML/WXSS · wx.* API · Canvas 2D"]
    end

    subgraph Bridge["跨语言边界 (UniFFI)"]
        FFI["crates/ffi (pika-core)\nUniFFI 唯一导出入口"]
    end

    subgraph RustCore["共享 Rust 内核 (crates/)"]
        EXP["crates/export\nJPG/PNG/WebP/TIFF16 · ICC · Live/Motion · 批量调度"]
        REN["crates/render\nRenderPlan · 14 边框 · 7 拼图 · D65 广色域 · 字体/SVG"]
        CAT["crates/catalog\nSQLite WAL (v3) · 集合/标签 · dHash 连拍 · 草稿/历史"]
        DOM["crates/domain\nAsset · EditState · BorderSpec · ExportOptions · Error"]
    end

    subgraph MpCore["小程序独立纯 TS 核心 (apps/miniprogram/miniprogram/core/)"]
        MPC["types · exif · exifWriter · burst · geometry\ncollage · brands · canvasRenderer · catalog · quickTransfer"]
    end

    IOS --> FFI
    AND --> FFI
    FFI --> EXP
    FFI --> CAT
    FFI --> REN
    FFI --> DOM
    EXP --> REN
    EXP --> DOM
    REN --> DOM
    CAT --> DOM

    MP --> MPC
```

---

## 2. 目录拓扑与模块职责

```text
PikaFolioMobile/
├── AGENTS.md                  # AI 协作规则与门禁入口（简短目录）
├── ARCHITECTURE.md            # 本文档：全局分层、依赖边界、数据流与不变量
├── CHANGELOG.md               # 版本变更记录（SemVer / Keep a Changelog）
├── README.md                  # 项目入口、三端快速构建与 CI 说明
├── scripts/
│   └── validate-project-standards.py  # 文档与索引规范机械校验器
├── docs/
│   ├── README.md              # 文档导航索引与追溯矩阵
│   ├── MOBILE_ARCHITECTURE_PLAN.md    # 初始方案规划与分期路线
│   ├── MOBILE_UI_SPEC.md      # 方向三「策展装裱画册」视觉与弧度规范
│   └── adr/                   # 架构决策记录（只增不改）
├── crates/                    # 原生双端共享 Rust Workspace (v1.0.0)
│   ├── domain/                # 领域类型、错误语义与几何不变量（零 IO）
│   ├── catalog/               # SQLite WAL 目录、筛选排序、连拍与 v3 草稿
│   ├── render/                # 单源 RenderPlan、D65 广色域、14 边框与 7 拼图
│   ├── export/                # 多格式编码、ICC/EXIF、Live/Motion 与批量取消重试
│   └── ffi/                   # UniFFI 绑定入口、PikaSync 局域网快传与脱敏诊断
├── apps/
│   ├── ios/                   # SwiftPM + XcodeGen，SwiftUI 五视图 + PhotoKit
│   ├── android/               # Gradle + Compose Material3（禁 Dynamic Color）+ MediaStore
│   └── miniprogram/           # 微信 TypeScript 小程序（纯 TS 核心 + Canvas 2D，主包 < 1.5 MB）
├── assets/                    # 许可字体、7 相机品牌 SVG（含 TRADEMARKS.md）与示例图
├── tools/bindings/            # UniFFI Swift/Kotlin 绑定生成与跨语言一致性烟测
├── design-demos/              # 定稿可交互视觉原型（curatorial-studio-final.offline.html）
└── .github/workflows/ci.yml   # 4 项并行 CI：rust-core / ios-swift / android-apk / miniprogram
```

---

## 3. 分层依赖与强制不变量

### 3.1 单向依赖规则
1. **Rust 核心分层**：`domain`（零外部 IO）← `catalog` / `render` ← `export` ← `ffi`。严禁反向依赖或跨层直接读写 SQLite。
2. **原生双端与 FFI 边界**：`apps/ios` 与 `apps/android` 只能通过 `crates/ffi` 生成的 UniFFI 强类型绑定调用核心能力；禁止在客户端复制边框几何或 dHash 算法。
3. **像素与文件边界**：UniFFI 仅传递规格、资源令牌、任务状态与小型布局；高分辨率像素走受控本地缓冲或临时文件，禁止 Base64 PNG 来回传图。
4. **小程序双层隔离**：`apps/miniprogram/miniprogram/core/` 保持零 `wx.*` 直接依赖，通过 `StorageAdapter` / `HttpAdapter` / `Canvas` 抽象解耦，确保在 Node.js 22 中可完整单测。

### 3.2 关键数据与安全不变量
- **非破坏性编辑安全红线**：星级（`0–5`）、旗标（`-1/0/1`）、虚拟集合、标签、CW90 旋转与归一化裁切 `crop [0,1]` 全部保存在本地持久化库中；系统相册权限撤回或 iCloud 未下载仅标记可用性，**绝不清空用户编辑**；导出始终写入新副本，不覆盖原片。
- **旋转与裁切原子联动**：顺时针旋转 90° 时在同一事务内将归一化裁切 `(x, y, w, h)` 变换为 `(1 - y - h, x, h, w)`，四次顺转精确回到原点。
- **SQLite 事务迁移与 iOS 隐私合规**：`crates/catalog` 使用 `BEGIN IMMEDIATE` 顺序迁移（`v1 → v2 → v3`），保留历史资产、集合、标签、预设、快传历史并新增 `studio_draft`；iOS 目标链接系统 `/usr/lib/libsqlite3.dylib` 以消除内置 SQLite 引入的 `_statfs`/`_fstatfs` 符号（见 [ADR-0004](docs/adr/0004-ios-system-sqlite-for-privacy-compliance.md)）。
- **色彩与内存护栏**：
  - 原生导出支持 sRGB、Display P3 与净图 TIFF16 的 Adobe RGB，在 `crates/render/src/color.rs` 按 D65 线性矩阵完成真实色域转换并内嵌对应 ICC；
  - 单图源限制 50 MP / 200 MB，拼图限制 2–20 张 / 24 MP；小程序拼图逐张解码、过期预览即停并按 24 MP 预算缩放；
  - 导出过程使用临时文件 + 取消即清理 + 失败逐项重试（不重复保存已完成项）。
- **局域网快传与脱敏诊断**：PikaSync 仅允许私有/回环/链路本地 IPv4 地址，禁用代理与重定向，上传按 4 MiB 分块并校验完整 SHA-256 与断点偏移；PIN 与会话令牌绝不落盘，诊断输出仅走字段白名单。

---

## 4. 核心数据流

### 4.1 装裱预览与批量导出流
```mermaid
sequenceDiagram
    participant UI as 客户端 UI (iOS / Android / 小程序)
    participant Core as 渲染核心 (Rust Render / TS CanvasRenderer)
    participant Sink as 系统输出 (PhotoKit / MediaStore / wx 相册与分享)

    UI->>Core: 提交 Asset + EditState + BorderSpec / CollageSpec
    Core->>Core: 旋转裁切 → RenderPlan 几何计算 → 边框/信息条/水印/拼图合成
    Core-->>UI: 返回预览位图（拖动/切换时丢弃过期帧）
    UI->>Core: 触发批量导出（格式 / 色域 / EXIF / 命名模板）
    loop 队列逐项（支持暂停、继续、失败重试）
        Core->>Core: 编码输出（含 D65 色域转换 / EXIF 保留或写回）
        Core-->>Sink: 写入系统相册新副本 & 保留临时分享副本
    end
    Sink-->>UI: 汇总结果（一键调起系统分享 / 微信原生分享）
```

### 4.2 跨重启工作台草稿恢复流
- 用户在装裱工作台调整单图/拼图模式、14 款边框参数、单图覆写、拼图格位顺序/旋转、自由图层变换或输出设置时，客户端按 300ms 防抖（及退后台）写入 `studio_draft`（原生端 SQLite v3 / 小程序 Storage）。
- 应用冷启动重新打开工作台时，按当前有效队列 ID 对齐恢复草稿，忽略已删除或失效来源；损坏 JSON 自动回退默认配置而不影响图库和队列。

### 4.3 PikaSync 局域网快传流
- **发现与配对**：iOS（`NWBrowser`）与 Android（`NsdManager`）自动发现 `_pikafoliosync._tcp` 桌面服务，三端均支持扫码或手动输入局域网 IPv4 + 端口 + PIN 完成配对。
- **收发与容错**：拉取桌面收件列表批量导入「快传收件箱」；发送支持原图 / 装裱 JPG / 2048 预览三档规格，4 MiB 分块续传；退出配对后丢弃迟到响应，最近 30 条传输历史仅记录方向、文件名与状态。

---

## 5. 原生双端与微信小程序能力边界

| 能力维度 | iOS (SwiftUI + Rust) | Android (Compose + Rust) | 微信小程序 (TS + Canvas 2D) |
| --- | --- | --- | --- |
| 核心引擎 | Rust Workspace + UniFFI | Rust Workspace + UniFFI | 独立纯 TS `core/`（零原生依赖） |
| 持久化 | SQLite WAL (系统 `libsqlite3`) | SQLite WAL (内置 SQLite) | `wx.Storage` + 微信本地文件沙盒 |
| 14 款边框 & 7 类拼图 | 完整支持（含 Vision 破框蒙版） | 完整支持（含蒙版回退） | 完整支持（Canvas 2D；破框用立体凹槽） |
| 色彩与格式 | JPG/PNG/WebP/净图 TIFF16，sRGB/P3/Adobe RGB | 同左 | JPG/PNG，Canvas 默认色域 |
| EXIF 保留 | Rust 保留或剥离开关 | 同左 | 纯 TS `exifWriter.ts` APP1 写回 JPG |
| 动态媒体 | Apple Live Photo / 视频播放 | Android Motion Photo / 视频播放 | 静态图片（JPG/PNG/WebP） |
| 快传与分享 | mDNS + 扫码 + `UIActivityViewController` | NSD + 粘贴/手动 + `FileProvider` 分享 | 扫码/手动 + `wx.showShareImageMenu` |

---

## 6. 质量门禁与持续集成

仓库通过 [.github/workflows/ci.yml](.github/workflows/ci.yml) 的 4 项并行 CI 作业与本地文档校验器形成确定性质量门禁：

| 门禁作业 | 运行环境 | 强制检查项 |
| --- | --- | --- |
| `rust-core` | Ubuntu | `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（51 项） |
| `ios-swift` | macOS 15 | 中文渲染测试、`tools/bindings/generate_bindings.sh`、`swift build && swift test`（17 项） |
| `android-apk` | Ubuntu + NDK 27 | `build_android.sh`（arm64-v8a & x86_64）、`:app:assembleDebug :app:assembleRelease`（R8）、APK 原生库校验 |
| `miniprogram` | Ubuntu + Node 22 | `npm ci && npm run typecheck && npm test && npm run check:size`（42 项，主包 `< 1.5 MB`） |
| 文档标准门禁 | 本地按需 | `python3 scripts/validate-project-standards.py`（校验 frontmatter、索引链接、无占位词/空章节） |
