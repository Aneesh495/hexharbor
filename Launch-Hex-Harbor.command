#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! command -v node >/dev/null 2>&1; then
  printf '%s\n' "Install Node.js 24 or open this project from a shell where Node.js 24 is available."
  exit 1
fi
if [ "$(uname -s)" != Darwin ] || [ "$(uname -m)" != arm64 ] || [ ! -x target/release/hex-harbor ]; then
  make build
fi
printf '%s\n' "Open http://127.0.0.1:7311 in your browser after the harbor starts."
exec node server/index.mjs
