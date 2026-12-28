#!/bin/sh
# Builds build/Lapbar.app.
#
#   ./build.sh          as small and fast as it gets (takes a few minutes)
#   ./build.sh quick    the same app, built faster
#   ./build.sh icon     redraws assets/AppIcon.icns
#
# macOS ties the Accessibility permission to the signature. Without SIGN_ID, the app is signed ad hoc,
# and every new build has to be switched on again in System Settings.
set -eu
cd "$(dirname "$0")"
# Homebrew may have an older Rust that comes first.
[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"

if [ "${1:-}" = icon ]; then
    set=build/AppIcon.iconset
    mkdir -p "$set"
    swift assets/icon.swift build/icon.png
    for size in 16 32 128 256 512; do
        sips -z $size $size build/icon.png --out "$set/icon_${size}x$size.png" >/dev/null
        sips -z $((size * 2)) $((size * 2)) build/icon.png --out "$set/icon_${size}x$size@2x.png" >/dev/null
    done
    iconutil -c icns "$set" -o assets/AppIcon.icns
    rm -r "$set"
    echo "Drew assets/AppIcon.icns"
    exit
fi

profile=dist
[ "${1:-}" = quick ] && profile=release
export MACOSX_DEPLOYMENT_TARGET=14.0
# Keeps the builder's home folder out of the app.
export RUSTFLAGS="--remap-path-prefix=$PWD=lapbar --remap-path-prefix=$HOME=home"
cargo build -p lapbar --profile $profile

app=${OUT:-build}/Lapbar.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "${CARGO_TARGET_DIR:-target}/$profile/lapbar" "$app/Contents/MacOS/lapbar"
strip -x "$app/Contents/MacOS/lapbar" 2>/dev/null
cp assets/AppIcon.icns LICENSE "$app/Contents/Resources/"
cp assets/Info.plist "$app/Contents/Info.plist"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" -c "Set :CFBundleVersion $version" \
    "$app/Contents/Info.plist"
codesign --force --sign "${SIGN_ID:--}" "$app"
echo "Built $app"
