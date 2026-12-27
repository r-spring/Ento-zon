# 04 · Measurement validation and evidence eligibility

**Outcome** — Produce a reproducible statement of which metrics can support which decision for a specific provider configuration. A missing timing signal must not invalidate verified token totals. A correct counter does not by itself prove model suitability.

## Independent starting assignment

Own Ento-zon validation/ only. Start with a hand-calculated ledger from specs/fixtures/events.jsonl. Build an independent reference calculation without importing the engine reducer. Use validation/fixtures for additional cases. Do not edit the common fixture, engine, adapters, classifier, selection policy or provider accounts. Until approved live evidence exists, all results are synthetic. Record real metrics only in user-approved local storage.

Inputs are projected events, an independent count of eligible units, source totals when available, adapter capabilities, consent gaps and outcome history. Output one coverage record per metric, scope and cohort plus a versioned eligibility decision. The integration owner connects these inputs. Changing a threshold requires a new policy version and a reason recorded before observing evaluation results.

## V1 · Build the denominator first

Use one row per provider, served model revision, requested or verified effort, adapter version, operating system, launch mode, scope and metric. Add family, difficulty, role and project breakdowns where authorized. Report the unpooled table before aggregating. Suppress shared cells with fewer than ten independent roots by default. Evaluate combinations and differences for re-identification before releasing summaries. Cell suppression alone does not guarantee privacy.

| Quantity | Numerator | Denominator |
|---|---|---|
| Capture coverage | Distinct observed eligible starts | Independent consented starts |
| Meter coverage | Starts with complete attributable measurement | Eligible starts including failures and interruptions |
| Turn completeness | Native turn ends with reconciled readings | Independently observed native turn ends |
| Attribution coverage | Units with known served configuration | All observed units at that scope |
| Verdict coverage | Independently decided eligible outcomes | Mature eligible outcomes, including unreviewed work |
| Delegation coverage | Children with verified parent and accounting convention | Independently known children |
| Duplicate rate | Redelivered records | Received records before deduplication |
| Disagreement rate | Comparable units with unequal totals | Units with two comparable readings |
| Correction rate | Accepted items subsequently reopened for defects | Accepted items whose follow-up window elapsed |

Every displayed rate includes numerator, denominator, time window, source lineage and exclusions. Separate unavailable, not applicable, opted out, still open and lost. Zero or absent denominator means unknown. If the parser supplies its own denominator, label the result internal consistency only. Do not infer completeness from a clean parse.

Example with 100 consented starts, 96 observed, 90 completely metered and 80 mature verdicts among 95 mature starts gives capture 96/100, metering 90/100 and verdicts 80/95. The five immature starts remain visible. Coverage among the 96 observed is a different quantity. A platform with no timing markers has unknown reasoning time even when every token matches.

## V2 · Reconcile against known truth

1. **Contract fixture.** By hand derive 2 unique calls out of 3 delivered usage frames, 1 duplicate, 190 total, 90 fresh, 7 reasoning and no reasoning duration. Check the final amended verdict. Never use engine output to generate expected values.
2. **Boundary fixture.** Each lane keeps its own variants. Include repeated page delivery, corrected totals, stale revisions, counter reset, split frame, unsupported version, interrupted turn, unknown model, two overlapping workers and one missing parent. State the expected accepted, rejected, duplicate, skipped and unknown counts.
3. **Source comparison.** Compare the same closed interval, run and cache convention. First compare exact integers. Record signed difference and reason. A second representation of the same source is useful for internal reconciliation but cannot validate provider billing.
4. **Clock comparison.** Compare against controlled monotonic intervals with known event order. Track resolution, clock domain, missing endpoints and drift. Clamp nothing silently. An inverted interval is invalid. Preserve the union-of-waits example from 03.
5. **Outcome audit.** Separate model output, independent checks, user acceptance and later correction. Track disagreements without allowing the producing model to grade itself. An amended verdict supersedes earlier evidence at evaluation time only. Retain an as-of view for reproducibility.

## V3 · Calibrate indirect metrics

For each candidate proxy, preregister target, unit, supported provider versions, simple baseline, intended decision and largest tolerable error. Mask a directly reported metric where it exists. Train and evaluate on different roots and later dates. Hold out entire projects for generalization claims. No worker or revision crosses splits. Avoid using any target-derived field as a predictor. Never train a cross-provider estimator without separate validation on the target provider.

Report sample count, median absolute error, 90th percentile absolute error, signed bias, interval width, empirical interval coverage and error by effort and operation. Avoid percentage errors for zero or tiny denominators. Compare with the median for the same training stratum. A proxy that cannot beat the baseline on unseen data remains descriptive. Never promote an estimate to reported. Reasoning duration requires explicit markers to be treated as observed. If no ground truth exists, retain the proxy in its original units.

## V4 · Proposed admission rules

These are conservative starting proposals for review. They are not observed performance or universal sample sizes. Apply gates independently to each versioned cohort and decision. Do not average a failing provider into a passing one.

| Decision | Proposed minimum | On failure |
|---|---|---|
| Report an observation | Typed source, valid bounds, explicit method and scope | Quarantine the record or affected field |
| Report an aggregate | No unresolved double counts, exact fixture reconciliation and stated missing denominator | Show partial counts and gap reasons only |
| Compare measured consumption | At least 95% attributable metering and 95% known served configuration in each arm, no unresolved counter disagreement among included records | Show descriptive ranges only |
| Compare acceptance | At least 90% independent verdict coverage in each mature arm plus missing-outcome sensitivity | Mark inconclusive if ranking or quality gate can reverse |
| Compare swarm overhead | All included roots have closed worker trees and unambiguous accounting. Show fraction excluded. | Withhold root-cost claims |
| Recommend | All relevant gates plus power, overlap, holdout and quality criteria in 05 | Explicit abstention |

A privacy leak or unapproved scope halts the affected path immediately regardless of sample size. A newly unsupported schema blocks new evidence for that adapter. Any lost delivery marks the interval incomplete. Other metrics can continue under their existing consent.

### Sensitivity and uncertainty

For s successes, f failures and u unknown mature outcomes, conservative success bounds are s/(s+f+u) and (s+u)/(s+f+u). With 85 successes, 5 failures and 10 unknown, the observed 85/90 can conceal a rate as low as 85/100. Report sampling uncertainty separately. If missing costs have no defensible upper bound, do not claim guaranteed savings. Compare matched subsets and characterize excluded cases.

Use Wilson intervals for independent binary descriptions. For repeated roots from a project, resample project clusters then roots, preserving matched pairs and complete worker trees. With too few independent clusters, limit the claim to those projects. Keep a reproducible split manifest, seed, statistic, confidence level and correction for multiple comparisons. Do not treat 100 calls inside a single task as 100 trials.

## V5 · Drift, alerts and release records

- On every import evaluate schema and arithmetic invariants. After each 50 new mature roots or weekly when new data exists, whichever comes first, compare with the last accepted version. This cadence is a proposal for diagnostics, never repeated significance testing for promotion.
- Flag a five-percentage-point coverage drop, new unknown enum, cache convention change or novel missing reason. Invalidate affected estimates on provider revision. Freeze promotion until a new fixed evaluation window is registered. Never silently pool the old release.
- Emit a local report containing dataset revision, policy, source versions, eligibility population, coverage table, exclusions, uncertainty, flags, affected downstream decisions and remediation. Expose the earliest unusable interval without private identifiers.
- **Recovery example.** A parser stops recognizing cache reads. Total tokens can remain eligible if independently verified. Fresh cost becomes unavailable. Reprocess retained authorized inputs only after correcting the adapter. Version the repaired report and invalidate dependent decisions. Record permanent gaps if retention expired.
- **Exit artifact.** Supply a machine-readable eligibility record to 05 with scope, metric, decision, status, reason codes, numerator, denominator, interval, expiry and dataset version. Unknown, stale or missing eligibility denies recommendation. Keep synthetic fixture evidence separate from observed evidence forever.
