# PikaFolio Mobile v1.0.0

面向摄影师的移动图库、暗房查焦与装裱工作台。[iOS](apps/ios) 使用 SwiftUI 和 PhotoKit，[Android](apps/android) 使用 Jetpack Compose 和 MediaStore。两端通过 UniFFI 调用同一套 [Rust 核心](crates)，共享目录、几何计算、像素合成与导出逻辑。[微信小程序](apps/miniprogram) 使用 TypeScript 与 Canvas 2D，能力差异见下文。

## 原生端已实现功能

| 阶段 | 功能 |
| --- | --- |
| P0 | 明暗双主题、图库、查焦与装裱三屏，SQLite WAL 目录，星级、旗标、队列、旋转和裁切，JPG / PNG 输出 |
| P1 | 虚拟集合、组合筛选和排序，信息条、文字水印、网格和长图，单图覆写、批量导出、取消与失败重试 |
| P2 | 14 款单图边框、7 类拼图、品牌 SVG、抗锯齿字体、PNG 水印、sRGB / Display P3 色彩管理和单图 WebP |
| P3 | EXIF 保留开关，净图 RGB16 TIFF（另支持 Adobe RGB），破框主体蒙版、iOS Live Photo、Android Motion Photo、局域网快传 |
| P4 | 中文信息条和水印按字形回退，胶片画幅、设备机身、富士配方、窗景缩放与品牌快捷切换 |
| P5 | 搜索、标签、排序、六档裁切、模板存取、PhotoKit 授权、发版图标与隐私清单、Android R8 规则 |
| P6 | dHash 连拍分组、快传收件箱与历史、原图／装裱／预览三档发送，4 种信息条、5 种水印与 15 个位置、拼图编辑、命名模板和脱敏诊断 |
| P7 | 宽色域计算、SQLite v3 草稿与重置、系统分享、mDNS 桌面端发现、无障碍与减少动态效果 |

**边框**包括无框、纯色、品牌、拍立得、胶片、海报、悬浮、撕边、胶片扫描、旅行、旅途窗景、设备取景、富士配方和破框。高级参数可横滑选择，点「留白」在原位调整边距。胶片扫描按 135 或 120 居中取景，保留原编辑记录。

**拼图**支持自适应、网格、瀑布流、横竖长图、自由画板、1+2 杂志和背景浮框。净图 TIFF 需关闭边框、信息条和水印。快传使用明文 HTTP，请仅在可信局域网连接桌面端。

## 微信小程序

[微信小程序端](apps/miniprogram) 使用独立的 TypeScript 核心与微信 Canvas 2D。首次打开可用五幅轻量示例体验图库选片、暗房查焦、14 款画框、7 类拼图和批量导出，也可从相册导入 JPG、PNG 和 WebP。设置里可切换明暗主题、清理导出缓存或复制脱敏诊断。

在微信开发者工具中选择「导入项目」，打开 `apps/miniprogram/`（含 `project.config.json` 的目录），点击「编译」。开发时可使用游客模式或获授权的测试号，真机预览和发布前请确认 AppID 与后台隐私指引。主包没有运行时 npm 安装步骤。

在图库多选并入队，进入「导出」选择单图或拼图。导出 JPG / PNG 需相册写入权限，使用 Canvas 默认色域，系统相册可能重命名。JPG 可选写回首图的部分拍摄信息，写入失败时保留原始 Canvas 输出，PNG 不写回。支持导出后分享、恢复装裱草稿和手势查焦。破框采用立体凹槽和阴影。PikaSync 仅适合可信局域网内的明文 HTTP 调试，使用桌面端私有 IPv4 地址与端口，扫码或输入 PIN 后在桌面端批准。开发者工具中需开启「不校验合法域名」，真机需启用局域网调试。

使用 Node.js 22 在本地验证小程序。体积检查按主包目录中全部文件的字节数累计，须小于 1,500,000 字节。

```sh
cd apps/miniprogram
npm ci && npm run typecheck && npm test && npm run check:size
```

## 本地构建

以下命令均从仓库根目录开始。先安装 Rust stable 和对应平台的编译工具。生成的绑定和原生库无需提交。

### Rust 与 UniFFI

```sh
rustup toolchain install stable --component rustfmt,clippy
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
tools/bindings/generate_bindings.sh
```

绑定写入 `target/bindings/`，脚本同时准备 SwiftPM 所需的生成代码和样片。中文测试自动寻找系统字体，也可用 `PIKA_TEST_FONT` 指定中文 TTF、OTF 或 TTC 文件。

### iOS

在装有完整 Xcode 和 XcodeGen 的 Mac 上，先生成绑定，再执行主机测试。

```sh
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
tools/bindings/generate_bindings.sh
(cd apps/ios && swift build && swift test)
```

构建 iOS 17 及以上真机或 Apple Silicon 模拟器应用时，先编译两套静态库，再生成 Xcode 工程。iOS 链接系统 SQLite，修改项目配置后要重新生成工程，确保权限和 Bonjour 服务声明同步到 Info.plist。在 Xcode 选择目标设备，真机运行需要配置签名。

```sh
rustup target add --toolchain stable aarch64-apple-ios aarch64-apple-ios-sim
tools/bindings/build_ios.sh
cd apps/ios
xcodegen generate
open PikaFolioMobile.xcodeproj
```

### Android

准备 JDK 17、Android SDK 命令行工具和已配置的 `ANDROID_HOME`。应用最低 API 29，构建 arm64-v8a 与 x86_64 两种 ABI。

```sh
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
tools/bindings/build_android.sh
cd apps/android
./gradlew :app:assembleDebug :app:assembleRelease
```

APK 位于 `apps/android/app/build/outputs/apk/debug/app-debug.apk`。更新 Rust 后需重新运行原生库构建脚本。

### Android Release 签名

Release 启用 R8 和资源压缩。构建前由安全环境注入 `PIKA_KEYSTORE_PATH`（建议绝对路径）、`PIKA_KEYSTORE_PASSWORD`、`PIKA_KEY_ALIAS` 和 `PIKA_KEY_PASSWORD`。四项齐全且非空时使用该密钥签名，缺少任一项时生成未签名包。请勿将密钥或口令写入仓库。Release APK 在 `apps/android/app/build/outputs/apk/release/`，需要 Play App Bundle 时在 Android 工程目录运行 `./gradlew :app:bundleRelease`。

## 持续集成

[Mobile CI](.github/workflows/ci.yml) 在推送、拉取请求或手动触发时运行。四项任务分别覆盖以下内容。

- `rust-core` 在 Ubuntu 检查格式、严格 Clippy 和工作区测试。
- `ios-swift` 在 macOS 15 验证中文像素、生成绑定并运行 SwiftPM 构建和 XCTest。
- `android-apk` 在 Ubuntu 构建原生库、Debug 和 Release，检查 Debug APK 中两种 ABI 的共享库并上传 `pikafolio-debug`。
- `miniprogram` 在 Ubuntu 使用 Node.js 22 安装锁定依赖、检查类型、运行测试并校验主包大小。

设备权限、相机和跨设备快传仍需真机验证。

## 文档导航

| 我想… | 看这里 |
| --- | --- |
| 理解全局分层架构、依赖边界与数据流 | [ARCHITECTURE.md](ARCHITECTURE.md) |
| 查阅 AI 协作规则、常用命令与项目禁区 | [AGENTS.md](AGENTS.md) |
| 浏览全部架构决策（ADR）与设计文档索引 | [docs/README.md](docs/README.md) |
| 查看版本变更记录 | [CHANGELOG.md](CHANGELOG.md) |
| 查阅 UI 视觉与弧度规范 | [docs/MOBILE_UI_SPEC.md](docs/MOBILE_UI_SPEC.md) |
| 预览定稿可交互设计原型 | [design-demos/curatorial-studio-final.offline.html](design-demos/curatorial-studio-final.offline.html) |
