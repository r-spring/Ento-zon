# 02 · Ento-zon standalone Rattle engine

**Outcome** — Feed the same sanitized events to a standalone executable and the isolated add-on. Both return the same counts, unknowns and coverage gaps. Removing either application leaves the other usable. No provider access, board database, network service or editor runtime belongs in the engine.

## Independent starting assignment

Own Ento-zon engine/ only, including engine/tests and engine/README.md. Read the shared examples under specs/fixtures. Start with events.jsonl on stdin. Use a fake host that emits only the protocol messages in 01. Do not edit host code, root build settings, the lock manifest in the repository root, other lanes or shared examples. Request new contract fields through the integration owner. Produce a command transcript with synthetic data and a pinned toolchain proposal before asking for host access.

## E1 · Establish the toolchain boundary

The baseline repository eeeea22 contains a plan and contract snapshot. Start with original Rattle code. At the reviewed [https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56) revision the target is x86-64 Linux. Recheck before selecting a compiler. Treat the compiler front end, runtime assumptions, kernel and host transport as separate trust boundaries. A verified backend does not establish application correctness.

1. Inventory required compiler, prover, standard library, license, runtime and CI runner dependencies. Record exact revisions and reproducible invocation in engine/toolchain.md. Ask the integration owner to wire one remote job with read-only permissions and no provider secrets.
2. Prove feasibility using a program that reads a bounded frame, validates unsigned decimal counters, adds safely and emits a one-line summary. Capture build, proof, runtime and unsupported features independently. Never call an unproved component verified.
3. If bounded I/O, JSON support or proof tooling is missing, isolate the missing primitive in an interface note. Keep pure Rattle functions independently reviewable. No substitution of a second implementation language without a design decision.
4. Target Linux first. Windows standalone may use manually supplied sanitized input under WSL2 after review. Do not mount user or board folders into a hosted process. Windows hosted capability stays unavailable until the isolation gate in 01 passes.

## E2 · Command contracts

The following names are proposals. Specify them before implementing a CLI parser. No subcommand implicitly starts collection or a provider.

| Command | Input and result | Failure behavior |
|---|---|---|
| ento-zon version --json | Build version, wire versions, toolchain revision and supported features | Report unavailable features honestly |
| ento-zon validate --stdin | Check framing, typed fields, counters, IDs and revision order. Emit accepted, rejected, duplicate and unsupported counts. | Nonzero on any invalid record, no persistence |
| ento-zon summarize --stdin | Consume the same stream, return one aggregate JSON object at EOF | Suppress affected metrics or whole summary on incomplete input, emit reason and coverage |
| ento-zon replay --input FILE | Explicit sanitized regular file, same reducer and output as stdin | Reject links, devices, raw transcripts and unsupported schemas |
| ento-zon addon --stdio | Private host pipes, hello then subscriptions and ACKs | Reject unrecognized frames, close on lost trust or EOF. No fallback to file input |

Propose exit 0 for complete processing, 2 for usage, 3 for malformed input, 4 for unsupported version, 5 for incomplete coverage or data conflict, 6 for resource or I/O failure. Keep stdout machine-readable and stderr limited to stable codes and ordinal positions. Do not echo offending values. A valid unknown metric is a coverage fact. It does not make an otherwise complete transport invalid.

## E3 · Functional core and proof obligations

Organize code by responsibility inside engine/. The integration owner decides how packages are linked after the toolchain spike.

| Unit | Pure contract | Evidence |
|---|---|---|
| framing | Split LF frames without reading beyond the supplied slice. Count bytes including delimiter. | Short reads, exact limit, oversized input and truncated final line |
| decode | Convert only allowed keys into typed variants. Reject duplicate keys, noncanonical numbers and unbounded nesting. | Schema table covering every required, optional and forbidden field |
| identity | Keep event identity scoped to dataset and grant epoch. Preserve opaque strings verbatim only inside local memory. | Same ID across two scopes cannot merge |
| reduce | Apply revisions exactly once to a logical record. Retain missing-state counts separately from measured totals. | Repeat input is idempotent, replacing a value never adds both versions |
| accounting | Checked addition and subtraction with explicit overflow and counter-reset results | Exhaustive boundary examples including zero and max integer |
| summarize | Deterministic ordering and no private or unrecognized field in output | Golden summary across file and protocol modes |
| protocol | State machine permits records only after matching hello and accepted grants | Revoked, malformed, foreign and late messages cannot mutate state |

Use unsigned 64-bit counters with checked arithmetic. For JSON interoperability, require integer values within 0 through 9,007,199,254,740,991 on the wire. Fail closed if a sum cannot be represented. Express fractions as numerator and denominator plus unit. A zero denominator yields null and a reason. Round only in presentation.

## E4 · Deterministic reducer

1. Validate the full frame before changing state. Route topic through a fixed table. Ignore transport sequence only for logical identity. Track a separate contiguous watermark per stream.
2. Key a record by scope, epoch and event ID. First revision must be 1 unless explicitly loading a snapshot. An identical typed payload at the same revision is a duplicate. A conflicting payload at the same revision quarantines that identity. A lower revision cannot overwrite the latest value.
3. For a contiguous correction, remove the old contribution and apply the new one as one transition. A skipped revision flags a gap until recovery. If subtraction, validation or addition fails, retain the prior valid state and mark the aggregate ineligible.
4. Keep run totals, per-call deltas and parent-inclusive totals in separate ledgers. Only the nonoverlapping path selected in 03 contributes to cost. Track per-metric observed, unknown, duplicate and excluded counts. Preserve enough lineage to explain the choice locally.
5. Proposed memory guard for the first pilot is 4,096 unique active records or 32 MiB of state, whichever comes first. Confirm actual allocation under the sandbox. Never silently sample or evict. On exhaustion emit incomplete coverage, withhold ACK for the unprocessed record and stop. Partition completed roots only at explicit boundaries.

## E5 · Host connection and storage

The hosted engine has no persistent storage permission in protocol 1. The trusted host owns approved retention and replay of sanitized inputs. The standalone user may redirect an explicit summary to a chosen destination. No ambient search for logs, wallets, existing telemetry or home folders. An exported file is no longer governed by host deletion.

Use example ID ento.zon with task.lifecycle required. Request task.shape, run.model, turn.usage and task.outcome as independent optional topics. Show exactly what will be unavailable if a grant is withheld. With only lifecycle access produce lifecycle counts. No fabricated usage, quality score or inferred permission.

ACK after the in-memory transition succeeds. Mark the mode volatile. A crash loses volatile aggregates. Reset to an empty epoch and rebuild from retained authorized history if available. An ACK never proves durable storage. Expose accepted and dropped counts through health. Protocol 1 does not permit arbitrary results back into the board. Use standalone summary for detailed review until a separately approved typed result channel exists.

## E6 · Release sequence and failure policy

- **E1 candidate** supplies the toolchain note, smallest bounded program and a list of trusted assumptions. Block package signing while provenance or licensing is unresolved.
- **E2 candidate** validates and summarizes the shared fixture. Expect 2 distinct calls, 1 duplicate, 190 total tokens, 90 fresh and 7 reasoning. Reasoning is included in output. Keep duration unknown. Corrupt fixtures remain in the lane's own test folder.
- **E3 candidate** replays shuffled independent roots and a corrected verdict. Compare final typed aggregates, excluding only transport IDs and run timestamps. A gap must remain visible.
- **E4 candidate** runs under the fixture host, then on an approved native target. Compare standalone and hosted reducers before discarding volatile state via a test-only in-memory assertion. No extra production endpoint.
- **Release** requires a signed immutable package, platform evidence from 01, a documented uninstall path, deterministic fixture results, proof status and unsupported configurations. On regression disable the package digest and allow explicit rollback to a previously reviewed build with fresh consent. Preserve source records subject to retention. Never rewrite history to fit an older schema.
