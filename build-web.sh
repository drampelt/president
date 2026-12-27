#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --target wasm32-unknown-unknown --release
mkdir -p dist
wasm-bindgen --target web --remove-name-section --remove-producers-section --out-dir dist --no-typescript target/wasm32-unknown-unknown/release/president.wasm
cp assets/OFL.txt web/index.html web/manifest.webmanifest web/icon-*.png dist/
python3 - <<'PY'
from hashlib import sha256
from pathlib import Path
h = sha256()
for file in sorted(Path("dist").iterdir()):
    if file.is_file() and file.name != "sw.js":
        h.update(file.read_bytes())
worker = Path("web/sw.js").read_text().replace("BUILD_HASH",h.hexdigest()[:16])
Path("dist/sw.js").write_text(worker)
PY
