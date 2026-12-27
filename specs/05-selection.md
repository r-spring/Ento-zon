# 05 · Task classification, difficulty and model selection

**Decision** — Given the information available before work starts, which provider, served model revision and effort are likely to satisfy this acceptance contract at the lowest defensible resource cost? Sometimes the answer is a local check, a clarifying question or no supported recommendation.

## Independent starting assignment

Own Ento-zon selection/ only. Begin with pure classification and ranking functions on synthetic profiles and the shared decisions.json cases. No provider sessions, training on personal records, UI wiring or policy activation. Expose separate contracts classify(features, rubric), compare(profile, evidence, constraints) and explain(decision). Provide a lane-local adapter stub for the eligibility records from 04. Send the rubric version and input requirements to the integration owner for 03. Do not wait for live data to define the functions. Do wait for evidence before recommending a real model.

## M1 · Freeze the task profile

Use the first user-approved brief for each scope revision. Derive categorical hints locally in the host. The engine receives approved features rather than the prompt. If fields are missing, return uncertainty and allow correction. A change in scope creates a new profile. Preserve the previous version, prediction, user correction and reason separately.

| Axis | Starting vocabulary | Decision it affects |
|---|---|---|
| Primary family | implementation, debugging, validation, research, synthesis, design, transformation, operations, orchestration, mixed, unknown | Relevant evidence pool |
| Operation | inspect, diagnose, generate, edit, reconcile, verify, critique, coordinate | What constitutes success |
| Role | standalone, coordinator, delegated, integration | Which overhead belongs to the job |
| Source structure | single, join, conflicting, unknown | Reconciliation burden |
| Size | input volume band, output units, files and deliverables | Predicted context and production cost |
| Complexity | Number and coupling of dependencies, interfaces and state transitions | Integration work |
| Difficulty | Uncertainty and depth of reasoning under the rubric below | Technical suitability |
| Ambiguity | Missing objective, constraints, acceptance or authority | Clarify before routing |
| Risk | read-only, reversible change, consequential, unknown | Manual gates and permissions |
| Environment | Required tools, platform, context, data locality and permitted actions | Candidate eligibility |

Map old Long Horizon families only through a reviewed crosswalk. For instance, an old general bucket cannot tell debugging from generation. Preserve unknown classifications. An explicit task operation overrides a keyword. Mixed deliverables receive child profiles if independently checkable. Never infer a model's suitability from prompt length alone.

### Proposed reproducible rubric v1

Score each dimension 0, 1 or 2 with a reason code. Keep missing values unknown. Compute a range by assigning unknowns both extremes. Ask for clarification when that range crosses a routing boundary. This is an initial hypothesis to validate, not a trained score.

| Dimension | 0 | 1 | 2 |
|---|---|---|---|
| Method uncertainty | Known exact procedure | Choose among known approaches | Discover or establish the method |
| Inference depth | Direct lookup or substitution | Several dependent deductions | Competing explanations or interacting invariants |
| Evidence conflict | Complete and consistent | Incomplete but reconcilable | Contradictory evidence requiring adjudication |
| Verification difficulty | Deterministic oracle | Partial check plus inspection | Indirect or judgment-dependent evidence |

Difficulty equals 1 plus the integer floor of (sum + 1) / 2, capped at 5. Bands are 0 → 1, 1–2 → 2, 3–4 → 3, 5–6 → 4, 7–8 → 5. Independently classify complexity from 1 for a single isolated operation to 5 for tightly coupled cross-system state changes. Capture dependency counts and the reason for each rating. Unknown acceptance criteria trigger clarification rather than automatically adding difficulty points.

- Convert 1,000 rows by a fixed rule and check exact totals. Difficulty 1, large size. Prefer a deterministic transform if authorized.
- Diagnose one intermittent cross-process failure with competing hypotheses and a partial reproducer. Scores 2, 2, 1, 1 give difficulty 4 despite a short brief.
- Publish a previously verified artifact. Difficulty may be 1. Consequential action still requires explicit authorization.
- “Improve this” with no acceptance criterion. Ask what success means. No inferred maximum effort.

For calibration, collect independent pre-execution ratings on a stratified sample. Compare exact and within-one-band agreement, weighted disagreement and unknown rate by family. Test whether observed failure or intervention risk rises with predicted difficulty within comparable configurations. Compare against family-only and length-only baselines. If it adds no out-of-sample value, keep the descriptive dimensions and revise the mapping. Never insert realized reasoning tokens, duration, retries, selected model or success into that task's initial score.

## M2 · Define the comparison

The primary unit is one independent accepted goal or an explicitly scoped worker result. Evaluate worker and root outcomes separately. A worker success cannot establish root success. Define the deadline, required checks, acceptance evidence and reopening window before comparisons. Proposed default follow-up is seven days after initial acceptance. Recent items are pending. Track first-pass acceptance, eventual acceptance, unresolved failures, corrections and latency separately.

A candidate is provider plus exact model revision plus effort setting plus execution mode. Preserve requested and confirmed effort. If effort cannot be confirmed, analyze requested-setting policy as such. Never make a served-effort claim from a request. An alias changing model revision starts a fresh cohort. Account capacity is an availability constraint, never a quality grade.

1. Remove candidates violating user allowlists, locality, required tools, context, model availability or permission constraints. No permission escalation, silent downgrade, automatic account switching or hidden fallback.
2. Require current eligibility from 04 for each claimed metric. Prefer exact operation, role, difficulty, complexity, source structure, platform and risk. Show neighboring data only as exploratory context unless transfer has passed a separate held-out evaluation.
3. Compare like work. Match pre-task characteristics and availability. Record which alternatives were available when the user chose. If difficult cases went almost exclusively to one model, label lack of overlap and abstain. Observational association alone cannot prove a different choice would have succeeded.
4. Track initial-choice policy outcomes including later switches and rework. A successful rescue counts toward eventual policy success, never first-pass success for the initial model. Credit each call's consumption to the actual configuration when known.

## M3 · Rank only after quality

Before looking at evaluation results, specify a per-family minimum acceptance probability, maximum tolerable degradation against the current choice, meaningful savings and uncertainty level. Illustrative review values are 90% minimum quality, 2 percentage points noninferiority margin, 10% minimum cost improvement and one-sided 95% confidence. No value is an approved production default. A missing policy means abstain.

Use conservative lower confidence bounds for quality and paired differences. Require both absolute quality and noninferiority. Include missing-outcome sensitivities from 04. Compare cost only among qualified choices.

**Resource objective.** Sum all attributable costs of eligible attempts, coordinators, children, integration, checks and failed work. Divide by independently accepted goals. If there are no accepted goals or material cost is unbounded, report unavailable. Use a versioned price table with currency, date, billing unit, cache rules and reasoning inclusion only when available. Keep recorded charges, modeled API-equivalent cost, subscription quota and token counts distinct. Choose one comparable unit before evaluation. No spending ceiling.

Rank by supported savings against the baseline after uncertainty. Show a tie or Pareto alternatives for indistinguishable cost, speed or human intervention tradeoffs. Do not treat an extra dollar, a minute and a correction as interchangeable without a user-defined utility. Report median and high-percentile elapsed time. Preserve an explicit user selection.

**Worked example, synthetic.** A costs 0.80 per accepted result with quality lower bound 0.86. B costs 1.00 with lower bound 0.93. C is the incumbent at 1.25 with lower bound 0.94. Under a 0.90 floor A is excluded. B has 20% point savings. Choose B only if the paired quality difference clears the margin, conservative savings clear the policy and coverage passes. Otherwise retain C or show insufficient evidence. No arithmetic based on the point estimates alone can establish those conditions.

## M4 · Evidence size and evaluation

- Keep complete worker trees, revisions, duplicates and matched pairs together. Split development and evaluation by time. Hold out whole projects for cross-project claims. Fit thresholds on development data and freeze them before evaluating later work.
- For estimating one independent proportion, the planning approximation n = z²p(1−p)/e² yields 385 at p = 0.5, z = 1.96 and e = 0.05. It says nothing about adequacy for comparing two models at a 2-point margin. Plan power per comparison from baseline, margin, target power, pairing, clustering, missing verdicts and multiplicity.
- Start with a transparent stratified estimator. Consider partial pooling only after demonstrating improved calibration on unseen roots without hiding weak cells. Report calibration by predicted probability band, Brier score, decision coverage, abstention rate, quality difference and realized cost per accepted root against the user's existing policy and a fixed eligible baseline.
- A paired study requires explicit opt-in for each scope, equivalent clean inputs, identical checks, randomized order, blinded assessment where practical and separation from production side effects. Never duplicate live model work automatically.
- Log the recommendation, evidence version, accepted or overridden selection and subsequent outcome separately. A recommendation changes future sampling. Maintain a time-separated audit sample. No automatic experimentation or policy promotion.

## M5 · Output and change control

Return status (recommend, retain, clarify, deterministic, abstain), profile version, eligible options, excluded reasons, sample counts, uncertainty, metric units, evidence window, missingness, expiry and override flag. No credentials, prompt text or executable actions. Stable reasons include sparse, stale, drift, unavailable, mixed_units, no_overlap, quality_floor, permission, ambiguous_scope and unverified_effort.

Release a shadow report only after the shared cases pass. Promotion to a visible suggestion requires an approved frozen policy, successful later evaluation, bounded bias assessment and rollback version. Refresh evidence locally after authorized outcomes. Invalidate stale or deleted contributions immediately. Recompute proposals on an agreed cadence and show the difference before adoption. Revert to manual choices on missing evidence. Never let the planner choose a configuration just because a button exists.
