#!/usr/bin/env bash
# Builds the package into plugins/ask-claude/target/package (plugin.toml and plugin.wasm).
# Then: memrium_plugins install plugins/ask-claude/target/package
set -euo pipefail
cd "$(dirname "$0")"
exec nix-shell ../../shell.nix --run "nix-shell -p lld wasm-tools --run '
    set -e
    CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER=wasm-ld cargo build -j4 --release --target wasm32-unknown-unknown
    mkdir -p target/package
    wasm-tools component new target/wasm32-unknown-unknown/release/ask_claude.wasm -o target/package/plugin.wasm
    cp plugin.toml target/package/
'"
