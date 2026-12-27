# 06 · Optimize Plan and supervised execution

**Outcome** — Starting from an editable draft, help the user decide whether to run one task, use a local operation or split the work. Show what each step will do, why it exists, who can do it, how to tell whether it worked and what remains manual. Preserve ordinary drafting, Refine draft and Run a plan.

**Product hold** — Design and synthetic examples can proceed concurrently. Do not build or expose the planner, call a provider or start a swarm until the collection, validation and model-selection gates have passed and the user authorizes implementation. A decision to withhold the feature is a valid milestone.

## Independent starting assignment

Own Entomatica docs/optimize-plan/ only during the hold. Produce the state diagram, review copy, accessibility scenarios, synthetic plan examples, unsupported-field list and acceptance matrix. Use the shared decisions.json as read-only examples. No feature flags, production buttons, runtime code or live experiments in this stage. After release approval, own only src/optimization/ and clients/vscode/media/board/optimization/ in addition to that documentation. The integration owner handles existing shared files and registration.

## P1 · User journey

| State | What the user sees | Allowed transition |
|---|---|---|
| Draft | Current text, attachments, provider choices and permission | Optimize Plan snapshots the current draft locally. Empty input stays editable. |
| Analyze | Task type, difficulty range, constraints, missing information and evidence age | Correct classifications, answer one blocking question, continue locally or cancel |
| Choose approach | One task, local work or proposed split with reasons, uncertainty and overhead | Choose or modify. Unsupported options show a reason. |
| Review steps | Ordered steps with dependencies, outputs, check, settings, permission and unresolved issues | Edit, reorder, combine, split, lock a choice, remove or return to draft |
| Validate | Required criteria coverage, conflicts, stale settings and policy decisions | Correct errors or save an inert draft. Unresolved required items block queueing. |
| Confirm | Exact tasks, named settings, execution order, approval points and files affected | Queue approved tasks only. No starts from this action. |
| Monitor | Active step, completed checks, waiting reasons, intervention options and evidence links | Start approved work explicitly, pause, inspect, resume, retry by choice or stop |
| Close | Delivered outcomes, incomplete criteria, observed resource use and amendments | Supply optional independent verdict. No automatic acceptance. |

Preserve original draft bytes, selections, attachments and cursor position on cancel. If the draft changes elsewhere, retain both revisions and show the difference. Never overwrite another view silently. Every model-assisted planning pass is separate from local analysis. Before sending anything, show exact provider, account, model, effort, selected data, purpose and permission. A separate explicit action opens a visible session. Do not use automatic critique calls, hidden title generation or recursive replanning.

## P2 · Intake and decomposition

1. Parse user-stated objective, deliverables, exclusions, acceptance checks, dependencies, authorized tools, risk and required human decisions. Attach local references to the supporting draft spans. Keep source text inside the host. Separate explicit requirements, inferred suggestions and unresolved questions visually.
2. Give each deliverable and criterion a stable ID. Build a coverage table from criterion to producing step to independent evidence. A criterion without an owner or observable result is unresolved. Ask only questions whose answers affect scope, feasibility, authorization or success. A missing nice-to-have cannot block a viable draft.
3. Begin with one task. Prefer local deterministic operations for arithmetic, schema checks and exact transforms with trusted tools. For model work, propose a split at independent outputs, distinct expertise, separable evidence sources or a required human gate. Avoid splitting merely because the draft is long.
4. Estimate the cost of standalone execution and each split using comparable historical roots. Include context duplication, coordinator effort, worker dispatch, merge, checks, failed attempts and interventions. Estimate elapsed time from the dependency critical path plus resource contention. Use observed joint outcomes or ranges. Do not multiply independent success probabilities for correlated steps.
5. Propose extra workers only with disjoint writes, a stable input contract, independent checks and supported net benefit. With unknown overhead keep the simpler feasible option or ask the user. A user can still manually specify parallelism. No spending limit.
6. Freeze a pre-execution profile for each step. Query 05 using that step's operation and role. Display evidence level and alternatives. If the selector abstains, preserve existing user settings and label the unresolved decision. Never invent a provider or automatic maximum effort.

## P3 · Step contract and review

| Field | Required behavior |
|---|---|
| Identity | Stable step ID, title, objective, scope revision, criterion IDs and role |
| Inputs | Named artifacts, producing steps, allowed read sets, freshness requirements and missing-input behavior |
| Ownership | Exclusive writable files or resources, explicit exclusions, dependency IDs, merge owner and integration order |
| Execution | One provider, model revision or supported alias, effort, launch mode, permission, selected account reference and delegation setting |
| Result | Artifact or answer, expected format, evidence path held locally, completion rule and independent review point |
| Checks | Registered check IDs, what they demonstrate, failure behavior and whether required |
| Control | Stop reasons, allowed recovery, checkpoint content, approval boundary and no implicit retries |
| Rationale | Why this step, why this configuration, sample count, quality uncertainty, overhead and what the user changed |

Render the generated instruction in editable sections for objective, inputs, exclusions, work, verification and return format. Use only the context needed by the step. Keep private source material out of worker briefs unless separately approved. Treat imported text as data. Do not turn generated commands into runnable checks. Require a host-approved check registry and show the actual command before activation.

Review every step for scope, solvability, minimum necessary permissions, evidence coverage, duplicate context, dependency cycles and independent work. A deterministic review marks each dimension pass, unresolved or conflict. Human review remains explicit. Never represent this as a completed independent model review. A user may request a visible additional review for selected steps.

## P4 · Compile into the existing board

Entomatica 1585d61 has Refine draft in refine.js, Run a plan in card.js and a typed step structure in src/plans.rs. Reuse plans::validate, DAG scheduling, plan preview, permission checks and existing queue controls. Preserve all currently supported keyboard paths. Host integration must verify how each field is enforced before promising it.

- Map step ID, title, goal, files, avoid, reads, resources, after, checks, provider, model, effort, permission, may_open and delegation where supported. Resolve account choices locally. A resource label is not filesystem enforcement. Treat declared ownership as advisory unless the runtime separately enforces it.
- Store criterion links, rationale, provenance, evidence versions and human decisions in a private revisioned sidecar. Never drop an unsupported constraint. Block dispatch if the host cannot enforce a required boundary. Keep an exported plan free of private account identifiers.
- Bind approval to normalized plan revision, draft revision, reviewed permissions, check definitions and settings. Changing any of them invalidates affected approvals and descendant assumptions. Validate before queue and again before starting. A user override remains visible across regeneration.
- Use a queue transaction or idempotency key per plan revision and step. Retrying after a disconnect must show existing tasks and create only missing ones. Reject cycles, dangling references, duplicate writers and shared mutable resources without serialized ownership. If atomic creation is unavailable, show partial state and require explicit recovery.
- Reuse the existing settings registry for visibility. Provide a keyboard-accessible command, focus restoration, accessible names, text status independent of color, compact summary and expandable details in narrow layouts. Keep the same functions accessible in every board view. No new shortcut that displaces existing bindings.

## P5 · Monitor without unnecessary calls

Listen to authorized board state and check events. A dependency clears only when the declared output exists and required checks or approvals are satisfied. A closed card alone is insufficient. Mark skipped checks explicitly. Pause only affected descendants unless a shared input or authorization invalidates the entire plan.

| Signal | Default response |
|---|---|
| Waiting on user or provider capacity | Show wait reason separately from task difficulty. Offer user-selected resume or reconfiguration. |
| Same check fails twice with no changed input | Pause and show attempted changes. Suggest a corrected contract or a deliberate reassignment. |
| Lost measurements | Mark evidence incomplete. Keep user control. Suspend unsupported automatic advice. |
| Worker changes shared scope | Freeze affected launches, identify conflicting ownership and request a revised review. |
| Rising reported reasoning share | Show as diagnostic context only. Never trigger an escalation on this signal alone. |
| Consequential action or permission mismatch | Stop before the action and require an explicit separate decision. |
| Restart or cancellation | Reconcile task IDs, outputs and checks. Never silently start, repeat, publish or roll back work. |

A checkpoint records completed criteria, constraints, verified artifacts, failed checks and next decision. Pass references to approved artifacts, not full transcripts. Include planning and coordination costs in the same root ledger. Distinguish accepted plans, changed suggestions, overridden selections and final task acceptance.

## P6 · Worked concurrent example

Draft goal — “Add CSV export and document the format. Leave sign-in alone. Verify quoting and column order.”

| Step | Ownership and input | Completion |
|---|---|---|
| A · Freeze format | One owner specifies columns, encoding and quoting in a synthetic fixture | User accepts ambiguous choices and fixture revision |
| B · Implement | Own exporter only, read A | Registered check matches approved fixture including embedded quotes |
| C · Document | Own export guide only, read A | Documented columns match A, examples use synthetic values |
| D · Integrate | One owner reviews B and C, reads diff and evidence | No sign-in changes, both checks present, unresolved cases disclosed |

B and C may overlap after A. D waits for both. If the guide is one sentence and coordination evidence is weak, show the single-task alternative first. No model names are prescribed by the example.

**Release decision.** Require an approved policy from 05, end-to-end synthetic coverage of edits, cancellation, no-evidence fallback, overlap, revocation, stale draft, partial queue and repeated check failure. Compare accepted work, total usage including planning, human corrections and elapsed time against ordinary drafting on approved evaluation work. Hold expansion if quality falls, cost shifts into the coordinator, evidence is inconclusive or a model call lacks explicit authorization. Disable the entry point independently of existing drafts and queued tasks.
