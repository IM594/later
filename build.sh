#!/bin/bash
# Usage: ./build.sh [more words for tauri build]. Builds Later for the system it runs on; the packages end up in app/target/release/bundle.
set -euo pipefail
cd "$(dirname "$0")/app"
# Windows has no Python of its own, so one goes into the package.
if [ "${OS:-}" = Windows_NT ] && [ ! -d python ]; then
  version=3.14.11
  curl -sSfL -o python.zip "https://www.python.org/ftp/python/$version/python-$version-embed-amd64.zip"
  echo "52b9775fe08eb7344068fb2ea161482cd78fdccbbe921603271cd60aaaec5964  python.zip" | sha256sum -c -
  mkdir unpacked
  /c/Windows/System32/tar.exe -xf python.zip -C unpacked
  mv unpacked python
  rm python.zip
fi
npx --yes @tauri-apps/cli@2.13.1 build "$@"
