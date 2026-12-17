#!/usr/bin/env bash
# 构建社区插件 WASM 并打成签名 .aurora-plugin。
# 用法：AURORA_REPO=/path/to/aurora PLUGIN_SIGNING_SEED_HEX=<64hex> scripts/build-plugin.sh <plugin-id> [out-dir]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PLUGIN_ID="${1:?plugin id required}"
OUT_DIR="${2:-$ROOT/dist}"
AURORA_REPO="${AURORA_REPO:-$HOME/Documents/默认项目/aurora}"
PLUGIN_DIR="$ROOT/plugins/$PLUGIN_ID"
TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/aurocue-community-plugin-target-$PLUGIN_ID}"
SEED="${PLUGIN_SIGNING_SEED_HEX:?missing PLUGIN_SIGNING_SEED_HEX (generate with: openssl rand -hex 32)}"
cargo build --manifest-path "$PLUGIN_DIR/Cargo.toml" --target wasm32-unknown-unknown --release --target-dir "$TARGET_DIR"
WASM_FILE="$(find "$TARGET_DIR/wasm32-unknown-unknown/release" -maxdepth 1 -name '*.wasm' | head -1)"
mkdir -p "$OUT_DIR"
(cd "$AURORA_REPO/src-tauri" && cargo run --quiet --bin plugin-pack -- pack \
  --dir "$PLUGIN_DIR" \
  --wasm "$WASM_FILE" \
  --manifest "$PLUGIN_DIR/manifest.json" \
  --seed-hex "$SEED" \
  --out "$OUT_DIR/$PLUGIN_ID.aurora-plugin")
ls -l "$OUT_DIR/$PLUGIN_ID.aurora-plugin"
