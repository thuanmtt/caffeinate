#!/usr/bin/env bash
# Builds dist/Caffeinate.app (universal: Apple Silicon + Intel) and
# dist/Caffeinate-<version>.zip, the file the Homebrew cask downloads.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Build number shown as "Version 0.1.0 (12)" in About: the commit count, so it
# only goes up. A shallow clone would count wrong, so refuse to guess.
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo "Shallow clone: fetch full history (actions/checkout fetch-depth: 0)" >&2
    exit 1
fi
build=$(git rev-list --count HEAD)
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
sed -e "s/__VERSION__/$version/g" -e "s/__BUILD__/$build/g" assets/Info.plist > "$app/Contents/Info.plist"
cp assets/AppIcon.icns "$app/Contents/Resources/"

# Ad-hoc signature: required on Apple Silicon, not a Developer ID.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

ditto -c -k --keepParent "$app" "dist/Caffeinate-$version.zip"
shasum -a 256 "dist/Caffeinate-$version.zip"
