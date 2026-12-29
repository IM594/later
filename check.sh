#!/bin/bash
# Everything that can be checked without the user's own data and without asking a model.
set -euo pipefail
cd "$(dirname "$0")"
python="$(command -v python3 || command -v python)"
[ "$(uname)" = Darwin ] && python=/usr/bin/python3
jobs=()
"$python" -I -X utf8 check.py & jobs+=($!)
"$python" -I -X utf8 check_collect.py & jobs+=($!)
[ -f app/check.js ] && { node app/check.js & jobs+=($!); }
{ cargo fmt --package later-core --check && cargo clippy --quiet --package later-core --all-targets -- --deny clippy::correctness --deny clippy::suspicious && cargo test --quiet --package later-core; } & jobs+=($!)
result=0
for job in "${jobs[@]}"; do wait "$job" || result=1; done
exit $result
