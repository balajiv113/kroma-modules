#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
root=$PWD
revision=$(cat kroma-version)
checkout=$root/.build/kroma
modules=(modules/*/module.json)
if [[ $# -gt 0 ]]; then
    [[ $# == 1 && $1 =~ ^[a-z0-9][a-z0-9.-]+$ ]] || exit 2
    modules=("modules/$1/module.json")
fi
[[ -f ${modules[0]} ]] || { echo 'No matching module' >&2; exit 1; }

if [[ ! -e "$checkout/.git" ]]; then
    git init -q "$checkout"
fi
if ! git -C "$checkout" cat-file -e "$revision^{commit}" 2>/dev/null; then
    git -C "$checkout" fetch --depth=1 https://github.com/kromatv/kroma.git "$revision"
fi
git -C "$checkout" checkout --quiet --detach "$revision"
cd "$checkout"
bun install --frozen-lockfile --ignore-scripts --silent
rustup target add wasm32-wasip2

build_module() (
    module=${1%/module.json}
    id=${module##*/}
    [[ $id =~ ^[a-z0-9][a-z0-9.-]+$ ]] || exit 2
    bun -e 'if (JSON.parse(await Bun.file(process.argv[1]).text()).id !== process.argv[2]) process.exit(1)' "$root/$1" "$id"
    mkdir "$module"
    trap 'rm -rf "$module"' EXIT
    rsync -a --exclude target --exclude node_modules --exclude .git "$root/$module/" "$module/"
    if [[ -d "$module/ui" ]]; then
        bun -e 'if (JSON.parse(await Bun.file(process.argv[1]).text()).feRemote?.module !== "./remoteEntry.js") throw Error(`${process.argv[1]} must declare feRemote.module for Kroma to load the UI`)' "$module/module.json"
        bun run gen:types
        mkdir -p "$module/node_modules/@types"
        ln -s "$checkout/packages/module-sdk/node_modules/@types/react" "$module/node_modules/@types/react"
    fi
    cargo test --locked --manifest-path "$module/server/Cargo.toml" --target-dir "target/tests/$id"
    bun run kroma check "$module"
    bun run kroma build "$module"
    mkdir -p "$root/dist/$id"
    cp "dist/modules/$id.kmod"* "$root/dist/$id/"
)

for manifest in "${modules[@]}"; do
    build_module "$manifest"
done
