#!/bin/bash
# Fetch the exact public sources needed by the Rust path dependencies.
set -euo pipefail
cd "$(dirname "$0")/.."
oprev=c0f8433121b75c0845e28c46d870f8fe5f5beb6e
# Keep Nova's UI on the latest Jian 3D world-sky lighting/clouds/fog/shadow-bias snapshot (ZSeven-W/jian#46).
jianrev=911b96c41b006429144f3affcc2a35fd0e806972
pins="$oprev $jianrev"
dest=".deps/op"
if [[ -f "$dest/docs/examples/linked-panel.op" && -f "$dest/vendor/jian/crates/jian-ui/Cargo.toml" &&
      -f "$dest/.ready" && "$(cat "$dest/.ready")" == "$pins" ]]; then exit 0; fi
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
extract_sources jian "$jianrev" "${JIAN_REPO:-}" "$work/op/vendor/jian" Cargo.toml LICENSE \
    crates/jian-{a11y,core,gpu,kit,ops-schema,render,scene,text,ui,widgets} assets
# The six path dependency constraints also need to admit the new workspace
# version. Change only that manifest in the staged export, never OP_REPO.
manifest="$work/op/crates/op-editor-ui/Cargo.toml"
awk '
    /^jian-.*path = "..\/..\/vendor\/jian\/crates\/jian-/ {
        replacements += sub(/version = "0\.2\.0"/, "version = \"0.5.0\"")
    }
    { print }
    END { if (replacements != 6) exit 1 }
' "$manifest" > "$work/ui.toml" || { echo "Review Studio Jian version constraints" >&2; exit 1; }
mv "$work/ui.toml" "$manifest"
printf '%s\n' "$pins" > "$work/op/.ready"
if [[ -e "$dest" ]]; then
    if [[ ! -f "$dest/.ready" ]]; then
        echo "Unrecognized directory $dest. Move it aside before preparing dependencies." >&2
        exit 1
    fi
    mv "$dest" "$work/previous"
fi
mv "$work/op" "$dest"
