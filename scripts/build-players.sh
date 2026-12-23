#!/bin/bash
# Produce the native runtime templates once for all three editor hosts.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p out/players
cc -O2 -std=c11 native/linux.c -o out/players/NovaPlayer-linux-x64 $(pkg-config --cflags --libs gtk+-3.0) -lm
x86_64-w64-mingw32-gcc -std=c11 -O2 -s -static -municode -mwindows native/windows.c -o out/players/NovaPlayer.exe -lgdi32 -luser32 -lmsimg32
