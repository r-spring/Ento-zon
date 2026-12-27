# Measurement engine review plan

## Delivery order

1. Review the general Entomatica host protocol and threat model. Demonstrate isolation and a harmless counter before enabling any hosted collector. The host owns the protocol. Reconcile the snapshot in ADDONS-DRAFT.md before integration.
2. After approval, begin a clean Rattle implementation. Pin a reviewed revision of [https://github.com/anthropics/rattle](https://github.com/anthropics/rattle) in remote CI. Establish parsing, bounded storage, arithmetic and proof feasibility with synthetic fixtures. Upstream targets x86-64 Linux. Evaluate WSL2 for standalone Windows use. Require separate evidence of isolation for hosted Windows execution.
3. Build a standalone command reading normalized local records from files or standard input. Then add a thin optional pipe adapter. Require equal summaries for the same synthetic input with and without Entomatica.
4. Pilot opt-in measurement. Leave existing collection unchanged. No automatic experiments, routing, spending limits or prompt planner. Review data quality and sample size before any recommendation feature.

## Observation model

Assign opaque IDs to root task, worker, run, user prompt, turn, model call and tool operation. Preserve native boundaries where a provider cannot distinguish them. Store a revision, source version, relative interval, units, provenance and missing reason per metric. Keep requested and served models and efforts distinct. Record permission class and role. Split mixed-model work only where attribution is clear.

Deduplicate events and revisions. Preserve genuine retries. Count shared parent and child usage once. Report summed worker time separately from elapsed wall time. Never divide a session total evenly across turns. Flag ambiguous joins and gaps.

## Classify before execution

Freeze the task family, secondary operations, ambiguity, number of deliverables, dependencies, source joins, novelty, role and acceptance criteria at prompt time. Use deterministic local features with optional corrections. Keep original ratings, confidence and classifier version. Unknown and mixed are valid.

Separate size, risk and difficulty. Anchor difficulty at 1 for a known direct operation, 3 for several linked decisions with a clear check and 5 for unresolved constraints with competing approaches. Converting many records can be large and easy. Diagnosing one intermittent fault can be small and hard. Do not use the selected model, duration, tokens or eventual results to rate the initial prompt.

## Capture and fallback methods

Start with a consented inventory of available metadata. These are investigation paths. Reasoning availability is unconfirmed. Classify each value as reported, derived, estimated or unknown. Only an observed zero counts as zero.

| Source | First approach | When incomplete |
|---|---|---|
| Codex | Compare cumulative and last-call counters, including any explicit reasoning field | Split on resets and flag gaps |
| Claude | Deduplicate message revisions and separate cache reads, writes, input and output | Preserve combined output and any explicit phase duration |
| Antigravity | Match step IDs, model metadata and usage revisions | Keep step granularity when calls cannot be distinguished |
| Grok | Difference authorized session snapshots across one attributable interval | Retain session totals when activity overlaps |

- **Boundary snapshots.** Sample counters at prompts, worker launches, handoffs and settlement. Reject negative deltas, stale readings and cross-session changes. Treat an initial cumulative reading as a baseline unless the entire session was observed.
- **Time accounting.** Capture send, first visible response, tool dispatch, return, approval wait and completion. Subtract the union of known waits. Label the remainder unattributed latency. It includes possible network, queue and prefill delays. Only explicit phase markers justify reasoning time.
- **Output reconciliation.** Where semantics and exact tokenization are known, count visible text, tool arguments and other known output locally without retaining content. Label any residual unclassified output. Never add reasoning twice when already included in output.
- **Work patterns.** Count repeated operations without progress, context reloads, failed checks followed by passes, handoffs, abandoned work and human corrections. Use ephemeral task-local equality checks. Separate legitimate polling and scope changes from rework.
- **Calibration.** Hide known counters in authorized samples. Estimate them from remaining signals and measure median error, tail error and interval coverage on unseen task roots within the same provider version. Retire estimates after drift or if they fail to beat a simple baseline. Without comparable ground truth publish proxies in their own units and leave reasoning unknown.

## Quality and economics

Record first-pass acceptance, partial acceptance, rejection, withdrawal, later rework and unreviewed outcomes. Keep check scope and result distinct from independent acceptance. Offer an optional verdict at review with later amendments. Separate requirement changes, capacity limits, infrastructure failures and permission waits. Never infer success from silence or completion.

Report time and consumption through acceptance, including failed attempts. Divide cohort cost by accepted results only with a nonzero denominator and disclose missing verdicts. Keep actual billing, versioned price estimates, cached usage and subscription quota separate. Never infer actual charges from token totals alone.

## Evidence required before routing

1. Reconcile attributable totals, expose lost or malformed records and confirm replay without duplicates. Report coverage by provider, version, difficulty, task type, role and effort. Withhold comparisons if missingness could reverse them.
2. Compare frozen difficulty predictions against independent ratings and outcomes on comparable work. Account for model, permissions, prompt ambiguity and tool availability. Hold out later projects and complete task roots.
3. Preselect a meaningful quality difference and uncertainty tolerance. For illustration, estimating one pass rate to about ±5 percentage points at 95% confidence takes roughly 385 independent observations at worst-case variance. Calculate power for actual pairwise comparisons separately. Allow for clustering and multiple comparisons. Turns are not independent tasks.
4. Compare only overlapping task populations. Label observational associations. Require separate explicit authorization for paired trials using equivalent inputs and checks.
5. Evaluate against current user choices and a fixed-model baseline on held-out work. Require an agreed quality floor, uncertainty bounds and reproducible efficiency gain. Abstain on sparse or stale evidence. Version changes and require review before adoption.

## Privacy and release review

Default to in-memory local processing. Show fields, recipients, purpose, retention and deletion controls before persistent capture. Separate projects unless pooling is explicitly approved. Keep private data outside repositories. No raw prompts, reasoning content, credentials, terminal text or historical migration. Hosted adapters receive only filtered records.

First deliver a provider coverage matrix, synthetic examples, reconciliation report and unsupported-signal list. Define proof obligations for bounded parsing, checked deltas, deduplication and grant filtering. Describe trusted dependencies and unproved boundaries. Make no verification claim until proofs run.
