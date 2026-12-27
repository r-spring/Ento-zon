# Ento-zon Native Entomatica Add-on Specification (v2)

Status: specification for review (no engine rewrite started yet).
Target architecture: **Verified Rust** (Edition 2024, `resolver = "3"`, Windows x64 + Linux x64/arm64). Rattle is permanently retired and archived locally; no Rattle work continues.
Pairs with: Entomatica `docs/addons/v2/{README,schemas,migration}.md` (Add-on Protocol v2).

---

## 1. Mission & Dual-Mode Design

Ento-zon is a single Verified-Rust workspace built natively around **Entomatica Add-on Protocol v2** while remaining 100% usable standalone without Entomatica, an editor, or any provider login.

Both modes execute the **exact same pure-core reducer, validator, classifier, selector, and planner crates**:

| Mode | Invocation | Transport | Storage |
|---|---|---|---|
| **Entomatica Native Add-on** (`mode: "hybrid"`) | Supervised by Entomatica (`ento-zon addon --bus <endpoint>` or `--stdio`) | Local Bus v2 (Windows user-SID named pipe / Linux `0600` Unix socket) | Private folder `~/.entomatica/addons/data/ento.zon/` outside all repos |
| **Standalone Engine CLI** | `ento-zon <command>` run directly by user or script | Files / stdin / stdout NDJSON | Explicit user-chosen `--store` / `--output` paths only; zero ambient searches |

---

## 2. Manifest v2 & Capability Profile (`id: "ento.zon"`)

Ento-zon requests **Tier 1 sanitized telemetry**, opt-in **Tier 3 advisory/plan callbacks**, and **Tier 4 embedded UI**. It **strictly excludes** all Tier-2 workspace inspection capabilities so Ento-zon never touches raw prompts, task titles, file paths, command lines, diffs, transcripts, or account credentials.

```json
{
  "schema": 2,
  "id": "ento.zon",
  "name": "Ento-zon",
  "version": "0.1.0",
  "description": "Measurement validation, pre-execution difficulty rubric, model selection advisor, and Optimize Plan engine.",
  "publisher": { "name": "Ento-zon", "ed25519": null },
  "mode": "hybrid",
  "entry": {
    "windows-x64": "bin/windows-x64/ento-zon.exe",
    "linux-x64": "bin/linux-x64/ento-zon"
  },
  "requires": [
    "telemetry.lifecycle",
    "telemetry.model",
    "telemetry.usage",
    "telemetry.outcome"
  ],
  "optional": [
    "telemetry.shape",
    "board.multi",
    "action.advise",
    "action.propose_plan",
    "action.record_verdict",
    "ui.slots",
    "ui.panel"
  ],
  "ui": {
    "panels": [
      { "id": "dashboard", "title": "Ento-zon", "entry": "ui/index.html", "placement": "tab" }
    ],
    "slots": [
      { "id": "status-pill", "mount": "bar.pill" },
      { "id": "draft-advisor", "mount": "composer.advisor" },
      { "id": "optimize-plan", "mount": "composer.action" },
      { "id": "task-badge", "mount": "card.badge" },
      { "id": "settings-pane", "mount": "settings.section" }
    ]
  },
  "storage": {
    "requested": true,
    "retention_options": ["volatile", "7d", "30d", "90d", "keep"],
    "default_retention": "30d"
  }
}
```

### Strictly excluded capabilities

- `board.tasks` — never requested.
- `board.processes` — never requested.
- `board.activity` — never requested.
- `inspect.ondemand` — never requested.
- `action.focus` — never requested.

Per-project isolation is the default. Cross-project evidence pooling happens **only** when the user explicitly grants `board.multi`.

---

## 3. Bidirectional Entomatica ↔ Ento-zon Contracts

### 3.1 Inbound Telemetry (`telemetry.*`) — Contract Reconciliation

This v2 contract closes every open question tracked in `engine/integration.md` against Entomatica's shipped `src/measurement/record.rs`:

| Contract item | Frozen v2 rule (matches `src/measurement/record.rs`) |
|---|---|
| Cache writes & reasoning | `input` **includes** `cache_read` and `cache_write`. `output` **includes** `reasoning`. `fresh = input - cache_read + output`. Cache writes never withhold totals. |
| `verdict` enum | `unreviewed \| pass \| pass_after_rework \| partial \| rejected \| withdrawn` |
| `requested_effort` enum | `none \| minimal \| low \| medium \| high \| xhigh \| max \| ultra \| persistent \| null` |
| `served_effort` | Kept distinct from `requested_effort`; always `null` with `missing_reason` until a provider reports it |
| `state` enum | `queued \| starting \| running \| review \| failed \| done` (no `cancelled`) |
| `role` enum | `standalone \| delegated \| coordinator \| integration` |
| `interruption_class` | `none \| user \| capacity \| error` |
| `evidence_kind` | `none \| check \| user` |
| Missing metrics | `{ value: null, unit, method: "unknown", missing_reason }`. Zero requires positive evidence. Never convert `null` to `0`. |
| Deduplication & tombstones | Dedupe by `(scope, grant_epoch, event_id, revision)`. Identical replay is idempotent. Conflicting payload at the same revision quarantines that identity. Repeated `(task_id, run_id, call_id)` replaces only by contiguous revision; otherwise marks conflict and withholds totals. `op: "delete"` removes the record cleanly without resetting the stream. |
| Denominators & drift | Host emits `kind: "coverage" \| "gap" \| "version"` meta-records supplying independent consented-start counts, lost intervals, and adapter versions. |

### 3.2 Pre-Execution Advisor (`request.advise` → `advice.publish`)

Triggered only when the user opens/edits the New Task composer or clicks **Refresh advice** (never hidden background model calls):

1. Entomatica extracts **deterministic local structural features** from the draft (length band, detected file/check references, dependency count, role, platform, explicit user overrides)—**raw prompt text never leaves Entomatica**.
2. Entomatica sends `request.advise { request_id, board_id, draft_rev, features, available_candidates[] }`.
3. Ento-zon runs:
   - `classify(features, rubric_v1)` → `difficulty` range `1..5` (method uncertainty, inference depth, evidence conflict, verification difficulty; unknowns widen range instead of guessing), `complexity` `1..5`, `ambiguity`.
   - `eligibility(cohort)` (Spec 04) → checks capture/metering/attribution/verdict denominators, missing-outcome sensitivity, drift flags, and sample count.
   - `compare(profile, evidence, policy)` (Spec 05) → filters by user allowlists and permission constraints, enforces conservative lower quality bound + noninferiority margin + savings threshold, abstains when sparse/stale/no-overlap.
4. Ento-zon publishes `AdvisoryDecision` to `composer.advisor`:
   - `status`: `recommend | retain | clarify | deterministic | abstain`
   - `profile_version`, `policy_version`, `eligible_options[]`, `excluded_reasons[]`
   - `sample_count`, `quality_lower_bound`, `cost_per_accepted_goal`, `units`, `evidence_window`, `missingness`
   - `reasons[]` (`sparse | stale | drift | unavailable | mixed_units | no_overlap | quality_floor | permission | ambiguous_scope | unverified_effort`)
   - User overrides are always preserved and never overwritten.

### 3.3 Optimize Plan (`request.optimize_plan` → `plan.propose`)

Held until validation (G4), selection (G5), and user authorization (G6) pass. Triggered **only** when the user clicks **Optimize Plan**:

1. Entomatica sends `request.optimize_plan` with sanitized draft structure, constraints, registered check IDs, and available candidates.
2. Ento-zon evaluates standalone vs deterministic local tool vs disjoint multi-step split (accounting for context duplication, coordinator overhead, merge cost, and critical path).
3. Ento-zon emits `plan.propose` containing:
   - `plan_v2`: exact schema matching Entomatica `src/plans.rs` (`v: 2`, `steps[]` with `id`, `title`, `goal`, `files`, `avoid`, `reads`, `after`, `checks`, `provider`, `model`, `effort`, `permission`, `may_open`, `delegation`).
   - `rationale_sidecar`: per-step rubric profile, evidence level, uncertainty, criterion coverage matrix, and explicit open questions.
4. Entomatica validates with `plans::validate` and opens the Plan Review UI. **Zero tasks are queued or started automatically.**

### 3.4 Verdict & Tag Loop (`action.record_verdict`)

When the user records a verdict (`pass | partial | rejected | withdrawn`) or intervention tag (`clarification | scope_change | correction | approval | capacity | environment | other | unknown`) from Ento-zon's dashboard, Ento-zon calls `verdict.record` with `user_confirmed: true`. Entomatica records it with source `addon:ento.zon`, which flows back cleanly into `telemetry.outcome`.

### 3.5 Embedded UI (`ui.panel` + `ui.slots`)

- **`bar.pill`**: compact live coverage indicator (e.g., `Ento-zon · 94% met · 1 gap`).
- **`composer.advisor`**: compact advisory card (status, difficulty band, recommended vs incumbent, sample count, uncertainty, Accept / Dismiss / Explain).
- **`composer.action`**: **Optimize Plan** button (stays hidden or labeled "Held until evidence gates pass" until G6).
- **`card.badge`**: optional task-level cohort/evidence badge (e.g., `D3 · ungraded`).
- **`settings.section`**: retention selector (`volatile | 7d | 30d | 90d | keep`), project-pooling toggle, export summary, and **Delete stored data**.
- **`ui.panel` (`dashboard`)**: Provider × Model × Effort coverage matrix, missing-outcome sensitivity bands, cohort economics (`cost / accepted goal`), drift alerts, calibration chart, and audit log of `advice` overrides vs outcomes.

---

## 4. Persistent Storage & Privacy

- Stored exclusively under `~/.entomatica/addons/data/ento.zon/` (or explicit `--store` path in standalone mode).
- Local SQLite database + append-only sanitized NDJSON event segments, partitioned by `board_id` (no cross-board joins unless `board.multi` is granted).
- Automatic retention pruning on startup and once every 24 h matching the user's selected window (`7d`, `30d`, `90d`, `keep`, or memory-only `volatile`).
- **Delete add-on data** in Entomatica Settings or `ento-zon purge` wipes the store and emits a clean empty epoch; user-exported files outside this folder are explicitly noted as remaining under user control.
- Zero prompts, titles, diffs, paths, account emails, API keys, or hashes of private text are ever stored.

---

## 5. Standalone CLI Contract

All standalone commands share the exact same pure-core crates as `addon` mode and emit identical JSON summaries for the same synthetic input:

| Command | Purpose |
|---|---|
| `ento-zon version --json` | Build version, protocol v2 support, crate revisions, and proof status |
| `ento-zon validate --stdin` | Strict frame/schema/revision/arithmetic check; accepted, rejected, duplicate, unsupported counts |
| `ento-zon summarize --stdin` | Emit aggregate JSON summary at EOF (disjoint tokens, waits, coverage, unknowns) |
| `ento-zon replay --input FILE` | Replay an explicit regular NDJSON file (rejects symlinks/devices) |
| `ento-zon eligibility --input FILE [--policy FILE]` | Run Spec 04 denominator, sensitivity, drift, and admission gates |
| `ento-zon classify --input FILE` | Run Spec 05 Rubric v1 over pre-execution structural features |
| `ento-zon recommend --profile FILE --evidence FILE --policy FILE` | Run Spec 05 conservative ranking & abstention check |
| `ento-zon plan --input FILE --evidence FILE` | Emit draft Plan v2 + rationale sidecar (inert JSON; never calls models) |
| `ento-zon addon --bus <endpoint> \| --stdio` | Connect to Entomatica Bus v2 (or anonymous pipes) |

Exit codes: `0` complete, `2` usage, `3` malformed input, `4` unsupported version, `5` incomplete coverage/conflict, `6` resource or I/O failure.

---

## 6. Rust Workspace Structure & Crosswalk from Lanes 01–06

| Old lane | Old home | New Verified-Rust crate / owner |
|---|---|---|
| 01 · Add-ons host | Entomatica `src/addons/` | Replaced by **Entomatica Add-on System v2** (`docs/addons/v2/`) |
| 02 · Engine | Ento-zon `engine/` (Rattle archived) | `crates/ento-zon-core` (framing, decode, identity, reduce, checked accounting, summarize, Bus v2 protocol client) |
| 03 · Collection | Entomatica `src/measurement/` (already on `main`) | Stays in Entomatica; wired directly to Bus v2 `telemetry.*` stream |
| 04 · Validation | Ento-zon `validation/` (`lane/04-validation`) | `crates/ento-zon-validate` (port reference ledger + denominators + Wilson/sensitivity + drift gates) |
| 05 · Selection | Ento-zon `selection/` (planned) | `crates/ento-zon-select` (Rubric v1, eligibility check, conservative ranking, abstention reasons) |
| 06 · Prompting | Entomatica `docs/optimize-plan/` (design hold) | `crates/ento-zon-plan` (Plan v2 compiler + rationale sidecar; gated behind G6) |
| — · Storage | New in v2 | `crates/ento-zon-store` (private SQLite/NDJSON store, per-board partitioning, retention pruning) |
| — · Binary & UI | New in v2 | `crates/ento-zon-cli` + `ui/` (static HTML/JS dashboard loaded in Entomatica `ui.panel`) |

### Long Horizon retirement plan (after parity & gates)

Once Ento-zon passes G3–G5 on real opted-in data (and user approves), deprecate and remove legacy Long Horizon:
- Entomatica: `src/horizon.rs`, `src/horizon_algo.rs`, `vendor/longhorizen`, `clients/vscode/media/board/horizon.js`, `entomatica.experimental.longHorizon`, and `horizon` CLI/prefs.
- External: `longhorizen-core/-store/-embed` crates (mark deprecated on crates.io), `~/.longhorizen` (archive decision by user; never silently delete), and Long Horizon wiki/site pages.

---

## 7. Verified-Rust Proof & CI Plan (`rust-verified-dev`)

- Edition 2024, `resolver = "3"`, `rust-version = "1.89"`, hardened clippy lints (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `panic = "deny"`, `float_arithmetic = "deny"` in pure-core accounting), `[profile.release] overflow-checks = true`, `panic = "unwind"`.
- **Kani (`#[cfg(kani)]`):**
  - Framing/decode ceilings, duplicate-key rejection, `MAX_COUNT` bounds.
  - Checked token & wait arithmetic (`input >= cache_read`, `output >= reasoning`, zero silent wrap/overflow).
  - Deduplication idempotence & conflict quarantine.
  - Rubric v1 monotonicity & unknown-interval bounds.
  - Candidate eligibility & quality-floor gate (no candidate below floor can rank).
- **Verus (`#[cfg(verus_keep_ghost)]`):**
  - Unbounded ledger conservation (`fresh + cache_read == input + output` across arbitrary sequences of revisions, retries, and deletions).
  - Parent-inclusive vs exclusive worker-tree token accounting (no double-counting).
  - Protocol state machine (no mutation before `hello` or after `grants.changed`/`revoked`).
- **Remote CI (no local build/install):** `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo nextest`, `cargo deny`, `cargo audit`, `cargo vet`, `cargo kani -Z function-contracts`, `cargo verus verify`, anti-cheat grep gate (`admit(`, `assume(false`, unreviewed `external_body`), plus nightly `cargo mutants` and `cargo llvm-cov` (`>= 90%` branch coverage on pure core).
- **Reference fixtures:** Reuse `specs/fixtures/events.jsonl`, `expected.json`, `decisions.json`, and `eligibility.json`, asserting exact parity between standalone CLI and Bus v2 add-on mode.
