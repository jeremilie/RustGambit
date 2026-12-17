#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=14.0
version=$(awk -F'"' '/^version =/{print $2; exit}' Cargo.toml)
cargo build --release --locked
mkdir -p dist
stage=$(mktemp -d dist/stage.XXXXXX)
app="$stage/RustGambit.app"
res="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$res"
cp target/release/rustgambit "$app/Contents/MacOS/"
cp assets/RustGambit.icns LICENSE THIRD_PARTY_NOTICES.md "$res/"
mkdir -p "$res/notices/geist"
cp assets/fonts/OFL.txt "$res/notices/geist/"
if [[ -n "${STOCKFISH_PATH:-}" ]]; then
    test -x "$STOCKFISH_PATH"
    mkdir -p "$res/engine" "$res/notices/stockfish"
    cp "$STOCKFISH_PATH" "$res/engine/stockfish"
    notices=${STOCKFISH_NOTICES:-$(dirname "$STOCKFISH_PATH")}
    for file in AUTHORS Copying.txt README.md; do
        cp "$notices/$file" "$res/notices/stockfish/"
    done
    codesign --force --sign - "$res/engine/stockfish"
fi
cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>RustGambit</string>
<key>CFBundleDisplayName</key><string>RustGambit</string>
<key>CFBundleExecutable</key><string>rustgambit</string>
<key>CFBundleIdentifier</key><string>org.rustgambit.desktop</string>
<key>CFBundleIconFile</key><string>RustGambit.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSScreenCaptureUsageDescription</key><string>Recognize the visible chessboard locally.</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --norsrc --keepParent "$app" "dist/RustGambit-$version-macOS-$(uname -m).zip"
if [[ -d dist/RustGambit.app ]]; then mv dist/RustGambit.app "$stage/previous.app"; fi
mv "$app" dist/
rmdir "$stage" 2>/dev/null || true
