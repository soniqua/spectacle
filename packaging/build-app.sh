#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
MACOSX_DEPLOYMENT_TARGET=27.3 cargo build --release --locked --target-dir target

assets=packaging/assets
bundle=build/Spectacle.app
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 755 target/release/spectacle "$bundle/Contents/MacOS/spectacle"
cp packaging/Info.plist "$bundle/Contents/Info.plist"
cp "$assets/StatusItem.png" "$assets/StatusItem@2x.png" "$bundle/Contents/Resources/"

sips -s format icns "$assets/AppIcon.png" \
    --out "$bundle/Contents/Resources/Spectacle.icns" >/dev/null
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
printf '%s\n' "$bundle"
