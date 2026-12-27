# 03 · Automatic measurement after consent

**Outcome** — For each eligible observation, answer what ran, what it consumed, how long it waited, how the task changed and which outcome was actually observed. Be able to explain an absent number. No monitoring outside approved scopes.

## Independent starting assignment

Own Entomatica src/measurement/ and tests/measurement/ only. Begin with a pure normalizer taking synthetic typed provider events. Maintain personal fixtures there. The integration owner wires src/lib.rs, src/transcripts.rs, board lifecycle callbacks, the CLI, Settings, and consent to the public projection. Send proposed function signatures as a lane-local integration note. Never modify vendor/longhorizen, existing study databases, unrelated accounts, the current pilot files or other lanes.

Start from the shared events.jsonl and expected.json. Generate raw synthetic inputs that should yield those records. The host can be absent. Production reads need 01 consent and a supported adapter. Do not depend on the Rattle executable to prove normalization.

## C1 · Eligibility and privacy

1. Start disabled. Show workspace, provider, data fields, access path, start time, retention mode and destinations. Distinguish reading provider metadata from releasing projected fields to a named add-on. Require both grants for delivery. A new provider, workspace or expanded field list starts disabled.
2. Bind to one explicit board run and its verified provider session. Observe existing structured usage callbacks first. Use narrowly scoped local metadata only where permitted. Never enumerate all sessions, scan unrelated folders, intercept network traffic, request hidden reasoning or read credentials. Treat transcript parsing as a separate visible permission if content would enter host memory.
3. Default to volatile aggregation. Offer explicit local retention for 7, 30 or 90 days. Isolate by workspace with user-only access outside repositories. Refuse persistence if the platform cannot enforce the selected protections. Keep no raw text, command arguments, tool output, file paths, customer labels, account names, screenshots, keystrokes or hashes of private content.
4. Give Pause, Stop, Inspect fields, Export summary and Delete separate actions. Pause releases readers, closes the current interval and marks a gap. Resume starts a fresh baseline. Delete purges retained inputs, indexes, summaries, exports under host control and affected derived profiles. Disclose previously exported copies. Never auto-import older sessions.
5. Count eligible starts via a separate, consented board ledger. If that permission is absent, coverage denominator is unknown. Never count opted-out activity to improve a coverage statistic.

## C2 · Stable units and field ownership

| Unit | Starts and ends | Count once by |
|---|---|---|
| Root task | Original goal through accepted result, withdrawal or final unresolved stop | Scoped root ID, even across workers |
| Worker | Explicit parent link to its terminal state | Worker task ID and root link |
| Run | Start or restart through termination or switch | Run ID, actual configuration segment |
| Prompt | User message or explicit new instruction | Prompt ID and origin enum |
| Turn | Native provider boundary, with provider-specific definition | Turn ID and mapping version |
| Call | Provider invocation with its own usage reading | Stable native response identity mapped to opaque call ID |
| Attempt | Effort toward an unchanged acceptance criterion after a failed or rejected result | Criterion revision and attempt ordinal |
| Outcome | Independent decision or check against a fixed criterion | Evidence ID and revision |

One prompt may produce many calls. A follow-up can clarify, change scope or ask for a correction. A new run can be a capacity move. None automatically means a retry. Preserve many-to-one links across compaction, resume and model changes. Mark unknown if no defensible link exists. A provider-supplied child without a board card receives a scoped worker ID only when its parent is known. Do not link on timestamp proximity alone.

Host-local records carry schema, adapter version, epoch, unit, ordinal, source, observation status and relative time bounds. Send only topic-approved projections from 01. Each numeric metric includes unit, method, scope, value and missing reason. Use reported, derived, estimated, unknown. Missing reasons include unsupported, withheld, absent_marker, ambiguous_owner, baseline_missing, reset, interrupted, parse_error, expired and gap. A zero needs positive evidence. Distinguish structural absence from missing data.

## C3 · Provider work packages

| Adapter | Inspect with consent | Reconcile and fall back |
|---|---|---|
| Codex | token_usage_record response usage, turn_token_usage, thread_token_usage, event_msg token_count and turn context | Prefer a unique response reading. Compare totals with the turn ledger. Do not add token_count a second time. Flag inconsistent reasoning inclusion or a model change. |
| Claude | Message ID, final usage revision, input, cache creation, cache read, output, served model and child identity | Replace streaming snapshots by final revision. Separate cache writes. Preserve combined output if no explicit reasoning counters. |
| Antigravity | Planner step identity, revision, token fields, current model and delegation metadata | Scope step_index to run. Replace repeated steps. Require a documented cache convention for fresh counts. Keep step-level results if calls are unobservable. |
| Grok | Session usage snapshots, verified run bounds, primary model and counter semantics | Use a difference only over one attributable interval. A session-wide primary model cannot identify every call. Report session granularity during overlap. |

These are adapter hypotheses informed by current parsers, not promises about future provider versions. Freeze a field inventory per provider build, OS and launch mode. Record last compatible schema, successful reads, malformed or ignored observations and an itemized reason for every dropped input. An unknown parser version starts in quarantine.

## C4 · Token and time accounting

- Normalize disjoint fresh input, cache read, cache creation, total output and the reasoning subset. Record whether input includes each cache component and whether output includes reasoning. If input includes cache reads, fresh input equals input minus cache reads. If a provider reports writes separately outside input, include them exactly once. Never subtract a subset from a different scope.
- For the shared fixture, calls use 100 and 60 input including 70 and 30 cached. Output is 20 and 10 including 5 and 2 reasoning. Thus total is 190, fresh consumption is 90, reasoning is 7 and non-reasoning output is 23. A repeated first call contributes nothing extra.
- Reconcile reported session totals with per-call sums. Preserve original counters and normalized counts independently. Refuse negative deltas. Counter decrease closes the segment. The next snapshot is baseline only. A provider's billed units, subscription quota and estimated monetary equivalent are separate columns.
- Capture local monotonic offsets for enqueue, dispatch, first output, tool begin/end, approval wait, suspension, resume and finish. Keep wall duration, queued time, first-response latency, active intervals, tool waits and user waits separate. Do not subtract overlapping intervals twice. Do not compare clocks across machines without calibration.
- Example over 20 seconds with tool wait [3,10) and approval [8,14) gives 11 seconds waiting and 9 unattributed. The 9 seconds can include transport, queueing or generation. Reasoning duration is null unless explicitly signaled. A change in reasoning intensity is diagnostic only.
- Sum worker consumption over unique calls. For parent-inclusive 300 with a child accounting for 100 of those tokens, root consumption is 300. Report exclusive parent 200 only if scope and inclusion are established. Otherwise report an ambiguity and exclude from cost comparisons. Concurrent eight- and five-second workers starting together occupy eight elapsed seconds and thirteen worker-seconds.

## C5 · Indirect measures worth testing

| Hypothesis | Measurement without content retention | Disqualifying condition |
|---|---|---|
| Hidden work varies between calls | Residual between reported output and locally counted visible plus structured output using a validated tokenizer | Unknown tokenizer, omitted tool payload or uncertain inclusion. Never label residual reasoning. |
| Large prompts cause repeated loading | Per-call fresh context growth and cache reuse around a handoff | Resets or missing cache semantics |
| Failed approaches cause unproductive repetition | Ephemeral per-task comparison of tool operation category, target equality and unchanged check outcome | Polling, intentional repetition, new requirement or unavailable progress evidence |
| Swarm overhead outweighs parallelism | Manager and integration consumption, duplicated context, critical path and accepted child deliverables | Missing parent links or parent-inclusive accounting ambiguity |
| Reasoning changes forecast difficulty | Within-version trajectory of reported reasoning share before the next check | Different effort, zero denominator or hidden usage. Never feed the result into that prompt's pre-execution difficulty. |

Keep proxies separately named. Validate only against held-out ground truth under 04. Do not fabricate missing observations by dividing elapsed time by estimated token speed.

## C6 · Task labels and outcome ownership

At prompt submission freeze the type and difficulty profile from 05 using the version available then. Capture unknown if it is unavailable. Never reconstruct a pre-task rating after observing output. At each intervention offer optional local tags clarification, scope change, correction, approval, capacity, environment, other or unknown. Sample the tag only when supplied. Preserve original acceptance revision.

Record check type, scope, status, check version and whether required. Distinguish no checks configured, configured but skipped, unavailable and passed. Keep first-pass acceptance, acceptance after rework, partial, rejection, withdrawn and unreviewed separately. Only the user or an explicitly authorized independent reviewer supplies acceptance. A deterministic test result establishes that check alone. Record later overturns as revisions. Include abandoned work and failed attempts in resource totals.

## C7 · Integrate in order

1. Deliver the Codex normalizer, source map, reconciliation fixture and missing-value matrix. Check a replay with two counters for the same call, a reset and an amended verdict.
2. Add Claude message revisions, Antigravity step revisions and Grok interval attribution independently. Each ships its own capability matrix. Never wait for all four to support the same fields.
3. Join delegation, check and intervention events. Show cross-run duplicates, unassigned children and ambiguous waits. Defer causal labels when unknown.
4. Run an explicitly opted-in local pilot per supported configuration. Publish only synthetic examples. The handoff to 04 consists of private projected records, independent eligibility counts, missingness summaries and version inventory. If a parser drifts, disable that adapter, mark the gap and keep the board and remaining adapters operating.
