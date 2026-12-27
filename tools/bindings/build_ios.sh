#!/usr/bin/env bash
# 需要 rustup stable、aarch64-apple-ios 和 aarch64-apple-ios-sim。
set -euo pipefail
cd "$(dirname "$0")/../.."
tools/bindings/generate_bindings.sh
export IPHONEOS_DEPLOYMENT_TARGET=17.0
export RUSTC="$(rustup which --toolchain stable rustc)"
for platform in iphoneos iphonesimulator; do
  triple=aarch64-apple-ios
  if [[ $platform == iphonesimulator ]]; then triple+=-sim; fi
  SDKROOT="$(xcrun --sdk "$platform" --show-sdk-path)" rustup run stable cargo build \
    -p pika-ffi --lib --locked --release --target "$triple"
  mkdir -p "target/ios/$platform"
  cp "${CARGO_TARGET_DIR:-target}/$triple/release/libpika_core.a" "target/ios/$platform/"
done
