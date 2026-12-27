#!/bin/bash
# Build a test harness without shipping the benchmark in the editor.
set -euo pipefail
cd "$(dirname "$0")/../.."
scripts/prepare.sh
cargo test --locked --release --no-run --message-format=json-render-diagnostics |
    python3 -c '
import json,sys
paths=[]
for line in sys.stdin:
    item=json.loads(line)
    if item.get("executable") and item["profile"]["test"] and item["target"]["name"]=="op-nova":
        paths.append(item["executable"])
if len(paths)!=1:
    raise SystemExit("Cannot identify Nova test executable")
print(paths[0])
'
