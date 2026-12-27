#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --target wasm32-unknown-unknown --release
mkdir -p dist
wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir dist --no-typescript target/wasm32-unknown-unknown/release/president.wasm
cp assets/OFL.txt web/manifest.webmanifest web/icon-*.png dist/
python3 - <<'PY'
from hashlib import sha256
from pathlib import Path
dist = Path("dist")
# Keep the large downloads reusable across releases that only change the shell.
game = sha256()
for name in ("president.js", "president_bg.wasm"):
    game.update((dist / name).read_bytes())
release = game.copy()
for name in ("index.html", "sw.js", "manifest.webmanifest", "icon-192.png", "icon-512.png"):
    release.update((Path("web") / name).read_bytes())
for name in ("index.html", "sw.js"):
    source = (Path("web") / name).read_text()
    (dist / name).write_text(source.replace("BUILD_HASH", release.hexdigest()[:16])
                                   .replace("GAME_HASH", game.hexdigest()[:16]))
PY
