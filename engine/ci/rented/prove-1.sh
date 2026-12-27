#!/usr/bin/env bash
# prove-N.sh: a job that runs ci/prove.sh of in/engine-N.tar with the second stage of Rattle's own compiler, once
# rattle.sh has made it. Rattle's proofs of its library are checked once, and kept for the versions after it.

set -euo pipefail

job=$(basename "$0" .sh)
folder=$HOME/$job
export BASE=$HOME/proof RATTLE_REPO=$HOME/rattle RATTLE_COMPILER=$HOME/rattle/rattle/build/stage2/rattle
mkdir -p "$folder" "$RESULTS/$job"
tar -xf "$IN/engine-${job##*-}.tar" -C "$folder"

until [ -x "$RATTLE_COMPILER" ]; do
  # Without this it would keep the machine up for nothing.
  if [ -e "$IN/../done/rattle" ]; then echo "error: rattle.sh ended without that compiler" >&2; exit 1; fi
  sleep 20
done
# The later stages of the compiler go first.
export JOBS=${JOBS:-12} PROOF_MEMORY=${PROOF_MEMORY:-48000}
status=0
nice -n 5 "$folder/engine/ci/prove.sh" || status=$?
cp "$BASE/out/ento-zon-proved" "$RESULTS/$job/" || true
exit "$status"
