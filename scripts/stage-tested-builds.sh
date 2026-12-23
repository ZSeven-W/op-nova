#!/bin/bash
# Optional maintainer path when GitHub's Mac pool is busy. It creates a draft,
# never a public release. Only a workflow dispatch on main may consume this ZIP.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
revision=$(git rev-parse HEAD)
[[ "$(cat out/ci/COMMIT)" = "$revision" ]]
[[ -z "$(git status --porcelain --untracked-files=no)" ]]
[[ "$(gh api "repos/$repo/commits/main" --jq .sha)" = "$revision" ]]
tag="ci-input-$revision"
bundle="$PWD/out/$tag.zip"
(cd out/ci && zip -q -X -9 "$bundle" COMMIT OP-Forge-*-macOS-arm64.zip Orbital-Defense-*.zip Orbital-Defense-*.exe)
digest=$(shasum -a 256 "$bundle" | awk '{print $1}')
gh release create "$tag" --repo "$repo" --target "$revision" --draft --title "Private CI input $revision" --notes "Temporary verification input. Do not publish." "$bundle"
asset=$(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[0].apiUrl' | awk -F/ '{print $NF}')
[[ "$asset" =~ ^[0-9]+$ ]]
echo "Temporary draft $tag / asset $asset / SHA-256 $digest"
gh workflow run ci.yml --repo "$repo" --ref main -f asset_id="$asset" -f sha256="$digest"
