#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
out="${1:-$PWD/target/bindings}"
target="${CARGO_TARGET_DIR:-$PWD/target}"
case "$(uname -s)" in
  Darwin) export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"; lib=libpika_core.dylib ;;
  Linux) lib=libpika_core.so ;;
  MINGW*|MSYS*) lib=pika_core.dll ;;
  *) echo "不支持此构建主机" >&2; exit 1 ;;
esac
cargo build --locked -p pika-ffi --lib
cargo build --locked -p pika-ffi --features cli --bin uniffi-bindgen
for lang in swift kotlin; do
  mkdir -p "$out/$lang"
  "$target/debug/uniffi-bindgen" generate --library "$target/debug/$lib" \
    --language "$lang" --out-dir "$out/$lang" --no-format
done
# 防止链接到旧动态库后把过期契约复制进应用。
for binding in "$out/swift/pika_core.swift" "$out/kotlin/uniffi/pika_core/pika_core.kt"; do
  for symbol in deviceRegistry DeviceStoreHandle listDevices computeDevicePlan inspectPikabodies importPikabodies exportPikabodies importDevicePng removeDeviceBody readDevicePng resolveDevice loadStudioDraft saveStudioDraft clearStudioDraft CaptionLayout WatermarkStyle WatermarkPosition validateBodyPng diagnosticSummary nameTemplate QuickHistory groupBursts sendBatch receiveBatch batchRename listEquipment SavedPreset listPresets tagAssets FrameStyle validateWatermark displayP3 preserveExif QuickClient packMotionPhoto tagLivePhotoStill UsageHandle UsageFeature UsagePlatform UsageStatus; do
    grep -q "$symbol" "$binding" || { echo "绑定缺少 $symbol" >&2; exit 1; }
  done
done

# SwiftPM 内部目标使用相同的生成物，避免在仓库中提交机器生成代码。
if [[ $# -eq 0 ]]; then
  ios=apps/ios/Generated
  mkdir -p "$ios/PikaNative" "$ios/pika_coreFFI"
  mkdir -p "apps/ios/Sources/PikaFolioCore/Samples"
  cp design-demos/assets/photo-{kyoto,alpine,arch,coast}.jpg "apps/ios/Sources/PikaFolioCore/Samples/"
  cp "$out/swift/pika_core.swift" "$ios/PikaNative/"
  cp "$out/swift/pika_coreFFI.h" "$ios/pika_coreFFI/"
  cp "$out/swift/pika_coreFFI.modulemap" "$ios/pika_coreFFI/module.modulemap"
fi
