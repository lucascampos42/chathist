#!/usr/bin/env bash
# Regenera assets/icon.png, icon.ico, icon.icns, os PNGs do hicolor e o banner
# do README a partir dos SVGs em assets/. Requer ImageMagick (magick) com
# suporte a SVG (librsvg) e python3.
set -euo pipefail
cd "$(dirname "$0")/.."

magick -background none assets/icon.svg -resize 1024x1024 -depth 8 -strip assets/icon.png
magick -background none -density 96 assets/banner.svg -strip assets/banner.png

for size in 16 32 48 64 128 256 512 1024; do
    mkdir -p "assets/icons/hicolor/${size}x${size}/apps"
    magick -background none assets/icon.svg -resize "${size}x${size}" -strip \
        "assets/icons/hicolor/${size}x${size}/apps/chathist.png"
done

magick assets/icon.png -define icon:auto-resize=256,128,64,48,32,16 -strip assets/icon.ico

python3 - <<'PY'
import struct
import subprocess

# Cada entrada do .icns carrega um PNG; os tipos cobrem 16 a 512 em @1x e @2x.
types = {
    "ic11": 32, "ic12": 64, "ic07": 128, "ic13": 256,
    "ic08": 256, "ic14": 512, "ic09": 512, "ic10": 1024,
}
entries = []
for kind, size in types.items():
    png = subprocess.run(
        ["magick", "assets/icon.png", "-resize", f"{size}x{size}", "-strip", "png:-"],
        check=True, capture_output=True,
    ).stdout
    entries.append(kind.encode("ascii") + struct.pack(">I", len(png) + 8) + png)

body = b"".join(entries)
with open("assets/icon.icns", "wb") as fh:
    fh.write(b"icns" + struct.pack(">I", len(body) + 8) + body)
PY

echo "ícones regenerados em assets/"
