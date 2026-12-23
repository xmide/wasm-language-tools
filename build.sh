#!/bin/sh
# Builds the plugin's code, plugin.wasm. It needs `rustup target add wasm32-wasip2`.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# What is built here is given to others: without the paths of this machine in it.
unnamed="--remap-path-prefix=$(dirname "$here")=/xmide"
unnamed="$unnamed --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
export RUSTFLAGS="$unnamed --remap-path-prefix=$(rustc --print sysroot)=/rust"
cd "$here"
cargo build --locked --release --target wasm32-wasip2
cp target/wasm32-wasip2/release/xmide_wasm_tools.wasm plugin.wasm
