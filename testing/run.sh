#!/bin/sh
# Builds everything for the end-to-end test and runs it. See end-to-end.py.
set -eu
cd "$(dirname "$0")/.."
# Homebrew may have an older Rust that comes first.
[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"
mkdir -p build/testing
for name in shop web-shop fake-agent; do
    [ "build/testing/$name" -nt "testing/$name.swift" ] || swiftc "testing/$name.swift" -o "build/testing/$name"
done
cargo build -p seatbelt --features self-answering
exec /usr/bin/python3 testing/end-to-end.py
