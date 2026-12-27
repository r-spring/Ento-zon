#!/usr/bin/env bash
# build.sh STEP: builds and checks the engine on a fresh x86-64 Linux machine. Not for a workstation.
#
#   antt     fetches the pinned Rattle source and builds its proof checker, AnTT
#   model    checks the proofs in engine/model with that checker
#   engine   compiles engine/os and engine/src with Rattle's stage 0, and runs engine/tests
#   full     does the same with Rattle's own compiler, which has to be at RATTLE_COMPILER. It checks types and
#            borrows as the language defines them, but proves nothing here either.
#
# BASE is the folder for everything that is fetched or built. Its path can't have a space.

set -euo pipefail

RATTLE=3237c1496bb7566637d2bacf51c67d8c984d4e56
BASE=${BASE:-$HOME/rattle-stage0}
source_folder=$BASE/repo
engine=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export ANTT=$BASE/bin/antt

# The parts of the source that AnTT's build and stage 0 read. It leaves out Mathlib, std's code and the examples.
fetch() {
  if [ ! -e "$source_folder/.git" ]; then
    git clone --quiet --filter=blob:none --no-checkout --depth 1 https://github.com/anthropics/rattle.git "$source_folder"
    git -C "$source_folder" fetch --quiet --depth 1 --filter=blob:none origin "$RATTLE"
  fi
  git -C "$source_folder" sparse-checkout set --no-cone --stdin < "$engine/ci/rattle-paths"
  git -C "$source_folder" checkout --quiet --detach "$RATTLE"
  [ "$(git -C "$source_folder" rev-parse HEAD)" = "$RATTLE" ]
}

# measured NAME COMMAND...: runs a step, and prints its time and the memory of its largest process.
measured() {
  local name=$1 start=$SECONDS status=0
  shift
  if [ -x /usr/bin/time ]; then
    /usr/bin/time --format "$name: %E elapsed, %M KiB in the largest process" "$@"
  else
    "$@" || status=$?
    echo "$name: $((SECONDS - start)) s elapsed" >&2
    return "$status"
  fi
}

build_antt() {
  fetch
  [ -x "$ANTT" ] && return
  rustup toolchain install "$(sed -n 's/^channel = "\(.*\)"/\1/p' "$source_folder/antt/rust-toolchain.toml")" --profile minimal
  # The documented quicker build. Its checker is the same, and about a tenth slower.
  cd "$source_folder/antt"
  CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_TARGET_DIR=$BASE/target \
    measured "antt build" cargo build --release --locked --package antt
  install -D "$BASE/target/release/antt" "$ANTT"
}

check_model() {
  fetch
  local project=$BASE/model
  rm -rf "$project"
  mkdir -p "$project"
  cp -r "$engine/model/src" "$project/src"
  printf '{"name": "model", "mounts": {"std": "%s", "native": "%s"}, "native-extensions": ["nat"]}\n' \
    "$source_folder/antt/lib" "$source_folder/antt/lib/native" > "$project/antt-project.json"
  # A hole, an error or an axiom fails this. It uses no cache.
  cd "$project"
  measured "model proofs" "$ANTT" check --no-cache src
}

build_engine() {
  fetch
  mkdir -p "$BASE/out" "$BASE/antt-cache"
  local crates=$BASE/engine
  rm -rf "$crates" "$BASE/work"
  mkdir -p "$crates"
  cp -r "$engine/os" "$engine/src" "$crates"
  # Each line has a crate, its root file and the crates that it uses. All of them use core.
  printf '%s\n' "core $source_folder/rattle/library/core/src/lib.rt" "os $crates/os/lib.rt" \
    "ento_zon $crates/src/main.rt os" > "$BASE/crates"

  export ANTT_CACHE_DIR=$BASE/antt-cache WORK=$BASE/work JOBS=${JOBS:-3} JOB_MEMORY=${JOB_MEMORY:-4}
  local status=0
  measured "stage 0" "$source_folder/rattle/reference/stage0/stage0.sh" --unproved "$BASE/crates" "$BASE/out/ento-zon" ||
    status=$?

  # Stage 0 goes on without an item that it can't translate. None of the engine's may be missing.
  if [ -e "$WORK/skipped" ] && grep -E ' (os|ento_zon)::' "$WORK/skipped"; then status=1; fi
  if [ -e "$WORK/uncompiled" ] && grep -E '^(os|ento_zon)::' "$WORK/uncompiled"; then status=1; fi
  [ "$status" = 0 ] || { echo "error: stage 0 didn't compile all of the engine" >&2; exit 1; }

  ls -l "$BASE/out/ento-zon"
  sha256sum "$BASE/out/ento-zon"
  measured "engine tests" "$engine/tests/run.sh" "$BASE/out/ento-zon"
}

build_full() {
  local compiler library=$source_folder/rattle/library
  compiler=$(realpath "${RATTLE_COMPILER:?where the compiler is}")
  fetch
  mkdir -p "$BASE/out"
  measured "Rattle's own compiler" "$compiler" build --unproved --crate-name ento_zon --output "$BASE/out/ento-zon-full" \
    --table-space 16777216 \
    --library-crates core,os "core=$library/core/src/lib.rt" "os=$engine/os/lib.rt,core" "ento_zon=$engine/src/main.rt,core,os"
  ls -l "$BASE/out/ento-zon-full"
  sha256sum "$BASE/out/ento-zon-full"
  measured "engine tests" "$engine/tests/run.sh" "$BASE/out/ento-zon-full"
}

case ${1:-} in
  antt) build_antt ;;
  model) check_model ;;
  engine) build_engine ;;
  full) build_full ;;
  *) sed -n '2,10s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2 ;;
esac
