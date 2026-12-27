#!/usr/bin/env bash
# 需要 Android NDK、cargo-ndk 和与目标 ABI 对应的 Rust 标准库。
set -euo pipefail
cd "$(dirname "$0")/../.."
tools/bindings/generate_bindings.sh
cargo ndk --platform 29 -t arm64-v8a -t x86_64 -o target/android-jni build --locked --release -p pika-ffi --lib
