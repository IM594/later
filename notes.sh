#!/bin/bash
# Usage: ./notes.sh version prints the version in app/Cargo.toml; ./notes.sh 0.0.1 prints what CHANGELOG.md says about it, and fails when that is nothing.
set -euo pipefail
cd "$(dirname "$0")"
[ "$1" != version ] || { sed -n 's/^version = "\(.*\)"$/\1/p' app/Cargo.toml | head -1; exit; }
notes="$(awk -v heading="## $1" '$0 == heading { found = 1; next } /^## / { found = 0 } found' CHANGELOG.md)"
[ -n "${notes//[[:space:]]/}" ] || { echo "later: CHANGELOG.md says nothing about $1" >&2; exit 1; }
printf '%s\n' "$notes"
