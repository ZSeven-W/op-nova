#!/bin/bash
set -euo pipefail
"$1" cc -target x86_64-windows-gnu -Os -s -municode -Wl,--subsystem,windows "$2" -o "$3" -lgdi32 -luser32 -lmsimg32
