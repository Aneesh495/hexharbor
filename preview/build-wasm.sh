#!/bin/sh
set -eu

toolchain="$1"
offline="$2"
target=wasm32-unknown-emscripten
host="$(rustc "+$toolchain" -vV | sed -n 's/^host: //p')"
sysroot="$(rustc "+$toolchain" --print sysroot)"
linker="$sysroot/lib/rustlib/$host/bin/rust-lld"

if [ "$offline" = "--offline" ]; then
  cargo "+$toolchain" build --manifest-path preview/Cargo.toml --target "$target" --release --locked --offline
else
  cargo "+$toolchain" build --manifest-path preview/Cargo.toml --target "$target" --release --locked
fi
"$linker" -flavor wasm --no-entry --export-memory --strip-all --gc-sections --allow-undefined \
  --max-memory=67108864 --export=__heap_base --export=harbor_alloc --export=harbor_response --export=harbor_call \
  -o preview/target/engine.wasm "preview/target/$target/release/libharbor_preview.a"
