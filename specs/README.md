# Six work packages for Entomatica and Ento-zon

**Start here.** Six independent design and fixture assignments can start together. Integration and exposure to real data follow a strict order. These are specifications for review. A written gate, example or proposed threshold is not proof that it has passed. No live trials, hidden calls, spending limits or planner activation are authorized by these documents.

Security and privacy come first. Flexibility and transparency are mandatory for every release. No lane may weaken another lane's consent, retention or user-control boundary for convenience.

## Review index

| Lane | Individual specification | Main decision |
|---|---|---|
| 01 | 01-addons.md | Which host controls are sufficient for each operating system? |
| 02 | 02-engine.md | Can an independent CLI and hosted adapter agree on one stream? |
| 03 | 03-collection.md | Which signals are observable and attributable at each scope? |
| 04 | 04-validation.md | Which metrics are reliable enough for each use? |
| 05 | 05-selection.md | When is an alternative demonstrably suitable, and when must advice be withheld? |
| 06 | 06-prompting.md | Can a user review, change and stop an evidence-backed plan without losing existing workflows? |

The planning baseline is Entomatica 1585d61 and Ento-zon eeeea22. At that point only the host's data-only preview exists in this new interface. Entomatica owns docs/addons.md and the final protocol. ADDONS-DRAFT.md is a historical snapshot. The six plans refine PLAN.md. The shared fixture contract is a planning aid. Where plans differ from shipped behavior, label the difference and keep new features unavailable.

## Parallel start procedure

1. One integration owner records the two actual starting commits, the exact Ento-zon commit containing this pack, and the fixture version in the project board. Treat the reviewed revisions as a read-only baseline. A newer checkout must be reconciled once by the owner before dispatch. All six workers read the same snapshots. Do not copy private folders or share writable checkout paths.
2. Give each assignment a separate workspace-local worktree in its target repository and a unique branch. Use the project's own worktree manager. No external scratch directories. Keep all lane files within the exclusive relative directory prefixes in ownership.json. Parent directories grant no ownership of sibling files. In particular src/addons.rs and src/addons/ have distinct owners.
3. Dispatch the common brief and exactly one individualized brief below. The first parallel milestone is design plus synthetic interfaces. The implementation steps describe future work after the relevant approvals. Dependencies block integration only. Use local stubs for unavailable outputs. No nested delegation or additional model calls are implied.
4. Leave the other five lanes undisturbed. If blocked, record the missing contract in a lane-owned integration note and finish independent cases. No merge into another worker branch. Workers commit only their owned paths. One integrator owns main, releases, branch reconciliation, cross-cutting changes and publication.
5. Record status by lane on the board as assigned, fixture ready, contract agreed, integration ready, integrated, held or released. At a transition include commit, fixture revision, evidence, unknowns and next dependency. Avoid a shared status file that every worker edits.

### Common brief to include with every assignment

Read the named specification, ownership.json and fixtures/README.md at the assigned revision. You are working alongside five other owners. Do not revert their changes, edit their directories, register your module in shared files, change root dependencies or modify the shared fixtures. Use synthetic inputs only. Follow project privacy and identity rules. No local build or install, provider calls, live telemetry, uploads, releases or uncontrolled background processes. Use only the least relevant permitted check once and keep any new tests in the repository. Report what was not checked. Escalate contract changes to the integration owner. Return a commit and concise evidence for your own scope. Do not proceed past a release hold.

### 01-addons

Target Entomatica. Own `src/addons/`, `tests/addons/`, `docs/addons/v1/` exclusively. Read 01-addons.md.

First assignment — Specify wire codecs and the counter simulator. Isolate host execution from projections.

Return — Synthetic fixture transcript, grant decision table and platform support matrix.

### 02-engine

Target Ento-zon. Own `engine/` exclusively. Read 02-engine.md.

First assignment — Propose the pinned Rust toolchain and implement the bounded standalone reader against synthetic frames.

Return — Feasibility report, deterministic summary, proof status and unsupported targets.

### 03-collection

Target Entomatica. Own `src/measurement/`, `tests/measurement/` exclusively. Read 03-collection.md.

First assignment — Normalize synthetic Codex readings and generate the two logical calls, including replay, without reading any live logs.

Return — Adapter capability table, normalized events, exclusion counts and consent requirements.

### 04-validation

Target Ento-zon. Own `validation/` exclusively. Read 04-validation.md.

First assignment — Independently derive the expected totals and exercise missing-denominator and coverage-hold examples.

Return — Reference accounting, coverage report, eligibility decision and known limitations.

### 05-selection

Target Ento-zon. Own `selection/` exclusively. Read 05-selection.md.

First assignment — Evaluate the anchored rubric and the nine synthetic decisions. Keep live ranking disabled.

Return — Per-case explanations, policy version, evidence prerequisites and abstention reasons.

### 06-prompting

Target Entomatica. Own `docs/optimize-plan/` exclusively. Read 06-prompting.md.

First assignment — Design the plan review experience using the nine decisions. Documentation only until explicitly released.

Return — State diagram, acceptance matrix, synthetic review examples and integration gaps.

## Integration owner only

Own all paths not explicitly assigned. In Entomatica these include src/addons.rs, src/lib.rs, src/cli.rs, src/board.rs, src/transcripts.rs, src/plans.rs, src/horizon.rs, host callbacks, existing client files, parts.json and docs/addons.md. In Ento-zon these include specs/, repository metadata, root toolchain registration and CI. The separate website repository and its navigation belong to the integration owner. No concurrent website edits by workers.

- **Dependency requests** specify exact package, revision, reason, license, trust cost and fallback. Only the integrator changes root manifests, workflows and lockfiles.
- **Code registration** uses a lane-local integration note with public entry points, types, proposed call sites, feature defaults and required checks. The integrator registers modules once. Do not patch shared files six times on six branches.
- **Ownership check** before each merge compares every changed path since the agreed base with the lane's prefixes, including both sides of renames. Reject path traversal, symlink escapes, submodule changes, case aliases, broad formatting changes and out-of-scope generated files. Resolve violations in the originating branch. Use new reviewed ownership versions before moving a boundary.
- **Contract changes** start as local proposals. One integrator edits the fixture/schema and publishes a revision with migration notes. Consumers pin their previous version until explicitly updated. Parallel implementations do not change the expected answers by vote.
- **Delivery** uses additive commits and the repository's fast-forward rules. Merge one lane at a time. Recheck only the affected boundary. If a gate fails, leave the feature off, preserve accepted work and return the defect to its owner. Do not force-push, rewrite shared history or expose private evidence.

## Interfaces that let work proceed without other agents

| Producer → consumer | Frozen substitute | Acceptance at integration |
|---|---|---|
| 01 → 02 | Fake host and events.jsonl | Same scoped grants, version, frames and loss behavior |
| 05 → 03 | Rubric v1 and frozen feature enums | No post-execution features in initial profile |
| 03 → 01 | Lane-local typed events | Only authorized fields survive projection |
| 02 + 03 → 04 | Independent ledger and expected.json | Exact disjoint totals and visible unknowns |
| 04 → 05 | eligibility.json | Missing or held evidence blocks a recommendation |
| 05 → 06 | decisions.json | Correct decision, preserved override and understandable reason |
| 06 → 03 | Synthetic plan revisions and outcomes | Planning costs join the root without duplicating workers |

## Integration and release gates

| Gate | Integrate in this order | Evidence required to advance | Safe fallback |
|---|---|---|---|
| G0 | Freeze ownership, baseline, topic vocabulary and fixtures | Versioned contracts and accepted scope | Independent design work |
| G1 | 01 host, fixture counter and wiki reference | Platform-specific isolation, revocation, projection and recovery evidence | Data-only preview |
| G2 | 02 standalone first, then host connection | Toolchain and proof feasibility, summary parity, provenance and supported platform | Standalone sanitized input |
| G3 | 03 first provider, then each remaining adapter independently | Consent, lineage, parent accounting and pilot coverage | Disable affected adapter |
| G4 | 04 validation against a fixed dataset | Per-decision eligibility, bias and reproducible exclusions | Descriptive results only |
| G5 | 05 shadow comparison and later held-out evaluation | Approved quality policy, supported savings, dated evidence and rollback | Manual model choice |
| G6 | 06 implementation only after user approval | All preceding gates for the exposed scope, independent step review and supervised execution | Existing drafting and planning |

A single supported provider can reach G4. It cannot establish superiority over providers with no comparable observations. G5 applies per task cohort and supported alternatives. G6 is a separate product decision. An eligible cohort never authorizes global routing.

## Decisions to record before production

The review owner must settle platform support and signer trust at G1, compiler and proof assumptions at G2, retention and provider-specific consent at G3, measurement tolerances and minimum evidence at G4, quality and savings thresholds at G5, and the permitted automation boundary at G6. Until then every numeric proposal is a candidate setting. Refusal or missing consent keeps the affected capability off.
