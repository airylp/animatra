#!/usr/bin/env sh
# Builds the browser viewer into target/web-dist. Run it before building the application, which
# includes the result in the program. Installs nothing outside target/ except the Rust target.
set -eu
cd "$(dirname "$0")/.."
TARGET="${CARGO_TARGET_DIR:-$PWD/target}"
VERSION="$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')"
BINDGEN="$TARGET/tools/bin/wasm-bindgen"
rustup target add wasm32-unknown-unknown
if [ "$("$BINDGEN" --version 2>/dev/null)" != "wasm-bindgen $VERSION" ]; then
    CARGO_TARGET_DIR="$TARGET/tools/build" cargo install wasm-bindgen-cli --version "$VERSION" --locked --force --root "$TARGET/tools"
fi
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo build --locked -p animatra-web --profile web --target wasm32-unknown-unknown
rm -rf "$TARGET/web-dist"
"$BINDGEN" --target web --no-typescript --remove-name-section --remove-producers-section --out-name viewer --out-dir "$TARGET/web-dist" "$TARGET/wasm32-unknown-unknown/web/animatra_web.wasm"
gzip -9 -n "$TARGET/web-dist/viewer_bg.wasm" "$TARGET/web-dist/viewer.js"
ls -l "$TARGET/web-dist"
