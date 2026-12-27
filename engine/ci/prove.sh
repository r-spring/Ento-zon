#!/usr/bin/env bash
# prove.sh: asks Rattle's own compiler to prove that the engine is memory safe, and then tests the program that
# comes with the proof. For a fresh x86-64 Linux machine with 32 GiB, and not for a workstation.
#
# It proves a copy of src/ that differs from the original in three ways:
#   - it is in Rattle's Rust dialect, where an overflow or a bad index stops the program and isn't undefined
#   - it uses proof/host.rs in place of os/lib.rt, so none of its code is unsafe
#   - `version` says that it is proved safe
#
# RATTLE_COMPILER is the compiler, RATTLE_REPO a whole checkout of the pinned source, and BASE a folder for the rest.

set -euo pipefail

RATTLE=3237c1496bb7566637d2bacf51c67d8c984d4e56
BAZELISK=https://github.com/bazelbuild/bazelisk/releases/download/v1.31.0/bazelisk-linux-amd64
BAZELISK_SUM=37c6c243a5a0d2cb6a16a74012c108c47ae9eb5c0455251881e66e7f393a4ce1
engine=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
base=${BASE:-$HOME/rattle-proof}
mkdir -p "$base/out"

if [ ! -x "$base/bazelisk" ]; then
  curl -sSfL "$BAZELISK" -o "$base/bazelisk.new"
  echo "$BAZELISK_SUM  $base/bazelisk.new" | sha256sum --check --quiet
  chmod +x "$base/bazelisk.new"
  mv "$base/bazelisk.new" "$base/bazelisk"
fi

# A copy of its own, so that nothing here touches the checkout that the compiler is built in.
if [ ! -x "$base/repo/rattle/build/rattle" ]; then
  rm -rf "$base/repo"
  git clone --quiet --no-checkout "${RATTLE_REPO:?where the pinned source is}" "$base/repo"
  git -C "$base/repo" checkout --quiet --detach "$RATTLE"
  install -D "${RATTLE_COMPILER:?where the compiler is}" "$base/repo/rattle/build/rattle"
fi

program=$base/repo/rattle/ento
rm -rf "$program"
mkdir -p "$program/host/src"
cp -r "$engine/src" "$program/src"
cp "$engine/proof/host.rs" "$program/host/src/lib.rs"
sed -i 's/\bos::/host::/g' "$program"/src/*.rt
sed -i -e 's/^#!\[targets(.*/#![dialect(Rust)]\n&/' -e 's/stage0-unproved/safety-proved/' "$program/src/main.rt"
grep -q '^#!\[dialect(Rust)\]$' "$program/src/main.rt"
cat > "$program/host/BUILD.bazel" <<'END'
load("//bazel:rules.bzl", "rattle_library")

rattle_library(
    name = "host",
    deps = ["//library/std"],
)
END
cat > "$program/BUILD.bazel" <<'END'
load("//bazel:rules.bzl", "rattle_binary")

rattle_binary(
    name = "ento_zon",
    # Its constants hold an `Option`, whose layout is known only in `core`.
    const_eval = True,
    # The usual 256 MiB doesn't fit in the 128 MiB of address space that Entomatica gives an add-on.
    table_space = 16777216,
    deps = [
        "//ento/host",
        "//library/std",
    ],
)
END

cd "$base/repo/rattle"
bazel() {
  local command=$1
  shift
  # With --batch, no server outlives the command.
  "$base/bazelisk" --batch "$command" --color=no --curses=no --show_progress_rate_limit=30 \
    --local_resources=cpu="${JOBS:-$(nproc)}" --local_resources=memory="${PROOF_MEMORY:-24000}" "$@"
}

start=$SECONDS
echo "== a trial of each function"
bazel run //ento:ento_zon.dev
echo "== the trial took $((SECONDS - start)) s, with the library's proofs"
start=$SECONDS
echo "== the whole program"
bazel build //ento:ento_zon
echo "== the verdict took $((SECONDS - start)) s"
install bazel-bin/ento/ento_zon "$base/out/ento-zon-proved"
ls -l "$base/out/ento-zon-proved"
sha256sum "$base/out/ento-zon-proved"
BUILD=safety-proved "$engine/tests/run.sh" "$base/out/ento-zon-proved"
