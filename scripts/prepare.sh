#!/bin/bash
# Fetch the exact public sources needed by the Rust path dependencies.
set -euo pipefail
cd "$(dirname "$0")/.."
oprev=54ac9121cefda9e7e4cbe41e361fc3b5dc70b68b
dest=".deps/op"
if [[ -f "$dest/docs/examples/linked-panel.op" && -f "$dest/.ready" && "$(cat "$dest/.ready")" == "$oprev" ]]; then exit 0; fi
mkdir -p .deps
work=$(mktemp -d "$PWD/.deps/prepare.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
export GIT_TERMINAL_PROMPT=0
extract_sources() {
    local project=$1 rev=$2 repo=$3 target=$4
    shift 4
    mkdir -p "$target"
    if [[ -z "$repo" ]]; then
        repo="$work/$project.git"
        git init -q "$repo"
        git -C "$repo" remote add origin "https://github.com/ZSeven-W/$project.git"
        git -C "$repo" fetch -q --no-tags --filter=blob:none --depth=1 origin "$rev"
        # Only request the blobs in the dependency closure, in one round trip.
        git -C "$repo" ls-tree -r "$rev" -- "$@" | awk '$2=="blob"{print $3}' | sort -u |
            git -C "$repo" -c fetch.negotiationAlgorithm=noop fetch -q --no-tags \
                --no-write-fetch-head --no-recurse-submodules --stdin origin
        git -C "$repo" ls-tree -rz "$rev" -- "$@" | git -C "$repo" update-index -z --index-info
        git -C "$repo" -c core.autocrlf=false checkout-index --all --prefix="$target/"
    else
        [[ "$(git -C "$repo" rev-parse --verify "$rev^{commit}")" == "$rev" ]]
        git -C "$repo" archive "$rev" -- "$@" | tar -x -C "$target"
    fi
}
extract_sources op-studio "$oprev" "${OP_REPO:-}" "$work/op" Cargo.toml LICENSE \
    docs/examples/{linked-panel,cad-gear,cad-rotor,cad-console,cad-wrench}.op \
    crates/op-{ai,ai-skills,editor-core,editor-ui,i18n,util}
# The Studio commit pins both sources. Read the gitlink without cloning submodules.
studio_repo="${OP_REPO:-$work/op-studio.git}"
jianrev=$(git -C "$studio_repo" ls-tree "$oprev" -- vendor/jian | awk '$1=="160000" && $2=="commit" {print $3}')
if [[ ! "$jianrev" =~ ^[0-9a-f]{40}$ ]]; then
    echo "Missing vendor/jian gitlink in OP Studio $oprev" >&2
    exit 1
fi
extract_sources jian "$jianrev" "${JIAN_REPO:-}" "$work/op/vendor/jian" Cargo.toml LICENSE \
    crates/jian-{a11y,core,gpu,kit,ops-schema,render,scene,text,ui,widgets} assets
printf '%s\n' "$oprev" > "$work/op/.ready"
if [[ -e "$dest" ]]; then
    if [[ ! -f "$dest/.ready" ]]; then
        echo "Unrecognized directory $dest. Move it aside before preparing dependencies." >&2
        exit 1
    fi
    mv "$dest" "$work/previous"
fi
mv "$work/op" "$dest"
