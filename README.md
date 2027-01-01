# Ento-zon

A verified-Rust (Edition 2024 + Kani formal proofs) measurement validator, difficulty/cohort analyzer, model-selection advisor, and Optimize Plan engine built natively for **Entomatica Add-on System v2** and standalone CLI use.

Ento-zon studies which model and effort level can reliably complete a given type of task at a given difficulty, and what an accepted result costs—without reading prompts, file paths, or sending data to external services.

## Install as an Entomatica v2 Add-on

Download `ento-zon-addon-v0.2.0.zip` from the latest GitHub Release, extract it, and install it with Entomatica 0.36.0 or newer (with an older one, records can count twice):

```sh
unzip ento-zon-addon-v0.2.0.zip -d ento-zon-addon
entomatica addons install ./ento-zon-addon
entomatica addons enable ento.zon --grant telemetry.lifecycle --grant telemetry.model --grant telemetry.usage --grant telemetry.outcome
entomatica addons start ento.zon
```

Privacy & capability model:
- **Required (Tier 1 sanitized telemetry):** `telemetry.lifecycle`, `telemetry.model`, `telemetry.usage`, `telemetry.outcome` — zero prompts, titles, file paths, or account names.
- **Optional (off by default):** `telemetry.shape`, `board.multi`, `action.advise`, `action.propose_plan`, `action.record_verdict`, `ui.slots`, `ui.panel`. Add `--grant <cap>` when enabling to opt in (for example, `action.advise`, `action.propose_plan`, `action.record_verdict`, `ui.slots`, `ui.panel`).
- **Storage:** private per-add-on directory outside project repos, with configurable retention (`volatile`, `7d`, `30d`, `90d`, `keep`; default `30d`).

## Standalone CLI Quickstart

Download `ento-zon-v0.2.0-windows-x64.zip` or `ento-zon-v0.2.0-linux-x64.tar.gz` (no editor, board, or provider login required):

```sh
ento-zon version --json
ento-zon validate --stdin < events.jsonl
ento-zon summarize --stdin < events.jsonl
ento-zon replay --input events.jsonl
ento-zon eligibility --input cohort.json --policy policy.json
ento-zon classify --input task.json
ento-zon recommend --profile profile.json --evidence evidence.json --policy policy.json
ento-zon plan --input draft.json --evidence evidence.json
ento-zon addon --bus /path/to/bus.json
ento-zon purge --store /path/to/data
```

See [specs/](specs/README.md) for the v2 native add-on specification and synthetic fixtures.

## Workspace Crates

| Crate | Purpose |
| --- | --- |
| `ento-zon-core` | Pure zero-I/O types, strict duplicate-key-rejecting NDJSON codec, ledger reducer, and Bus v2 protocol state machine. |
| `ento-zon-validate` | Measurement validation, coverage checks, drift flags, and exact integer Wilson/eligibility bounds. |
| `ento-zon-select` | Pre-execution difficulty rubric classifier and evidence-gated model/effort recommender. |
| `ento-zon-plan` | Optimize Plan compiler producing validated `plan_v2` drafts and rationale sidecars. |
| `ento-zon-store` | Private per-board NDJSON event store with retention pruning and explicit purge. |
| `ento-zon-cli` | Standalone `ento-zon` CLI binary and native Entomatica Add-on Bus v2 client (`--bus` / `--stdio`). |

## Embedded Dashboard UI

`ui/` (`index.html`, `style.css`, `app.js`) provides a static dashboard panel with a strict Content Security Policy (`default-src 'none'; img-src data:; style-src 'self'; script-src 'self'; font-src 'self'; connect-src 'none';`), showing what is arriving now, coverage and results for each provider, model and effort, the range that ungraded tasks leave open, warnings about missing data, and user-confirmed verdicts. It updates by itself while it is open. Its history comes from Entomatica's own measurement records each time the add-on starts, so it is empty until you turn measurement on.

With `ui.slots` granted, a pill in the board's top bar shows the share of usage readings that have token counts and how many warnings there are. Click it to open the dashboard. Styles bind to Entomatica's `--ea-*` theme variables.

## Verification

- Hardened workspace lints (`unsafe_code = "forbid"`, Clippy `-D warnings`, denies for `unwrap`, `expect`, `panic`, `float_arithmetic`, `print_stdout`, `print_stderr`).
- CI runs `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` on Linux and Windows.
- Proof gate runs an anti-cheat grep across `crates/` and executes **8 Kani bounded proofs** via `cargo kani --workspace` in CI.
- Releases attach `SHA256SUMS` and GitHub build provenance attestation.

User security and privacy come first. Flexibility and transparency are mandatory. Only synthetic examples belong here.

**Licence:** free for any use that isn't commercial, under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). Commercial licences are available from the owner.
