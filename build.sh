#!/bin/bash
# Usage: ./build.sh [more words for tauri build]. Builds Later for the system it runs on; the packages end up in target/release/bundle.
set -euo pipefail
cd "$(dirname "$0")"
kind="$(rustc -vV | sed -n 's/^host: //p')"; ending=""; own=()
[ "${OS:-}" = Windows_NT ] && ending=.exe
for word in "$@"; do [ "${before:-}" = --target ] && kind="$word" && own=(--target "$word"); before="$word"; done
# The command goes into the package beside the app, and Tauri looks for it under a name that ends with the kind of computer.
mkdir -p app/command
out="${CARGO_TARGET_DIR:-target}"
if [ "$kind" = universal-apple-darwin ]; then
  for one in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --package later-core --target "$one"
    cp "$out/$one/release/later-command" "app/command/later-command-$one"
  done
  lipo -create -output "app/command/later-command-$kind" app/command/later-command-{aarch64,x86_64}-apple-darwin
else
  cargo build --release --package later-core ${own[@]+"${own[@]}"}
  cp "$out/${own[1]:+$kind/}release/later-command$ending" "app/command/later-command-$kind$ending"
fi
cd app
npx --yes @tauri-apps/cli@2.13.1 build --config '{ "bundle": { "externalBin": ["command/later-command"] } }' "$@"
