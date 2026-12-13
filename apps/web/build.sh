#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."

build=target/ambient/web-build
site=target/ambient/web
cargo build --locked --release --manifest-path apps/web/Cargo.toml \
    --target wasm32-unknown-unknown --target-dir "$build"
catalog=target/ambient/web-catalog
python3 tools/score-pack.py --output "$catalog"

mkdir -p "$site"/credits/{lofi,piano,music}
cp apps/web/public/{index.html,player.js,score-worklet.js} "$site/"
cp "$build/wasm32-unknown-unknown/release/traceline_score_web.wasm" "$site/"
cp "$catalog/pieces/attic.txt" "$site/attic.txt"
cp "$catalog/"{CREDITS.md,LICENSE} "$site/credits/music/"
cp crates/ambient/assets/lofi/{README.md,LICENSE-jRhodes.txt} "$site/credits/lofi/"
cp crates/ambient/assets/piano/README.md "$site/credits/piano/"
cp NOTICE LICENSE "$site/credits/"
printf 'Serve %s over HTTP on loopback.\n' "$site"
