#!/usr/bin/env bash
# run.sh PROGRAM: feeds synthetic frames to the engine, and compares what it prints and returns.
#
# It needs Bash, jq, Python 3 and the GNU tools. Every input is made here or comes from specs/fixtures, and none is real.

set -uo pipefail
export LC_ALL=C

program=$(realpath "${1:?the program to test}")
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
fixtures=$here/../../specs/fixtures
scratch=$(mktemp -d)
trap 'rm -r "$scratch"' EXIT
cases=0 failures=0

# expect NAME COMMAND STATUS FILTER: runs the engine on standard input. The jq filter has to hold of its output.
expect() {
  local name=$1 command=$2 wanted=$3 filter=$4 status=0
  cases=$((cases + 1))
  timeout 60 "$program" "$command" --stdin > "$scratch/out" 2> "$scratch/err" || status=$?
  if [ "$status" != "$wanted" ]; then
    fail "$name: it returned $status, not $wanted"
  elif [ "$(wc -l < "$scratch/out")" != 1 ] || ! jq -e "$filter" "$scratch/out" > /dev/null 2>&1; then
    fail "$name: not true of the output: $filter"
  fi
}

fail() {
  failures=$((failures + 1))
  printf 'FAIL %s\n' "$1"
  head -c 2000 "$scratch/out"
  head -c 500 "$scratch/err"
}

# ---- Frames

# frame SEQUENCE TOPIC RECORD [STREAM]
frame() { printf '{"method":"event","params":{"stream":"%s","seq":%s,"topic":"%s","record":%s}}\n' "${4:-s1}" "$1" "$2" "$3"; }

# state SEQUENCE TASK EVENT REVISION STATE MILLISECONDS
state() { frame "$1" task.lifecycle "{\"task_id\":\"$2\",\"event_id\":\"$3\",\"revision\":$4,\"state\":\"$5\",\"elapsed_ms\":$6}"; }

# verdict SEQUENCE TASK EVENT REVISION VERDICT PASSED
verdict() { frame "$1" task.outcome "{\"task_id\":\"$2\",\"event_id\":\"$3\",\"revision\":$4,\"verdict\":\"$5\",\"check_pass_count\":$6,\"check_fail_count\":0,\"correction_count\":0,\"interruption_class\":\"none\",\"evidence_kind\":\"check\"}"; }

# metric NAME UNIT VALUE, where the value may be null
metric() {
  if [ "$3" = null ]; then
    printf '"%s":{"value":null,"unit":"%s","method":"unknown","reason":"absent_marker"}' "$1" "$2"
  else
    printf '"%s":{"value":%s,"unit":"%s","method":"reported","reason":null}' "$1" "$3" "$2"
  fi
}

# usage SEQUENCE TASK EVENT CALL INPUT CACHED WRITTEN OUTPUT REASONING
usage() {
  frame "$1" turn.usage "{\"task_id\":\"$2\",\"event_id\":\"$3\",\"revision\":1,\"run_id\":\"r1\",\"prompt_id\":\"p1\",\"turn_id\":\"u1\",\"call_id\":\"$4\",$(
    metric input tokens "$5"),$(metric cache_read tokens "$6"),$(metric cache_write tokens "$7"),$(
    metric output tokens "$8"),$(metric reasoning tokens "$9"),$(
    metric reasoning_ms ms null),$(metric elapsed_ms ms null),$(metric tool_wait_ms ms null)}"
}

good=$(state 1 t1 e1 1 running 0)
withheld='.coverage == "incomplete" and .total == null and .tasks == null and .verdict == null and .states.done == null'

# refused NAME CODE FRAME: the frame alone is refused for this reason, and a good one after it is still read.
refused() {
  printf '%s\n%s\n' "$3" "$good" > "$scratch/in"
  expect "$1" validate 3 '.rejected == 1 and .accepted == 1 and .frames == 2 and .reasons == ["rejected_frames"]' < "$scratch/in"
  [ "$(cat "$scratch/err")" = "frame 1: $2" ] || fail "$1: the reason isn't $2"
}

# ---- The shared fixture

selected='{frames, unique_events, duplicates, amendments, unique_calls, input, cache_read, cache_write, output, total, fresh,
  reasoning, non_reasoning_output, reasoning_ms, served_effort, task_elapsed_ms, verdict, check_pass_count, eligible_for_live_selection}'
wanted=$(jq -c "$selected" "$fixtures/expected.json")
expect fixture summarize 0 "$selected == $wanted" < "$fixtures/events.jsonl"
expect fixture-coverage summarize 0 '.coverage == "complete" and .reasons == [] and .states.done == 1 and .tasks == 1
  and .unknown_calls.reasoning_ms == 2' < "$fixtures/events.jsonl"
expect fixture-validation validate 0 '.accepted == 7 and .duplicates == 1 and .rejected == 0' < "$fixtures/events.jsonl"
cp "$scratch/out" "$scratch/first"
"$program" validate --stdin < "$fixtures/events.jsonl" | cmp -s - "$scratch/first" || fail "fixture: two runs differ"

aggregate='del(.frames, .accepted, .duplicates, .amendments, .stale)'
"$program" summarize --stdin < "$fixtures/events.jsonl" | jq -c "$aggregate" > "$scratch/once"
cat "$fixtures/events.jsonl" "$fixtures/events.jsonl" > "$scratch/in"
expect replay summarize 0 "$aggregate == $(cat "$scratch/once") and .duplicates == 8 and .stale == 1" < "$scratch/in"

# ---- Order and delivery

{ usage 1 t1 a1 c1 10 4 0 5 1; state 2 t1 a2 1 done 7; usage 3 t2 b1 c2 20 0 0 6 0; state 4 t2 b2 1 failed 9; } > "$scratch/in"
expect two-roots summarize 0 '.total == 41 and .fresh == 37 and .tasks == 2 and .states.done == 1 and .states.failed == 1
  and .task_elapsed_ms == 16 and .verdict == null and .check_pass_count == null' < "$scratch/in"
jq -c "del(.frames)" "$scratch/out" > "$scratch/once"
{ usage 1 t2 b1 c2 20 0 0 6 0; state 2 t2 b2 1 failed 9; usage 3 t1 a1 c1 10 4 0 5 1; state 4 t1 a2 1 done 7; } > "$scratch/in"
expect shuffled-roots summarize 0 "del(.frames) == $(cat "$scratch/once")" < "$scratch/in"

expect short-reads summarize 0 '.total == 190 and .frames == 8' < <(
  head -c 700 "$fixtures/events.jsonl"; sleep 0.2; tail -c +701 "$fixtures/events.jsonl" | head -c 1; sleep 0.2
  tail -c +702 "$fixtures/events.jsonl")

{ state 1 t1 e1 1 running 0; state 3 t1 e2 1 done 5; } > "$scratch/in"
expect sequence-gap summarize 5 "$withheld and .reasons == [\"sequence_gap\"]" < "$scratch/in"
{ state 1 t1 e1 1 running 0; state 2 t1 e1 3 done 5; } > "$scratch/in"
expect revision-gap summarize 5 "$withheld and .reasons == [\"revision_gap\"] and .held == 1" < "$scratch/in"
{ cat "$scratch/in"; state 3 t1 e1 2 review 4; state 4 t1 e1 3 done 5; } > "$scratch/more"
expect revision-recovery summarize 0 '.states.done == 1 and .held == 1 and .task_elapsed_ms == 5' < "$scratch/more"
state 1 t1 e1 2 done 5 > "$scratch/in"
expect first-revision summarize 5 "$withheld and .reasons == [\"revision_gap\"]" < "$scratch/in"
{ state 1 t1 e1 1 running 0; state 2 t1 e1 1 done 5; } > "$scratch/in"
expect conflict summarize 5 "$withheld and .reasons == [\"conflict\"] and .conflicting == 1" < "$scratch/in"
{ state 1 t1 e1 1 running 0; state 2 t2 e1 2 done 5; } > "$scratch/in"
expect moved-event summarize 5 "$withheld and .reasons == [\"conflict\"]" < "$scratch/in"
{ usage 1 t1 e1 c1 10 0 0 5 0; usage 2 t1 e2 c1 10 0 0 5 0; } > "$scratch/in"
expect shared-call summarize 5 "$withheld and .reasons == [\"shared_call\"]" < "$scratch/in"
{ usage 1 t1 e1 c1 10 0 0 5 0; usage 2 t2 e2 c1 10 0 0 5 0; usage 3 t1 e3 c1 10 0 0 5 0 | sed 's/"r1"/"r2"/'; } > "$scratch/in"
expect same-name-in-other-runs summarize 0 '.unique_calls == 3 and .total == 45' < "$scratch/in"
expect empty summarize 5 "$withheld and .reasons == [\"empty_input\"]" < /dev/null

# ---- Unknown values

{ usage 1 t1 e1 c1 10 0 0 5 1; usage 2 t1 e2 c2 10 0 0 null null; } > "$scratch/in"
expect unknown-output summarize 0 '.coverage == "complete" and .input == 20 and .output == null and .total == null
  and .fresh == null and .unknown_calls.output == 1 and .task_elapsed_ms == null' < "$scratch/in"
{ usage 1 t1 e1 c1 10 0 0 5 1; usage 2 t1 e2 c2 10 0 0 5 1 | sed 's/"input":{"value":10,"unit":"tokens","method":"reported"/"input":{"value":10,"unit":"tokens","method":"estimated"/'; } > "$scratch/in"
expect estimate summarize 0 '.coverage == "complete" and .input == null and .total == null and .output == 10
  and .estimated_calls.input == 1 and .unknown_calls.input == 0' < "$scratch/in"
usage 1 t1 e1 c1 10 0 3 5 1 > "$scratch/in"
expect cache-writes summarize 0 '.cache_write == 3 and .input == 10 and .total == null and .fresh == null' < "$scratch/in"
{ verdict 1 t1 e1 1 pass 2; verdict 2 t2 e2 1 unreviewed 1; } > "$scratch/in"
expect mixed-verdicts summarize 0 '.verdict == null and .check_pass_count == 3' < "$scratch/in"

# ---- Refusals

largest=9007199254740991
state 1 t1 e1 1 running $largest > "$scratch/in"
expect largest summarize 0 ".task_elapsed_ms == $largest" < "$scratch/in"
refused too-large bad_counter "$(state 1 t1 e0 1 running 9007199254740992)"
refused negative bad_counter "$(state 1 t1 e0 1 running -1)"
refused fraction bad_counter "$(state 1 t1 e0 1 running 1.0)"
refused exponent bad_counter "$(state 1 t1 e0 1 running 1e3)"
refused leading-zero syntax "$(state 1 t1 e0 1 running 01)"
refused text-counter wrong_type "$(state 1 t1 e0 1 running '"1"')"
refused revision-zero bad_counter "$(state 1 t1 e0 0 running 1)"
refused long-identifier bad_identifier "$(state 1 "$(printf 'x%.0s' {1..129})" e0 1 running 1)"
refused dotted-identifier bad_identifier "$(state 1 t.1 e0 1 running 1)"
refused empty-identifier bad_identifier "$(state 1 '' e0 1 running 1)"
refused duplicate-key duplicate_key "$(state 1 t1 e0 1 running '1,"state":"done"')"
refused escaped-duplicate duplicate_key "$(state 1 t1 e0 1 running '1,"st\u0061te":"done"')"
refused unknown-field unknown_field "$(state 1 t1 e0 1 running '1,"title":"SECRET"')"
if grep -q SECRET "$scratch/out" "$scratch/err"; then fail "unknown-field: the input is repeated"; fi
refused missing-field missing_field '{"method":"event","params":{"stream":"s1","seq":1,"topic":"task.lifecycle"}}'
refused no-value syntax "$(state 1 t1 e0 1 running '')"
refused not-an-object syntax '[]'
refused empty-line syntax ''
refused after-the-end syntax "$(state 1 t1 e0 1 running 1) {}"
refused control-byte syntax "$(state 1 $'t\t1' e0 1 running 1)"
refused bad-utf8 syntax "$(state 1 $'t\xff' e0 1 running 1)"
refused overlong-utf8 syntax "$(state 1 $'t\xc0\xaf' e0 1 running 1)"
refused half-a-pair syntax "$(state 1 't\ud800' e0 1 running 1)"
nested() { printf '{"x":%s1%s}' "$(printf '[%.0s' $(seq "$1"))" "$(printf ']%.0s' $(seq "$1"))"; }
refused too-deep too_deep "$(nested 16)"
refused reasoning-over-output inconsistent "$(usage 1 t1 e0 c1 10 0 0 5 6)"
refused cached-over-input inconsistent "$(usage 1 t1 e0 c1 10 11 0 5 1)"
members() { printf '{"a0":1'; for ((i = 1; i < $1; i++)); do printf ',"a%d":1' "$i"; done; printf '}'; }
refused too-many-members too_many_members "$(members 65)"

# unsupported NAME CODE FRAME
unsupported() {
  printf '%s\n%s\n' "$3" "$good" > "$scratch/in"
  expect "$1" validate 4 '.unsupported == 1 and .accepted == 1 and .reasons == ["unsupported_frames"]' < "$scratch/in"
  [ "$(cat "$scratch/err")" = "frame 1: $2" ] || fail "$1: the reason isn't $2"
}
unsupported other-method unknown_method '{"id":"h1","method":"hello","params":{"protocol":1}}'
unsupported reply unknown_method '{"id":"a1","result":{"cursor":"c1"}}'
unsupported deep-enough unknown_method "$(nested 15)"
unsupported many-members unknown_method "$(members 64)"
unsupported other-topic unknown_topic "$(frame 1 task.shape '{}')"
unsupported other-state unknown_value "$(state 1 t1 e0 1 cancelled 1)"

# ---- What Entomatica's protocol 1 sends

longest=$(printf 'x%.0s' {1..128})
{ state 1 "$longest" "$longest" 1 starting 0; state 2 t2 e2 1 queued 0; } > "$scratch/in"
expect protocol-words summarize 0 '.states.starting == 1 and .states.queued == 1 and .tasks == 2' < "$scratch/in"

# ---- Limits

# padded BYTES: a good frame with blanks, so that it has this many bytes with its line feed.
padded() { printf '%s%*s\n' "$good" $(($1 - ${#good} - 1)) ''; }
{ padded 65536; state 2 t1 e2 1 done 5; } > "$scratch/in"
expect longest-frame summarize 0 '.states.done == 1 and .frames == 2' < "$scratch/in"
{ padded 65537; state 1 t1 e2 1 done 5; } > "$scratch/in"
expect oversized validate 3 '.rejected == 1 and .accepted == 1 and .frames == 2' < "$scratch/in"
[ "$(cat "$scratch/err")" = "frame 1: oversized" ] || fail "oversized: another reason"
{ padded 300000; state 1 t1 e2 1 done 5; } > "$scratch/in"
expect far-oversized validate 3 '.rejected == 1 and .accepted == 1 and .frames == 2' < "$scratch/in"
printf '%s' "$good" > "$scratch/in"
expect truncated summarize 3 "$withheld and .rejected == 1 and .accepted == 0" < "$scratch/in"

{ usage 1 t1 e1 c1 $largest 0 0 5 1; usage 2 t1 e2 c2 $largest 0 0 5 1; } > "$scratch/in"
expect overflow summarize 6 "$withheld and .reasons == [\"overflow\"]" < "$scratch/in"
for ((i = 1; i <= 4097; i++)); do state $i "t$i" "e$i" 1 done 1; done > "$scratch/many"
head -n 4096 "$scratch/many" > "$scratch/in"
expect full summarize 0 '.states.done == 4096 and .tasks == 4096 and .task_elapsed_ms == 4096' < "$scratch/in"
expect over-full summarize 6 "$withheld and .reasons == [\"capacity\"] and .unique_events == 4096" < "$scratch/many"
for ((i = 1; i <= 6; i++)); do frame 1 task.lifecycle "{\"task_id\":\"t\",\"event_id\":\"e$i\",\"revision\":1,\"state\":\"done\",\"elapsed_ms\":1}" "s$i"; done > "$scratch/in"
expect six-streams validate 6 '.reasons == ["capacity"] and .accepted == 5' < "$scratch/in"

# ---- The command line

# command STATUS ARGUMENT...
command() {
  local wanted=$1 status=0
  shift
  cases=$((cases + 1))
  "$program" "$@" > "$scratch/out" 2> "$scratch/err" < /dev/null || status=$?
  [ "$status" = "$wanted" ] || fail "ento-zon $*: it returned $status, not $wanted"
}
command 0 version --json
jq -e '.features == {validate: true, summarize: true, replay: true, addon: true} and .build == $build' --arg build "${BUILD:-stage0-unproved}" \
  "$scratch/out" > /dev/null || fail "version: the features are wrong"
command 2
command 2 validate
command 2 summarize --stdin more
command 2 replay
command 2 replay --input
command 2 replay --input ''
command 2 replay --input "$fixtures/events.jsonl" more
command 2 addon --stdio more
command 2 addon --stdio --expect-states 0,0,0,0,0
command 2 addon --stdio --expect-states 0,0,0,0,0,x
command 5 addon --stdio

# ---- Files

"$program" summarize --stdin < "$fixtures/events.jsonl" > "$scratch/wanted"
command 0 replay --input "$fixtures/events.jsonl"
cmp -s "$scratch/out" "$scratch/wanted" || fail "replay: it differs from the same input on stdin"
ln -s "$(realpath "$fixtures/events.jsonl")" "$scratch/link"
mkfifo "$scratch/pipe"
for it in "$scratch/link" "$scratch/pipe" "$scratch" /dev/null "$scratch/missing"; do
  command 6 replay --input "$it"
  [ ! -s "$scratch/out" ] && grep -q '^cannot_open: ' "$scratch/err" || fail "replay: $(basename "$it") was not refused"
done

# ---- The session with a host

cases=$((cases + 1))
python3 "$here/host.py" "$program" > "$scratch/out" 2> "$scratch/err" || fail "host.py: a session differs"
grep ' sessions' "$scratch/out"

# Unsafe code stays in os/lib.rt, where it can be read in a minute.
if grep -lw unsafe "$here"/../src/*.rt; then fail "unsafe code outside os/lib.rt"; fi

echo "$cases cases, $failures failures"
[ "$failures" = 0 ]
