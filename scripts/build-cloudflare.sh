#!/usr/bin/env bash
# Cloudflare Workers Builds, repository root, Linux x86_64. Wrangler deploys separately.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

if ! command -v rustup >/dev/null; then
    curl --proto '=https' --tlsv1.2 -fsSL --retry 3 https://sh.rustup.rs |
        sh -s -- -y --profile minimal --no-modify-path --default-toolchain stable
fi
rustup target list --installed | grep -qx wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown
rustc --version

# Pin the build tool and verify the release archive before executing it.
if ! command -v trunk >/dev/null || [[ "$(trunk --version)" != "trunk 0.22.2" ]]; then
    tools_dir="$(mktemp -d)"
    trap 'rm -rf "$tools_dir"' EXIT
    curl --proto '=https' --tlsv1.2 -fsSL --retry 3 \
        'https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz' \
        -o "$tools_dir/trunk.tar.gz"
    echo "26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  $tools_dir/trunk.tar.gz" | sha256sum -c -
    tar -xzf "$tools_dir/trunk.tar.gz" -C "$tools_dir" trunk
    export PATH="$tools_dir:$PATH"
fi
trunk --version

# Only the client binary is selected in index.html. Trunk installs the matching
# wasm-bindgen CLI, fingerprints the JS/WASM pair and copies the assets.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=z
export CARGO_PROFILE_RELEASE_DEBUG=false
export CARGO_TERM_QUIET=true
# The browser can reuse media across code-only releases. Change the directory
# whenever a file or its relative path changes, including in a dirty checkout.
digest="$(find assets -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum)"
export EMIYASHIRO_WEB_ASSETS="assets-${digest:0:16}"
trunk build --release --locked
# These are offline contact sheets and an art reference, never game assets.
rm -rf dist/assets/images/save/emiya
# Retired portraits and the offline animation workspace are not used by the client.
rm -rf dist/assets/images/characters/{Rin,iliya,med,saber,sakura,teacher}_idle* \
    dist/assets/images/characters/sakura_jk dist/assets/images/characters/shirou_hf_concept_sprite_*.jpg
test -s dist/index.html
test -s dist/assets/config/gameplay_tuning.ron
for file in assets/levels/*.ldtk assets/images/levels/folk/*.png assets/images/return_tide/* assets/audio/sfx/return_tide/*.ogg; do
    cmp "$file" "dist/$file"
done
test ! -e dist/save_data.json
shopt -s nullglob
wasm=(dist/*.wasm)
js=(dist/*.js)
(( ${#wasm[@]} == 1 && ${#js[@]} >= 1 ))
test -s "${wasm[0]}"
test -s "${js[0]}"
# Use the exact same URL for HTML preloads and Bevy fetches. Leave index.html
# revalidating so a new release immediately picks up the new filenames.
mv dist/assets "dist/$EMIYASHIRO_WEB_ASSETS"
sed -i "s|href=\"assets/|href=\"$EMIYASHIRO_WEB_ASSETS/|g" dist/index.html
test -s "dist/$EMIYASHIRO_WEB_ASSETS/images/levels/dusk_coast.png"
grep -q "$EMIYASHIRO_WEB_ASSETS/images/levels/dusk_coast.png" dist/index.html
for file in "${wasm[@]}" "${js[@]}" "dist/$EMIYASHIRO_WEB_ASSETS/*"; do
    printf '/%s\n  Cache-Control: public, max-age=31536000, immutable\n' "${file#dist/}"
done > dist/_headers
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
