#!/usr/bin/env bash
# Builds the browser version into dist/web and zips it for itch.io (HTML5 upload).
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
rm -rf dist/web && mkdir -p dist/web
cp target/wasm32-unknown-unknown/release/lineage-below.wasm dist/web/lineage_below.wasm
if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
    dist/web/lineage_below.wasm -o dist/web/lineage_below.wasm
fi
GLJS=$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -path "*miniquad-0.4*/js/gl.js" | sort | tail -n1)
cp "$GLJS" dist/web/gl.js
cp web/index.html web/lb_storage.js web/lb_audio.js dist/web/
(cd dist/web && rm -f ../lineage-below-web.zip && zip -q -r ../lineage-below-web.zip .)
ls -la dist/web dist/lineage-below-web.zip
