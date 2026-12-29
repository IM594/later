#!/bin/bash
# Builds Later from this folder, puts it where apps live and lets agents write to it.
set -euo pipefail
cd "$(dirname "$0")"
if [ "$(uname)" = Darwin ]; then
  ./build.sh --bundles app
  app="$HOME/Applications/Later.app" command="$HOME/Applications/Later.app/Contents/Resources/later"
  mkdir -p "$HOME/Applications"
  # A copy inside another copy would be the result of copying onto an old one.
  rm -rf "$app"
  cp -R "${CARGO_TARGET_DIR:-app/target}/release/bundle/macos/Later.app" "$app"
else
  ./build.sh --bundles deb
  sudo apt-get install --yes --reinstall "$PWD/${CARGO_TARGET_DIR:-app/target}"/release/bundle/deb/*.deb
  command=/usr/lib/Later/later
fi
/usr/bin/python3 -I "$command" link on
echo "later: installed"
