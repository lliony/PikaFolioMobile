# PikaFolio 移动端架构与实施方案

> 状态：已确认定稿（2026-12-27）  
> 目标平台：iOS（SwiftUI）+ Android（Jetpack Compose）同仓库（Monorepo）  
> 桌面端参照：`../PikaFolio`（Tauri 2 + React 19 + Rust）

---

## 1. 功能范围界定

移动端聚焦桌面端最核心的移动高频场景：**图库选片 + 基础暗房看图 + 摄影边框与拼图导出**。

| 桌面端模块 | 移动端策略 | 备注 |
|---|---|---|
| 图库管理与选片 | **核心纳入** | 改造为系统相册只读映射 + 应用沙盒导入双源模型 |
| 高速看图工作台 | **核心纳入（精简）** | 1:1 查焦、非破坏性旋转/裁切、EXIF + RGB 直方图、A\|B 对比、Live 播放、胶片条 |
| 摄影边框、拼图与导出 | **核心纳入** | 14 款单图边框、7 大拼图布局、信息条/水印、多格式与动态导出（分期落地） |
| 局域网快传 | **P3 扩展** | 与桌面端 PikaFolio 无线互传 |
| 专业调色 / 蒙版消除 / 人像精修 / AI 助手 | **暂不纳入** | 数据模型预留只读兼容位 |

---

## 2. 技术路线：方案 A（双原生 UI + 共享 Rust Core via UniFFI）

### 为什么选择方案 A
1. **原生媒体与色彩零妥协**：iOS `PHPhotoLibrary`（含有限授权、iCloud 未下载状态、`pairedVideo` Live Photo）、Android `MediaStore` / Photo Picker / Motion Photo XMP 封装、Display P3 广色域与 48MP 大图内存峰值，均由原生层直接掌控。
2. **单源核心算法**：图库选片/配对/连拍 dHash、非破坏性旋转与裁切联动、14 款边框与 7 大拼图几何渲染（`RenderPlan`）及导出引擎全部沉淀在 Rust Workspace 中，通过 **UniFFI** 生成 Swift / Kotlin 强类型绑定，确保双端像素级一致（关键矩形偏差 `≤1px`）。
3. **无 FFmpeg 子进程**：动态导出（MP4 / Apple Live Photo / Android Motion Photo）在 P3 阶段优先采用系统原生硬编解码（iOS `AVFoundation` / Android `MediaCodec`）。

### Monorepo 目录划分

```text
PikaFolioMobile/
├── apps/
│   ├── ios/              # SwiftUI: Theme / MediaLibrary / Gallery / Viewer / ExportStudio
│   └── android/          # Compose: Theme / MediaLibrary / Gallery / Viewer / ExportStudio
├── crates/
│   ├── domain/           # Asset / EditState / BorderSpec / RenderPlan / ExportOptions / Error
│   ├── catalog/          # SQLite WAL 持久化、集合/标签、配对、64位 dHash 连拍、筛选排序
│   ├── render/           # 单源 RenderPlan 几何计算、边框合成、字形/SVG 栅格化、拼图布局
│   ├── export/           # JPG/PNG/WebP 编码、ICC 色彩配置、有界内存单任务调度与重试
│   └── ffi/              # UniFFI 唯一跨端导出层（仅传规格/令牌/状态，像素走缓冲或临时文件）
├── assets/               # 许可字体、品牌矢量标、机身/旅途素材、scanGlyphs
├── fixtures/             # 规格 JSON 与双端一致性黄金样图
└── tools/bindings/       # 一键生成 Swift & Kotlin 绑定脚本
```

---

## 3. 核心领域契约

### 3.1 图库与非破坏性编辑
- **资产标识**：应用内维护稳定 UUID `Asset`，关联 `Resource`（`provider`: `ios_photokit` / `android_mediastore` / `sandbox_import`，`source_id`、`availability`: `ready` / `cloud_only` / `revoked` / `missing`）。
- **数据安全红线**：星级（`0–5`）、旗标（`-1/0/1`）、虚拟集合、标签、旋转与归一化裁切 `crop [0,1]`、边框覆写全部保存在应用 SQLite 中；权限撤回或云端未下载仅更新可用性，**禁止清空用户编辑**；首版导出统一写入系统相册新副本。
- **旋转与裁切联动**：EXIF 自动转正与手动顺时针 90° 分离，显式标记系统解码是否已转正避免二次旋转；顺时针旋转 90° 时同事务将归一化裁切 `(x, y, w, h)` 变换为 `(1 - y - h, x, h, w)`。

### 3.2 14 款单图边框依赖分级

| 梯队 | 边框类型 | 渲染依赖 | 交付期 |
|---|---|---|---|
| **T1 纯几何** | `none`、`solid`、`polaroid`、`film`、`poster` | 零外部素材，纯几何与阴影 | P1 |
| **T2 轻量程序/内嵌** | `floating`、`torn`、`film-scan` | 模糊滤镜、程序撕边、内嵌 `scanGlyphs.json` | P2 |
| **T3 字体与素材包** | `brand`、`travel`、`journey`、`camera-flip`、`fuji-recipe` | 许可字体排版、双品牌 SVG/`logos.json`、内嵌车厢/通用机身素材 | P2（`brand` 骨架 P0/P1 先行） |
| **T4 主体分割** | `popout` | 6 层合成 + 原生前景抠图（iOS Vision / Android ML Kit，缺失优雅降级） | P3 |

### 3.3 7 大拼图布局
`auto`（自适应）、`grid`（等格）、`masonry`（瀑布）、`strip`（横/竖长图）、`freeform`（自由画板，上限 6144px / 24MP）、`magazine`（1+2 杂志）、`backdrop-strip`（背景浮框，1 底图 + 至多 6 浮框，仅静态）。队列上限 20 张。

### 3.4 渲染与内存护栏
- 废除桌面端「Web Canvas 传 Base64 PNG 给 Rust」的通信方式，统一由 `crates/render` 输出 `RenderPlan` 与图层缓冲。
- 交互拖动期原生 GPU 合成代理图 + 缓存图层，按序号丢弃过期帧；导出默认单任务有界内存（应对 48MP RGBA8 ≈ 183 MiB）、按格解码、取消清理临时文件。

---

## 4. 分阶段实施路线（P0–P3）

- **P0（架构验证与最小闭环）**：Monorepo 脚手架 + Rust Workspace + UniFFI Swift/Kotlin 绑定打通 + iOS SwiftUI / Android Compose 双主题三屏骨架运行 + 纯色/品牌画框几何与像素合成单测。
- **P1（可用 MVP）**：系统相册接入、选片/虚拟集合/筛选、暗房看图（1:1 查焦、旋转/裁切、EXIF + RGB 直方图、A\|B 对比）、T1 边框 + 基础品牌画框 + 通用信息条/水印 + `grid/strip` 拼图 + sRGB JPG/PNG 副本导出与失败重试。
- **P2（完整边框与拼图）**：补齐其余 T2/T3 边框与 5 种拼图、本地机身/水印素材管理、Display P3 ICC 回读、可选单图 WebP。
- **P3（进阶能力）**：`popout` 破框、净图 16-bit TIFF & RAW 精度、单图与混拼动态导出（Apple Live Photo / Android Motion Photo / 30fps MP4）、局域网快传。

---

## 5. 双 Agent 协作分工

- **协调者**：负责 iOS（SwiftUI + PhotoKit + 预览/导出）、设计规范与契约对齐、双端集成验收。
- **Codex**：负责 Rust Core（`crates/*` + UniFFI 绑定生成脚本）与 Android（Jetpack Compose + MediaStore + 预览/导出）。
- **协作纪律**：Rust Core 保持单写者避免冲突；接口契约冻结在 `crates/domain` 与 `crates/ffi`；每个垂直切片双端同步交付并通过 Rust 单测与黄金样图回归。
