#!/usr/bin/env bash
# Monta chathist.app a partir do binário release. Rode no macOS, na raiz do repo.
set -euo pipefail
cd "$(dirname "$0")/../.."

cargo build --release
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
# O macOS só aceita números em CFBundleShortVersionString: tira o "-beta.N".
version=${version%%-*}
app="target/release/chathist.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/chathist "$app/Contents/MacOS/chathist"
cp assets/icon.icns "$app/Contents/Resources/icon.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>chathist</string>
	<key>CFBundleDisplayName</key>
	<string>chathist</string>
	<key>CFBundleIdentifier</key>
	<string>com.lucascampos42.chathist</string>
	<key>CFBundleExecutable</key>
	<string>chathist</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>${version}</string>
	<key>CFBundleVersion</key>
	<string>${version}</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST

echo "pronto: $app"
