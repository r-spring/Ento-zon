#!/usr/bin/env bash
# engine-N.sh: a job that builds the engine from in/engine-N.tar and tests it. Each new version of the source gets
# the next number. The checker and Rattle's source are fetched once, and kept for the versions after it.

set -euo pipefail

job=$(basename "$0" .sh)
folder=$HOME/$job
export BASE=$HOME/stage0 JOBS=${JOBS:-8}
mkdir -p "$folder"
tar -xf "$IN/$job.tar" -C "$folder"

# rattle.sh installs Rust for both.
until [ -e "$HOME/toolchain-ready" ]; do sleep 5; done
source "$HOME/.cargo/env"
cd "$folder"
engine/ci/build.sh antt
status=0
engine/ci/build.sh model || status=$?
engine/ci/build.sh engine || status=$?
mkdir -p "$RESULTS/$job"
cp "$BASE/out/ento-zon" "$RESULTS/$job/" || true
[ "$status" != 0 ] || engine/tests/transcript.sh "$BASE/out/ento-zon" > "$RESULTS/$job/transcript.txt" || status=$?
for it in proof.log errors skipped uncompiled stubs; do cp "$BASE/work/$it" "$RESULTS/$job/" 2> /dev/null || true; done
exit "$status"
