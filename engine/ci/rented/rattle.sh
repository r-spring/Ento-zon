#!/usr/bin/env bash
# rattle.sh: a job that builds the whole Rattle compiler from the pinned source, as its README says.
#
# The documented time is four to six hours on 12 cores. It leaves some of the machine to the engine's own job.

set -euo pipefail

RATTLE=3237c1496bb7566637d2bacf51c67d8c984d4e56
cd "$HOME"
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
source "$HOME/.cargo/env"

git clone --quiet https://github.com/anthropics/rattle.git rattle
cd rattle
git checkout --quiet --detach "$RATTLE"
[ "$(git rev-parse HEAD)" = "$RATTLE" ]
(cd antt && rustup toolchain install && rustup target add x86_64-unknown-linux-musl)
touch "$HOME/toolchain-ready"

cd rattle
start=$SECONDS
JOBS=${JOBS:-20} /usr/bin/time --format "the compiler: %E elapsed, %M KiB in the largest process" ./bootstrap.sh
echo "built in $((SECONDS - start)) s"
mkdir -p "$RESULTS/rattle"
install build/rattle "$RESULTS/rattle/rattle"
