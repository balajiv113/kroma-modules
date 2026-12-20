#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
root=$PWD
revision=$(cat kroma-version)
checkout=${KROMA_CHECKOUT:-$root/.build/kroma}
module=modules/tv.kroma.tamilmv

if [[ ! -e "$checkout/.git" ]]; then
    git init -q "$checkout"
fi
if ! git -C "$checkout" cat-file -e "$revision^{commit}" 2>/dev/null; then
    git -C "$checkout" fetch --depth=1 https://github.com/kromatv/kroma.git "$revision"
fi
git -C "$checkout" checkout --quiet --detach "$revision"
cd "$checkout"
if [[ -e "$module" ]]; then
    echo "Expected a clean Kroma checkout without $module" >&2
    exit 1
fi
mkdir "$module"
trap 'rm -rf "$module"' EXIT
cp -R "$root"/{module.json,icon.svg,locales,migrations,points} "$module/"
mkdir "$module/server"
cp -R "$root"/server/{Cargo.toml,Cargo.lock,src} "$module/server/"
bun install --frozen-lockfile --ignore-scripts --silent
rustup target add wasm32-wasip2
cargo test --locked --manifest-path "$module/server/Cargo.toml" --target-dir target/tamilmv
bun run kroma check "$module"
bun run kroma build "$module"
mkdir -p "$root/dist"
cp dist/modules/tv.kroma.tamilmv.kmod* "$root/dist/"
