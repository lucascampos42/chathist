#!/usr/bin/env bash
# Regenera assets/icon.png, icon.ico, icon.icns e os PNGs do hicolor a partir de
# assets/logo.png. Requer ImageMagick (magick) e python3.
set -euo pipefail
cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# O logo tem o emblema em cima e o letreiro embaixo: recorta só o emblema.
magick assets/logo.png -crop 1000x650+268+0 +repage "$tmp/emblem.png"

magick -size 1024x1024 gradient:'#171527-#08070d' "$tmp/gradient.png"
magick -size 1024x1024 xc:none -fill white \
    -draw "roundrectangle 0,0,1023,1023,210,210" "$tmp/mask.png"
magick "$tmp/gradient.png" "$tmp/mask.png" \
    -alpha off -compose CopyOpacity -composite "$tmp/background.png"
magick "$tmp/background.png" \( "$tmp/emblem.png" -resize 900x \) \
    -gravity center -composite -depth 8 -strip assets/icon.png

for size in 16 32 48 64 128 256 512 1024; do
    mkdir -p "assets/icons/hicolor/${size}x${size}/apps"
    magick assets/icon.png -resize "${size}x${size}" -strip \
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
