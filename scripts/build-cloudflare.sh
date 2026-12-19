#!/usr/bin/env bash
# Cloudflare Workers Builds, repository root, Linux x86_64. Wrangler deploys separately.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

if ! command -v rustup >/dev/null; then
    curl --proto '=https' --tlsv1.2 -fsSL --retry 3 https://sh.rustup.rs |
        sh -s -- -y --profile minimal --no-modify-path --default-toolchain stable
fi
rustup target add wasm32-unknown-unknown
rustc --version

# Pin the build tool and verify the release archive before executing it.
tools_dir="$(mktemp -d)"
trap 'rm -rf "$tools_dir"' EXIT
curl --proto '=https' --tlsv1.2 -fsSL --retry 3 \
    'https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz' \
    -o "$tools_dir/trunk.tar.gz"
echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $tools_dir/trunk.tar.gz" | sha256sum -c -
tar -xzf "$tools_dir/trunk.tar.gz" -C "$tools_dir" trunk
export PATH="$tools_dir:$PATH"
trunk --version

# Only the client binary is selected in index.html. Trunk installs the matching
# wasm-bindgen CLI, fingerprints the JS/WASM pair and copies the assets.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=z
export CARGO_PROFILE_RELEASE_DEBUG=false
export CARGO_TERM_QUIET=true
trunk build --release --locked
# These are offline contact sheets and an art reference, never game assets.
rm -rf dist/assets/images/save/emiya
test -s dist/index.html
test -s dist/assets/config/gameplay_tuning.ron
test ! -e dist/save_data.json
shopt -s nullglob
wasm=(dist/*.wasm)
js=(dist/*.js)
(( ${#wasm[@]} == 1 && ${#js[@]} >= 1 ))
test -s "${wasm[0]}"
test -s "${js[0]}"
# Trunk pairs its compressed payload with a browser DecompressionStream.
# Check both sides before letting Wrangler replace a working release.
grep -q 'DecompressionStream' dist/index.html
gzip -t "${wasm[0]}"
gzip -l "${wasm[0]}"
if [[ -n "$(find dist -type f -size +25M -print -quit)" ]]; then
    echo "These files exceed the Workers static asset limit:" >&2
    find dist -type f -size +25M -print >&2
    exit 1
fi
wc -c dist/index.html "${js[@]}" "${wasm[@]}"
