#!/bin/sh
# ./run.sh watch   the taps only look
# ./run.sh drop    the taps swallow the fake agent's events
# Needs Accessibility for the terminal it runs in. Its clicks only go to its own dummy window, and
# only while nobody is using the Mac.
set -eu
cd "$(dirname "$0")"
out=../../../build/exp; mkdir -p "$out"
for name in dummy agent tap; do swiftc $name.swift -o "$out/$name"; done
cp run.py "$out/"; cd "$out"; /usr/bin/python3 run.py "${1:-watch}"
