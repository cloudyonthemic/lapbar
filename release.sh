#!/bin/sh
# Makes the download, a disk image in build/release. It isn't signed with an Apple developer account,
# so macOS blocks the first launch until the user allows it. docs/install.md says how.
set -eu
cd "$(dirname "$0")"

out=build/release
rm -rf "$out"
mkdir -p "$out/disk"
app=$out/disk/Lapbar.app
# The compiled shaders remember where they were built, and that shouldn't be anyone's home folder.
CARGO_TARGET_DIR="${TMPDIR:-/tmp}/lapbar-release" OUT="$out/disk" ./build.sh
if strings "$app/Contents/MacOS/lapbar" | grep -m1 "$HOME"; then
    echo "The app contains the path of your home folder." >&2
    exit 1
fi
# With this feature, an agent could answer for the person.
if strings "$app/Contents/MacOS/lapbar" | grep -m1 LAPBAR_TEST; then
    echo "The app answers questions by itself. That is only for tests." >&2
    exit 1
fi
codesign --verify --strict --deep "$app"

# dmgbuild arranges the window without opening Finder.
tools=build/tools
[ -x "$tools/bin/dmgbuild" ] || {
    /usr/bin/python3 -m venv "$tools"
    "$tools/bin/pip" -q install --require-hashes --no-deps -r assets/disk.requirements.txt
}
"$tools/bin/dmgbuild" -s assets/disk.settings.py -D app="$app" Lapbar "$out/Lapbar.dmg" >/dev/null
rm -rf "$out/disk"
(cd "$out" && shasum -a 256 Lapbar.dmg | tee Lapbar.dmg.sha256)
