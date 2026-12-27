# PikaFolio Mobile

面向摄影师的移动图库、暗房查焦与装裱工作台。[iOS](apps/ios) 使用 SwiftUI 和 PhotoKit，[Android](apps/android) 使用 Jetpack Compose 和 MediaStore。两端通过 UniFFI 调用同一套 [Rust 核心](crates)，共享目录、几何计算、像素合成与导出逻辑。

## 已实现功能

| 阶段 | 功能 |
| --- | --- |
| P0 | 明暗双主题、图库、查焦与装裱三屏，SQLite WAL 目录，星级、旗标、队列、旋转和裁切，JPG / PNG 输出 |
| P1 | 虚拟集合、组合筛选和排序，信息条、文字水印、网格和长图，单图覆写、批量导出、取消与失败重试 |
| P2 | 14 款单图边框、7 类拼图、品牌 SVG、抗锯齿字体、PNG 水印、sRGB / Display P3 色彩管理和单图 WebP |
| P3 | EXIF 保留开关，净图 RGB16 TIFF（另支持 Adobe RGB），破框主体蒙版、iOS Live Photo、Android Motion Photo、局域网快传 |
| P4 | 中文信息条和水印按字形回退，胶片画幅、设备机身、富士配方、窗景缩放与品牌快捷切换，三项 CI 检查 |

**边框**包括无框、纯色、品牌、拍立得、胶片、海报、悬浮、撕边、胶片扫描、旅行、旅途窗景、设备取景、富士配方和破框。高级参数可横滑选择，点「留白」在原位调整边距。胶片扫描按 135 或 120 居中取景，保留原编辑记录。

**拼图**支持自适应、网格、瀑布流、横竖长图、自由画板、1+2 杂志和背景浮框。净图 TIFF 需关闭边框、信息条和水印。快传使用明文 HTTP，请仅在可信局域网连接桌面端。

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

构建 iOS 17 及以上真机或 Apple Silicon 模拟器应用时，先编译两套静态库，再生成 Xcode 工程。在 Xcode 选择目标设备，真机运行需要配置签名。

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
./gradlew :app:assembleDebug
```

APK 位于 `apps/android/app/build/outputs/apk/debug/app-debug.apk`。更新 Rust 后需重新运行原生库构建脚本。

## 持续集成

[Mobile CI](.github/workflows/ci.yml) 在推送、拉取请求或手动触发时运行。Ubuntu 的 `rust-core` 检查格式、严格 Clippy 和工作区测试。macOS 15 的 `ios-swift` 验证中文像素、生成绑定并运行 SwiftPM 构建和 XCTest。Ubuntu 的 `android-apk` 构建原生库和调试包，检查 APK 内两种 ABI 的共享库后上传 `pikafolio-debug`，可从对应运行的 Artifacts 下载。设备权限、相机和跨设备快传仍需真机验证。

## 设计与架构

- [移动端架构与实施方案](docs/MOBILE_ARCHITECTURE_PLAN.md)
- [移动端 UI 与交互设计规范](docs/MOBILE_UI_SPEC.md)
- [定稿可交互设计原型](design-demos/curatorial-studio-final.offline.html)
