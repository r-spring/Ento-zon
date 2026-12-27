#!/usr/bin/env bash
# transcript.sh PROGRAM: runs the engine's commands on the synthetic frames in specs/fixtures, and prints each
# command with its output and exit status. engine/transcript.md is made from this.

set -uo pipefail
export LC_ALL=C

program=$(realpath "${1:?the program to run}")
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
fixtures=$(cd "$here/../../specs/fixtures" && pwd)
scratch=$(mktemp -d)
trap 'rm -r "$scratch"' EXIT
cd "$scratch"
cp "$fixtures/events.jsonl" .
# The same events, with the second frame cut short and the third missing.
{ sed -n 1p events.jsonl; echo '{"method":"event","params":{'; sed -n '4,$p' events.jsonl; } > damaged.jsonl

# show ARGUMENTS [INPUT]
show() {
  local status=0
  echo "\$ ento-zon $1${2:+ < $2}"
  # The arguments are separate words.
  "$program" $1 < "${2:-/dev/null}" 2>&1 || status=$?
  echo "(exit status $status)"
  echo
}

show "version --json"
show "validate --stdin" events.jsonl
show "summarize --stdin" events.jsonl
show "summarize --stdin" damaged.jsonl
show "replay --input events.jsonl"

echo "\$ python3 tests/host.py ento-zon --show"
python3 "$here/host.py" "$program" --show
