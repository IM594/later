#!/bin/bash
# Everything that can be checked without the user's own data and without asking a model.
set -euo pipefail
cd "$(dirname "$0")"
jobs=()
node app/check.js & jobs+=($!)
cargo fmt --all --check & jobs+=($!)
{ cargo clippy --quiet --package later-core --all-targets -- --deny clippy::correctness --deny clippy::suspicious && cargo test --quiet --package later-core; } & jobs+=($!)
result=0
for job in "${jobs[@]}"; do wait "$job" || result=1; done
exit $result
