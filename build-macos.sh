#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --release
bundle=target/release/President.app
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp target/release/president "$bundle/Contents/MacOS/president"
exe="$bundle/Contents/MacOS/president"
iconv=$(/usr/bin/otool -L "$exe" | awk '/\/nix\/store\/.*libiconv\.2\.dylib/ {print $1}')
if [[ -n "$iconv" ]]; then
    /usr/bin/install_name_tool -change "$iconv" /usr/lib/libiconv.2.dylib "$exe"
fi
cp assets/OFL.txt "$bundle/Contents/Resources/"
python3 - <<'PY'
from pathlib import Path
import plistlib
from struct import pack
contents = Path("target/release/President.app/Contents")
info = dict(CFBundleExecutable="president", CFBundleName="President",
            CFBundleIdentifier="game.president.cardclub", CFBundlePackageType="APPL",
            CFBundleVersion="1", CFBundleShortVersionString="0.1.0",
            CFBundleIconFile="President.icns", NSHighResolutionCapable=True)
(contents / "Info.plist").write_bytes(plistlib.dumps(info))
png = Path("web/icon-512.png").read_bytes()
icon = b"icns" + pack(">I", len(png) + 16) + b"ic09" + pack(">I",len(png)+8) + png
(contents / "Resources/President.icns").write_bytes(icon)
PY
/usr/bin/codesign --force --sign - "$bundle"
/usr/bin/codesign --verify --strict "$bundle"
