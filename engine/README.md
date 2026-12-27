# The Ento-zon engine

A command that reads sanitized events and prints one line of JSON about them, or answers Entomatica's host as an add-on. It opens no file but the one that `replay` is given, opens no connection, starts no process, calls no provider, and keeps nothing after it ends.

**Status: not written yet.** It will be written in Rust, with its totals checked by machine proof (Kani, and Verus where that isn't enough), so that it runs on Windows and Linux alike. This file says what it has to do, and `tests/` checks that of any build. [integration.md](integration.md) has the open contract questions.

## Commands

| Command | What it does |
|---|---|
| `ento-zon version --json` | Prints the version, the toolchain and the features that exist |
| `ento-zon validate --stdin` | Checks each frame, and counts what was accepted, repeated, refused and unsupported |
| `ento-zon summarize --stdin` | Does the same, and adds the totals |
| `ento-zon replay --input FILE` | The same as `summarize`, from a file |
| `ento-zon addon --stdio` | Answers a host in Entomatica's protocol 1 until it says to stop |

`replay` takes a regular file. It refuses a path that is itself a link, a folder, a pipe or a device, with `cannot_open` and exit status 6.

Entomatica starts an add-on under the bare name `addon` with no arguments, and that starts a session too. `--expect-states` after `addon --stdio` is for tests: it takes six counts, in the order of the states, and the exit status is 5 if the session ends with others.

| Exit status | Meaning |
|---|---|
| 0 | All of the input was used, and coverage is complete |
| 2 | Wrong command |
| 3 | Some frame was malformed |
| 4 | Some frame used a method, topic or word that this version doesn't know |
| 5 | Nothing was malformed, but something is missing or contradicts itself |
| 6 | A limit was reached, or opening, reading or writing failed |

A session ends with 0 after the host's `shutdown`, even if a revision was missing: `health` has told the host so. It ends with 5 if the host closes the pipe without a `shutdown`, refuses a request, skips a sequence number or contradicts an earlier record.

## What the output means

- **A total is exact or null.** If anything was refused, skipped or in conflict, every total is null, and `reasons` says why. The counts of frames stay.
- **Unknown is never 0.** If one call has no reading for a metric, that metric's total is null and `unknown_calls` counts it. The coverage is still complete, since a stated unknown is a fact.
- **An estimate is never added in.** If one call only estimates a metric, that metric's total is null and `estimated_calls` counts it.
- **A call is one task, run and call ID together.** Two events for the same one withhold every total.
- **A repeat adds nothing.** An event is known by its ID and not by its place in the stream. The next revision replaces the last one.
- **A gap stays visible.** A skipped sequence number is never forgiven in the same run. A skipped revision is, once the missing one and its successors have come.
- **Nothing from the input is printed.** Standard error has codes and frame numbers, for the first 20 refusals. Standard output has counters and words from the engine's own lists.
- `total` is input and output. `fresh` is that without what was read from a cache. Reasoning is a part of output. `task_elapsed_ms` adds up the last recorded time of each task, so it isn't wall time when tasks overlap.

## A session with the host

The host's greeting has to come first, with protocol 1 and the one topic `task.lifecycle`. The engine then asks for the snapshot page by page, subscribes from its cursor, and acknowledges each change after it is in the ledger. It has one acknowledgement under way at a time, and the next one covers all that came since. `health` says `active`, or `stale` once a revision was missing. The engine never asks for anything a second time, so a gap or a contradiction ends the session.

A session tells the host nothing about totals, since protocol 1 has no message for them.

## Limits

65,536 bytes in a frame with its line feed, 16 levels of nesting, 64 members in an object, 128 letters, digits, `_` and `-` in an identifier, 5 streams, 4,096 events, and counters up to 9,007,199,254,740,991. At the 4,097th event the run stops, with exit status 6. It never samples or drops any. As an add-on the engine has to work in the 128 MiB of address space that Entomatica allows.

## Tests

`tests/run.sh PROGRAM` has 81 cases, one of which is the 35 sessions of `tests/host.py`. It needs Bash, `jq`, Python 3 and a Linux build of the engine. `tests/fuzz.py` compares a build with a second implementation of the rules on random input, and doesn't cover sessions. `tests/transcript.sh` prints each command with its output.

An earlier engine passed all of these on 2026-12-27. It isn't in this repository any more.
