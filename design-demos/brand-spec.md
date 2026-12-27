# PikaFolio Mobile · 品牌资产规范（brand-spec.md）

## 1. 真实品牌资产来源（已核验）
- **应用图标**：`/Users/ifoliony/project/PikaFolio/public/icon.png`（真图，单文件交付时 base64 内嵌）
- **品牌设计规范**：`/Users/ifoliony/project/PikaFolio/DESIGN.md`（黑曜香槟 Dark & 白纸古铜 Light 双主题）
- **官方相机品牌 Logo（SVG）**：
  - Fujifilm：`/Users/ifoliony/project/PikaFolio/public/brand-logos/fujifilm/wordmark.svg`
  - Leica：`/Users/ifoliony/project/PikaFolio/public/brand-logos/leica/symbol.svg`
  - Hasselblad：`/Users/ifoliony/project/PikaFolio/public/brand-logos/hasselblad/symbol.svg`、`wordmark.svg`
- **摄影样片真图**：`design-demos/assets/photo-kyoto.jpg`、`photo-alpine.jpg`、`photo-arch.jpg`、`photo-coast.jpg`（Nano Banana 生成的高审美实拍风格作品）+ `/Users/ifoliony/project/PikaFolio/testdata/IMG_0001.JPG`、`IMG_0002.jpg`、`IMG_0003.jpeg`

## 2. 双主题色板（严格继承 DESIGN.md）
- **黑曜香槟 Dark**：底色 `#141516` · 面板 `#1D1E20` · 次级 `#26272A` · 抬升 `#323336` · 舞台 `#101112` · 香槟金 `#DDBD8B`（3%）· 留旗 `#6CD3A1` · 弃旗 `#FF817A`
- **白纸古铜 Light**：底色 `#F7F7F6` · 面板 `#FFFFFF` · 次级 `#F0F0EE` · 抬升 `#E5E5E3` · 深古铜 `#915108` · 留旗 `#087650` · 弃旗 `#C73933`

## 3. 字体与已确认交互约束
- **品牌字标**：Fraunces 600（衬线）；正文：SF Pro / PingFang SC；数值与 EXIF：SF Mono `tabular-nums`
- **已拍板约束**：2 个主 Tab（图库 / 导出）、导出页预览条保留旋转与裁切、底部默认高频 6 款 + 半屏 14 款边框总览、支持双主题切换、按钮与交互需高度灵动与高特效质感。
