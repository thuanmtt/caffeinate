#!/usr/bin/env bash
# Builds dist/Caffeinate.app (universal: Apple Silicon + Intel) and
# dist/Caffeinate-<version>.zip, the file the Homebrew cask downloads.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=13.0

for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --target "$target"
done

app=dist/Caffeinate.app
rm -rf dist
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/Caffeinate" \
    target/aarch64-apple-darwin/release/Caffeinate \
    target/x86_64-apple-darwin/release/Caffeinate
sed "s/__VERSION__/$version/g" assets/Info.plist > "$app/Contents/Info.plist"
cp assets/AppIcon.icns "$app/Contents/Resources/"

# Ad-hoc signature: required on Apple Silicon, not a Developer ID.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

ditto -c -k --keepParent "$app" "dist/Caffeinate-$version.zip"
shasum -a 256 "dist/Caffeinate-$version.zip"
