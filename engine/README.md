# The Ento-zon engine

A command, written in [Rattle](https://github.com/anthropics/rattle), that reads sanitized events and prints one line of JSON about them, or answers Entomatica's host as an add-on. It opens no file but the one that `replay` is given, opens no connection, starts no process, calls no provider, and keeps nothing after it ends.

**Status: it builds on x86-64 Linux, passes its tests on synthetic input, and Rattle's own compiler has proved it memory safe.** That its totals are right is tested and not proved. **It can't run as an Entomatica add-on yet:** Entomatica's Linux sandbox refuses one system call that every Rattle program needs, as [integration.md](integration.md) explains. With that call allowed, Entomatica's own host ran it in its sandbox. [transcript.md](transcript.md) shows it running, [toolchain.md](toolchain.md) says how it is built and what has to be trusted, and [integration.md](integration.md) has the open contract questions.

## Commands

| Command | What it does |
|---|---|
| `ento-zon version --json` | Prints the version, the pinned toolchain and the features that exist |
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

65,536 bytes in a frame with its line feed, 16 levels of nesting, 64 members in an object, 128 letters, digits, `_` and `-` in an identifier, 5 streams, 4,096 events, and counters up to 9,007,199,254,740,991. At the 4,097th event the run stops, with exit status 6. It never samples or drops any. The table of events takes 3.8 MB, and the engine works in the 128 MiB of address space that Entomatica allows.

## How it is built up

| File | Responsibility |
|---|---|
| `os/lib.rt` | Opening, reading, writing, the command line and the memory for the table of events. The only file with `unsafe`. |
| `src/bytes.rt` | Reads and writes by index, each with a check |
| `src/framing.rt` | Splits the input into frames in one fixed buffer |
| `src/json.rt` | Checks a whole frame before anything is read from it |
| `src/event.rt` | Turns a frame into a typed event, from closed lists of fields and words |
| `src/ledger.rt` | Keeps the latest payload of each event, and each stream's place |
| `src/accounting.rt` | Sums and differences that are exact or absent |
| `src/summary.rt` | Works out the totals from the ledger |
| `src/run.rt`, `src/text.rt` | Counts what became of each frame, and prints the result |
| `src/hosted.rt` | The session with a host |

Specification 02 describes a correction as taking the old contribution out and putting the new one in. Here the ledger keeps only the payload, and totals are worked out from it at the end. The result is the same, with no running total that could keep an old value.

## Proof status

| Claim | Status |
|---|---|
| The engine has no undefined behavior, for any input | **Proved on 2026-12-27** by Rattle's own compiler with `ci/prove.sh`, given [what Rattle trusts](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md). It is about a build of `src/` in Rattle's Rust dialect, with `proof/host.rs` in place of `os/lib.rt`. |
| The engine never stops on an overflow or a bad index, and its totals are right | **Not proved.** In the proved build such a fault would stop the program and not corrupt it. The source has no contracts yet. |
| The program that `ci/build.sh engine` makes is memory safe | **Not proved.** Stage 0 checks no proof about the source, and this build has the unsafe code of `os/lib.rt`. |
| A redelivered event changes nothing, and a checked sum is never above its bound | Proved by AnTT about a small model in `model/`: 11 declarations, with no axiom or hole. Nothing links that model to the source. |
| The machine code matches the compiled form that stage 0 made | AnTT checks this in each build, for a program that never faults. |
| It behaves as described on synthetic input | Tested: `tests/run.sh` has 81 cases, one of which is the 35 sessions of `tests/host.py`, and all pass with stage 0's build, the full compiler's and the proved one. `tests/fuzz.py` compared the full compiler's build with a second implementation of the rules on 130,813 random inputs, and none differed. It doesn't cover sessions. |
| It works with Entomatica's host | Tested on 2026-12-27 with `src/addons` of `r-spring/entomatica@3f5be6c`, in that repository's own tests. Over plain pipes it passes as it is. In the Linux sandbox it passes only with `rt_sigprocmask` allowed. |

`tests/run.sh PROGRAM` needs Bash, `jq`, Python 3 and an x86-64 Linux build of the engine. For the proved build, set `BUILD=safety-proved`.
