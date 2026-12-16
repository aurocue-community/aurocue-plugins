#!/usr/bin/env bash
# 构建示例 WASM 插件模板（需要 Rust 与 wasm32-unknown-unknown target）。
set -euo pipefail
cd "$(dirname "$0")"
cargo build --target wasm32-unknown-unknown --release --target-dir /tmp/aurora-plugin-template-target
ls -l /tmp/aurora-plugin-template-target/wasm32-unknown-unknown/release/aurora_example_radio.wasm
