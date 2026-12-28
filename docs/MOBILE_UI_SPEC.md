# PikaFolio Mobile · UI 与交互设计规范（策展装裱画册）

> 定稿方向：方向三「策展装裱画册（Curatorial Matting Studio）」  
> 交互基准：[curatorial-studio-final.offline.html](../design-demos/curatorial-studio-final.offline.html)  
> 适用范围：iOS（SwiftUI）与 Android（Jetpack Compose）双端统一视觉语言

---

## 1. 视觉基调与双主题 Design Tokens

首版同时支持 **白纸古铜 Light（画廊展厅）** 与 **黑曜香槟 Dark（专业暗房）** 双主题切换，严格继承桌面端 [DESIGN.md](../../PikaFolio/DESIGN.md) 色彩体系，禁用系统动态取色（Android Dynamic Color）以防干扰照片校色判断。

| 语义 Token | 白纸古铜 Light | 黑曜香槟 Dark | 用途 |
|---|---|---|---|
| `bg` | `#F7F7F6` | `#141516` | 应用底层背景 |
| `surface` | `#FFFFFF` | `#1D1E20` | 卡片、悬浮导航岛、控制面板、Sheet |
| `surfaceSubtle` | `#F0F0EE` | `#26272A` | 分段槽底、次级胶囊底 |
| `elevated` | `#E5E5E3` | `#323336` | 滑杆未填充轨、抓取条 |
| `stage` | `#ECEAE4` | `#101112` | 装裱预览舞台底色（看图舞台恒定深暗 `#101112`） |
| `text` | `#191715` | `#F3F1ED` | 主标题、文件名、数值 |
| `textSub` | `#524E48` | `#A6A29B` | 辅助标签、次级按钮（对比度 `≥5.5:1`） |
| `accent` | `#915108` | `#DDBD8B` | 主 CTA、选中态、星标、导出队列圆徽章（≤3% 面积） |
| `accentText` | `#FFFFFF` | `#141516` | 强调色实底按钮文字 |
| `keep` | `#087650` | `#6CD3A1` | 留旗状态（与旗帜图标协同） |
| `reject` | `#C73933` | `#FF817A` | 弃旗状态（与叉号图标协同） |

### 排版系统（中英文混排规范）
- **品牌字标与日期大字（衬线）**：iOS `New York` / `Songti SC`；Android `Noto Serif`（`FontFamily.Serif`，顶栏品牌 `18sp/20sp` 严格不超过 `36dp` 应用图标高度）；微信小程序 `"New York", "Iowan Old Style", "Songti SC", "Noto Serif CJK SC", Georgia, serif`（顶栏品牌 `40rpx` 配 `56rpx` 圆角方标）。
- **界面正文与弹窗标题（无衬线）**：iOS `SF Pro Text` / `PingFang SC`；Android `Roboto` / `Noto Sans CJK SC`（`PikaTypography`：`titleLarge 17sp`、`titleMedium 15sp`、`bodyLarge 14sp`）；微信小程序 `SF Pro Text` / `PingFang SC` / `HarmonyOS Sans SC` / `MiSans` / `Noto Sans CJK SC`。
- **EXIF 与参数数值（等宽）**：iOS `SF Mono`、Android `Roboto Mono`（`fontFeatureSettings = "tnum"`）、微信小程序 `SF Mono` / `JetBrains Mono` / `Menlo`，统一开启 `tabular-nums`。
- **图标规范**：统一 `1.5–1.8px` 线性矢量图标，严禁使用 Emoji 充当 UI 图标；三端统一采用深黑曜石圆角方底 + 6 叶香槟金光圈应用图标。

---

## 2. 弧度美学与按钮质感规范（已拍板）

全应用采用 **「全胶囊（999）+ 全圆形（50%）+ 同心超椭圆（Concentric Squircle）」** 弧度体系，拒绝生硬方角与粗糙平面边框：

| 控件类别 | 圆角规格 | 表面与微动效质感 |
|---|---|---|
| **操作按钮 / 筛选胶囊 / 预览快捷钮 / 主题开关 / 主导出按钮 / 悬浮 2-Tab 岛 / 卡纸滑杆容器** | **全胶囊 `999pt/dp`** | 陶瓷微渐变表面 + 1px 顶部高光内描边 + 柔和投影；按下弹性微缩 `scale(0.93)`；主导出按钮带克制丝绸扫光（Sheen） |
| **暗房看图工具按钮（留旗/弃旗/旋转/裁切/A\|B/EXIF）与导出队列徽章** | **正圆 `50%`** | 暗房低干扰半透底 + 内高光环，激活态亮色细描边 |
| **高频边框示意卡 / 「全部 14」入口** | **`18pt/dp` 超椭圆** | 选中态柔和强调色底 + 1.2px 细描边 |
| **图库焦点大图 / 网格卡片** | **`16pt/dp`（焦点）/ `14pt/dp`（网格）** | 无冗余描边，严禁叠加 `backdrop-filter` |
| **半屏 Bottom Sheet 顶弧** | **`30pt/dp`** | 顶部居中 `38×4` 抓取条，弹簧滑入 |

---

## 3. 信息架构与三屏核心交互（已拍板）

### 3.1 主导航：3 个 Tab（悬浮全胶囊岛）
- 底部常驻悬浮 3-Tab 全胶囊岛：**「图库」**、**「导出（带队列计数徽章）」** 与 **「设置」**，内部带同心全胶囊弹性滑块；窄屏（320px）下自动紧凑排布不挤压徽章。
- 图库顶栏不再重复放置设置齿轮，保持极简；进入暗房查焦或「设备边框素材库」等二级页面时自动隐藏底岛。
- 「设置」主 Tab 承载外观主题切换、**设备边框素材库**（已装管理 / 品牌目录 / `.pikabodies` 批量导入与备份 / 单机 PNG 与 `screenRect` 标定 / 自定义私有机身）、局域网快传、缓存清理、脱敏诊断与开源商标声明；导出页设备缺件时支持一键直达对应机型导入。

### 3.2 屏 1：画册图库（Gallery）
- 紧凑顶栏（品牌图标 + 标题 + 副标计数 + 全胶囊「多选」）。
- 横向全胶囊筛选条（全部 / 留旗 / 四星+ / 待导出 / RAW+JPG / 器材）。
- 按拍摄日策展分组：大衬线日期号 + 地点 + 焦点大图配双列排布，最大化照片面积。
- 语义分离：**左上角圆形强调色勾选徽章 = 已加入导出队列**（与临时多选独立）；右上角 `RAW+JPG` / `LIVE` / `JPG` 暗角标；底部星标与留/弃旗。
- 多选态浮出全胶囊深色批量操作坞（留旗 / 加入导出队列）。

### 3.3 屏 2：暗房查焦（Viewer）
- 恒定暗房深黑底 `#101112`，顶部极简返回胶囊 + 文件名/进度 + 「✓ 待导出」胶囊。
- 大幅主图区支持：**点击/双击 1:1 焦平面查焦**、双指缩放、长按对比原图、**A\|B 分屏对比**、**三分线非破坏性裁切**。
- 紧凑 EXIF 信息卡：官方相机品牌矢量标 + 参数 + 柔和三通道 RGB 直方图。
- 底部一体化操作栏：左侧五星全胶囊 + 右侧 6 枚正圆暗房工具钮 + 底部胶片条（当前帧 `2px` 强调色外框）。

### 3.4 屏 3：装裱工作台（Export Studio）
- 顶栏：「单图装裱 / 拼图」全胶囊弹簧分段 + 4 色舞台背景点 + 丝绸扫光「导出 N」主胶囊按钮。
- **满宽出血装裱预览舞台**：横向 100% 撑满，带框作品占屏宽最高 `98%`；左上轻盈悬浮队列小圆头像切图，右上悬浮当前边框名胶囊；切换边框时触发平滑卡纸包覆弹簧动效。
- **预览下方快捷条（保留）**：全胶囊「旋转」「原图/裁切比例」与「全局生效 ⇄ 单图覆写」状态胶囊。
- **底部四栏控制区**：`边框` / `信息条` / `水印` / `模板`（带弹簧滑动指示线）；
  - `边框` 默认展示 **高频 6 款矢量示意卡 + 虚线「全部 14」入口**（点击拉起 30pt 顶弧半屏 14 款总览 Sheet），下方紧跟全胶囊「卡纸留白」精密滑杆实时预览。
- 点击「导出 N」弹出 **输出设置 Sheet**：快捷预设、格式（JPG/PNG）、色域（sRGB/Display P3）、EXIF 保留、流光进度条与完成反馈。

---

## 4. iOS 与 Android 原生实现映射

| 交互特性 | iOS (SwiftUI) | Android (Jetpack Compose) |
|---|---|---|
| 弹簧滑块与悬浮岛 | `matchedGeometryEffect` + `.spring(response: 0.36, dampingFraction: 0.74)` | `animateDpAsState(spring(dampingRatio = 0.74f))` |
| 按压阻尼与触感 | `.buttonStyle(PikaScaleButtonStyle)` + `UIImpactFeedbackGenerator(.light)` | `graphicsLayer { scaleX/Y }` + `LocalHapticFeedback` |
| 丝绸扫光 CTA | `TimelineView` 倾斜线性渐变遮罩（受 `accessibilityReduceMotion` 控制） | `rememberInfiniteTransition` + `Brush.linearGradient` |
| 半屏 14 款边框 / 输出 Sheet | `.sheet` + `.presentationDetents([.medium, .large])` + `.presentationCornerRadius(30)` | `ModalBottomSheet(shape = RoundedCornerShape(topStart = 30.dp, topEnd = 30.dp))` |
| 广色域与相册 | `PHPhotoLibrary` + `CGColorSpace.displayP3` | `MediaStore` / Photo Picker + `ColorSpace.Named.DISPLAY_P3` |
