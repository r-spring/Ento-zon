#!/usr/bin/env bash
# full-N.sh: a job that waits for rattle.sh to make the second stage of Rattle's own compiler, which is the first
# that is whole, and then builds and tests the engine of in/engine-N.tar with it. The later stages are the same
# compiler, optimized, so it doesn't wait for them.

set -euo pipefail

job=$(basename "$0" .sh)
folder=$HOME/$job
export BASE=$HOME/stage0 RATTLE_COMPILER=$HOME/rattle/rattle/build/stage2/rattle
mkdir -p "$folder" "$RESULTS/$job"
tar -xf "$IN/engine-${job##*-}.tar" -C "$folder"

until [ -x "$RATTLE_COMPILER" ]; do
  # Without this it would keep the machine up for nothing.
  if [ -e "$IN/../done/rattle" ]; then echo "error: rattle.sh ended without that compiler" >&2; exit 1; fi
  sleep 20
done
# If a later stage fails, this one can still be used.
cp "$RATTLE_COMPILER" "$RESULTS/$job/rattle-stage2"
status=0
"$folder/engine/ci/build.sh" full || status=$?
cp "$BASE/out/ento-zon-full" "$RESULTS/$job/" || true
exit "$status"
