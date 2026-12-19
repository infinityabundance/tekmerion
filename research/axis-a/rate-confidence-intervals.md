# Rate confidence intervals (T11.117.11)

Generated deterministically by `tools/rate_confidence_report.py` from committed repository evidence. Every k/n and every source path/field/line below is derived from the committed files; no rate is hand-typed.

- Confidence level: 95% Wilson score interval.
- Formula: `centre=(p+z^2/(2n))/(1+z^2/n)`, `half=z/(1+z^2/n)*sqrt(p(1-p)/n+z^2/(4n^2))`, `low=max(0,centre-half)`, `high=min(1,centre+half)`, with `z=Phi^{-1}((1+confidence)/2)`.
- Reference: Wilson (1927), Journal of the American Statistical Association 22(158):209-212; Newcombe (1998), Statistical Science 13(2):101-133.
- Scope: counts/censuses (`census`), deterministic campaigns/subsets (`deterministic-campaign`, `deterministic-subset`), a paired sample (`paired-sample`) and protected reserve attempts (`protected-reserve-attempt`) are distinguished; no `census` row is a sampled estimate, and no rate claims coverage/admission/reserve success beyond its recorded source.
- Reproduce/check: `python3 tools/rate_confidence_report.py --check`.

## Rates (28)

| id | k/n | estimate | 95% Wilson CI | kind |
|---|---:|---:|---|---|
| `mutation_fast_killed` | 91/100 | 0.910000 | [0.837738, 0.951927] | `deterministic-campaign` |
| `mutation_fast_survivors` | 9/100 | 0.090000 | [0.048073, 0.162262] | `deterministic-campaign` |
| `mutation_kernel_subset_killed` | 5/5 | 1.000000 | [0.565518, 1.000000] | `deterministic-subset` |
| `mutation_statement_refusal` | 2/2 | 1.000000 | [0.342380, 1.000000] | `deterministic-subset` |
| `paired_perf_wins` | 11/11 | 1.000000 | [0.741167, 1.000000] | `paired-sample` |
| `tomont_real_private_witnesses_checked` | 3/3 | 1.000000 | [0.438503, 1.000000] | `deterministic-subset` |
| `cmul_real_private_witnesses_checked` | 2/2 | 1.000000 | [0.342380, 1.000000] | `deterministic-subset` |
| `answer_self_containment` | 246/279 | 0.881720 | [0.838545, 0.914527] | `census` |
| `evidence_record_completeness` | 246/279 | 0.881720 | [0.838545, 0.914527] | `census` |
| `self_containment_replay_overall` | 246/279 | 0.881720 | [0.838545, 0.914527] | `census` |
| `self_containment_replay_subset` | 8/11 | 0.727273 | [0.434355, 0.902539] | `deterministic-subset` |
| `coverage_official_accepted` | 279/898 | 0.310690 | [0.281283, 0.341711] | `census` |
| `coverage_arm_accepted` | 128/463 | 0.276458 | [0.237685, 0.318909] | `census` |
| `coverage_x86_accepted` | 151/435 | 0.347126 | [0.303904, 0.393025] | `census` |
| `reserve1_proved` | 0/4 | 0.000000 | [0.000000, 0.489891] | `protected-reserve-attempt` |
| `reserve2_emitted` | 3/3 | 1.000000 | [0.438503, 1.000000] | `protected-reserve-attempt` |
| `reserve_v4_contract_supported` | 5/33 | 0.151515 | [0.066505, 0.309199] | `census` |
| `arm_registry_recognised` | 300/463 | 0.647948 | [0.603389, 0.690073] | `census` |
| `sealed_census_registry_recognised` | 18/18 | 1.000000 | [0.824121, 1.000000] | `census` |
| `sealed_pilot_single_attempt_success` | 0/12 | 0.000000 | [0.000000, 0.242494] | `development-fixture-census` |
| `sealed_population2_single_attempt_success` | 0/35 | 0.000000 | [0.000000, 0.098901] | `development-fixture-census` |
| `dependency_sweep_judge_ok` | 109/109 | 1.000000 | [0.965957, 1.000000] | `deterministic-subset` |
| `disclosure_overlap_in_82` | 0/35 | 0.000000 | [0.000000, 0.098901] | `census` |
| `disclosure_already_exposed` | 8/35 | 0.228571 | [0.120659, 0.390173] | `census` |
| `disclosure_heldout_marker` | 22/35 | 0.628571 | [0.463369, 0.768342] | `census` |
| `refusal_site_mutation_killed` | 16/16 | 1.000000 | [0.806392, 1.000000] | `deterministic-campaign` |
| `lifecycle_mutation_killed` | 5/5 | 1.000000 | [0.565518, 1.000000] | `deterministic-campaign` |
| `parser_mutation_killed` | 16/16 | 1.000000 | [0.806392, 1.000000] | `deterministic-campaign` |

## Details and sources

### `mutation_fast_killed` — Mutation campaign killed (fast concrete counterexample search)

- Rate: **91/100** = 0.910000; 95% Wilson CI **[0.837738, 0.951927]** (z=1.95996398454).
- Kind: `deterministic-campaign`.
- Scope: Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; 100 deterministic instruction mutants of the committed private dev-corpus routine, 91 killed by bounded concrete counterexample search (never a proof).
- Sources:
  - `research/experiments/xcii747/fast-results.json`; field killed_fast / mutant_count (and fast_mutation_score)
  - `research/receipts/xcii747-mutation-harness.md`; line(s) 19, 99
- Notes: Census of all 100 generated mutants, not a random sample; bounded development oracle.

### `mutation_fast_survivors` — Mutation campaign recorded survivors (equivalence ledger)

- Rate: **9/100** = 0.090000; 95% Wilson CI **[0.048073, 0.162262]** (z=1.95996398454).
- Kind: `deterministic-campaign`.
- Scope: Same 100-mutant development-fixture campaign; 9 survivors recorded with explicit equivalence reasons under the row precondition/dead final carry, not silently dropped.
- Sources:
  - `research/experiments/xcii747/fast-results.json`; field survived_fast / mutant_count
  - `research/receipts/xcii747-mutation-harness.md`; line(s) 323
- Notes: Complement of killed_fast in the same deterministic mutant set; equivalence reasons in fast-results.json.

### `mutation_kernel_subset_killed` — Bounded kernel/adjudicator mutation subset refused (killed)

- Rate: **5/5** = 1.000000; 95% Wilson CI **[0.565518, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-subset`.
- Scope: Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; bounded 5-mutant representative subset (M013, M043, M050, M052, M059) run through sealed_capture -> HOL kernel -> adjudicate; all 5 refused by kernel/adjudicator.
- Sources:
  - `research/experiments/xcii747/kernel/M013.json`; field killed == true and status == 'killed_kernel_or_adjudicator'
  - `research/experiments/xcii747/kernel/M043.json`; field killed == true and status == 'killed_kernel_or_adjudicator'
  - `research/experiments/xcii747/kernel/M050.json`; field killed == true and status == 'killed_kernel_or_adjudicator'
  - `research/experiments/xcii747/kernel/M052.json`; field killed == true and status == 'killed_kernel_or_adjudicator'
  - `research/experiments/xcii747/kernel/M059.json`; field killed == true and status == 'killed_kernel_or_adjudicator'
  - `research/receipts/xcii747-mutation-harness.md`; line(s) 22, 172
- Notes: Chosen representative subset, not a random sample; the other 95 mutants have fast-counterexample-only evidence.

### `mutation_statement_refusal` — Weak/loose statement mutants refused

- Rate: **2/2** = 1.000000; 95% Wilson CI **[0.342380, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-subset`.
- Scope: Development fixture arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT; two deliberately weakened/loosened statement mutants (S1 weaken conclusion, S2 loosen precondition) refused 2/2 by the sealed binding checker (rc=4) and adjudicator ConclusionMismatch (rc=1).
- Sources:
  - `research/experiments/xcii747/statements.json`; field refused_count / total (and refusal_score)
  - `research/receipts/xcii747-mutation-harness.md`; line(s) 229, 237
- Notes: Deterministic two-mutant specification campaign, not a random sample.

### `paired_perf_wins` — Paired fresh-process performance wins (optimized vs baseline)

- Rate: **11/11** = 1.000000; 95% Wilson CI **[0.741167, 1.000000]** (z=1.95996398454).
- Kind: `paired-sample`.
- Scope: Sealed performance-gate candidate incremental residual-directed discovery (DSFB) schedule vs full recompute on the committed fixture; 11 paired fresh-process elapsed-time samples with deterministic alternating order; exact two-sided sign test p=0.0009765625.
- Sources:
  - `research/receipts/xcii735-sealed-performance-gate-report.json`; field fields.improvement_statistically_supported.evidence.positive_pairs / .samples (also benchmarks.statistics.positive_pairs / samples)
  - `research/receipts/xcii735-sealed-performance-gate.md`; line(s) 48, 102
- Notes: Isolated tool measurement, not a HOL/kernel proof-time claim; all 11 pairs favor optimized.

### `tomont_real_private_witnesses_checked` — Private tomont-real witnesses kernel-checked

- Rate: **3/3** = 1.000000; 95% Wilson CI **[0.438503, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-subset`.
- Scope: Three private synthetic tomont-real development-corpus witnesses (ARM p384-like, ARM p521-like, x86 p384-like) kernel-checked with ===VERDICT=== status=checked (kernel/adjudicator rc=0); not benchmark targets and not a random sample.
- Sources:
  - `research/dev-corpus/tomont-real/sealed-manifest.json`; field tasks (all status=valid; length)
  - `research/receipts/xcii719-tomont-real-witnesses.md`; field ===VERDICT=== status=checked theorem=P_TOMONT_REAL_*; line(s) 144, 162, 180
- Notes: Development corpus witness check; not benchmark coverage or admission.

### `cmul_real_private_witnesses_checked` — Private cmul-real witnesses kernel-checked

- Rate: **2/2** = 1.000000; 95% Wilson CI **[0.342380, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-subset`.
- Scope: Two private synthetic full-reduction cmul development-corpus witnesses (x86 p384-like, x86 p521-like) kernel-checked with ===VERDICT=== status=checked (kernel/adjudicator rc=0); not benchmark targets and not a random sample.
- Sources:
  - `research/dev-corpus/cmul-real/sealed-manifest.json`; field tasks (all status=valid; length)
  - `research/receipts/xcii720-cmul-real-witnesses.md`; field ===VERDICT=== status=checked theorem=P_CMUL_REAL_*; line(s) 139, 158
- Notes: Development corpus witness check; not benchmark coverage or admission.

### `answer_self_containment` — Accepted answers self-contained against public query + allowlist

- Rate: **246/279** = 0.881720; 95% Wilson CI **[0.838545, 0.914527]** (z=1.95996398454).
- Kind: `census`.
- Scope: Static scanner over all 279 accepted rows in research/axis-a/coverage.csv; answer.fed / statement.txt bytes against committed allowlist; 246 self-contained, 33 unbound. Not a proof, replay or admission rate.
- Sources:
  - `research/axis-a/answer-self-containment.json`; field summary.self_contained_rows / summary.scanned_rows (summary.accepted_rows=279, summary.unbound_rows=33)
  - `research/axis-a/answer-self-containment.md`; line(s) 12, 10
- Notes: Full census of accepted rows; unbound identifiers are fail-closed, not repaired here.

### `evidence_record_completeness` — Evidence records complete (17 recorded components, internal consistency)

- Rate: **246/279** = 0.881720; 95% Wilson CI **[0.838545, 0.914527]** (z=1.95996398454).
- Kind: `census`.
- Scope: Audit of recorded component presence and internal consistency over 279 accepted rows and 17 components; 246 fully complete rows, 33 gap rows (246 named gaps). Establishes recorded digests/internal consistency only, not replay or logical closure.
- Sources:
  - `research/axis-a/evidence-record-completeness.json`; field summary.fully_complete_rows / summary.rows (summary.gap_rows=33)
  - `research/axis-a/evidence-record-completeness.md`; line(s) 58, 130
- Notes: Census of recorded evidence metadata, not a re-executed proof rate.

### `self_containment_replay_overall` — Self-containment replay matrix overall pass

- Rate: **246/279** = 0.881720; 95% Wilson CI **[0.838545, 0.914527]** (z=1.95996398454).
- Kind: `census`.
- Scope: All 279 accepted rows in the deterministic self-containment replay matrix: 246 observation-pass/self-contained, 33 refusal-fail/unbound; 11 rows re-executed with real no-prefix sealed captures and 268 rows are explicitly evidence-derived.
- Sources:
  - `research/axis-a/self-containment-replay.json`; field summary.overall_pass_rows / summary.accepted_rows (summary.overall_fail_rows=33)
- Notes: Matrix overall count; only the 11-row replay subset is freshly re-executed.

### `self_containment_replay_subset` — Bounded real no-prefix self-containment replay subset passed

- Rate: **8/11** = 0.727273; 95% Wilson CI **[0.434355, 0.902539]** (z=1.95996398454).
- Kind: `deterministic-subset`.
- Scope: Bounded 11-row subset re-executed with real sequential no-prefix sealed captures (8 pass, 3 unbound fail, 0 blocked); the other 268 rows are evidence-derived, not freshly replayed.
- Sources:
  - `research/axis-a/self-containment-replay.json`; field summary.replay_verified_pass_rows / summary.replay_verified_rows (summary.replay_verified_fail_rows=3)
- Notes: Bounded subset selected for re-execution, not a random sample of all 279 rows.

### `coverage_official_accepted` — Official-accepted coverage rows

- Rate: **279/898** = 0.310690; 95% Wilson CI **[0.281283, 0.341711]** (z=1.95996398454).
- Kind: `census`.
- Scope: Committed benchmark task ledger research/axis-a/coverage.csv: 279 official_accepted rows out of 898 tasks (619 unsupported, 0 official_failure, 0 superseded). Census of the full ledger, not a sampled estimate.
- Sources:
  - `research/axis-a/coverage-summary.json`; field official_accepted / total
  - `research/axis-a/coverage.csv`; field status column: official_accepted count / total rows
- Notes: Cross-checked against coverage.csv at generation time; no coverage change is claimed by this task.

### `coverage_arm_accepted` — Official-accepted coverage rows (arm)

- Rate: **128/463** = 0.276458; 95% Wilson CI **[0.237685, 0.318909]** (z=1.95996398454).
- Kind: `census`.
- Scope: Committed coverage ledger breakdown for arm: 128 official_accepted of 463 arm rows.
- Sources:
  - `research/axis-a/coverage-summary.json`; field by_arch.arm (accepted / accepted+official_failure+superseded+unsupported)
- Notes: Census breakdown of coverage_official_accepted.

### `coverage_x86_accepted` — Official-accepted coverage rows (x86)

- Rate: **151/435** = 0.347126; 95% Wilson CI **[0.303904, 0.393025]** (z=1.95996398454).
- Kind: `census`.
- Scope: Committed coverage ledger breakdown for x86: 151 official_accepted of 435 x86 rows.
- Sources:
  - `research/axis-a/coverage-summary.json`; field by_arch.x86 (accepted / accepted+official_failure+superseded+unsupported)
- Notes: Census breakdown of coverage_official_accepted.

### `reserve1_proved` — Protected reserve1 jailed run proved

- Rate: **0/4** = 0.000000; 95% Wilson CI **[0.000000, 0.489891]** (z=1.95996398454).
- Kind: `protected-reserve-attempt`.
- Scope: Reserve1 protected reserve spend: 4 selected targets, one jailed attempt each, all 4 refused at the classifier/emitter (expected_outcome=proved, observed_outcome=refused). Protected reserve attempt, not a development sample.
- Sources:
  - `research/sealed/reserve1/sealed-results.csv`; field observed_outcome column: proved count / 4 rows; line(s) 2, 3, 4, 5
- Notes: Original record in XCII.641; this report only converts the committed CSV counts.

### `reserve2_emitted` — Protected reserve2 jailed run emitted answers

- Rate: **3/3** = 1.000000; 95% Wilson CI **[0.438503, 1.000000]** (z=1.95996398454).
- Kind: `protected-reserve-attempt`.
- Scope: Reserve2 protected reserve spend: 3 selected x86 de-Montgomery targets, one jailed attempt each; all 3 emitted an answer (emitted 3/3) and all 3 left a DISCH_TAC kernel residual in that run. Emitted is not kernel-checked; later repair/admission is separate history.
- Sources:
  - `research/sealed/reserve2/sealed-results-normalized.csv`; field observed_outcome column: emitted count / 3 rows (kernel_verdict=residual for all 3); line(s) 2, 3, 4
  - `research/axis-a/sealed-reserve.md`; line(s) 28
- Notes: Protected reserve2 attempt; kernel closure at the recorded run was 0/3 and is not claimed here.

### `reserve_v4_contract_supported` — Reserve targets with v4 public-query contracts

- Rate: **5/33** = 0.151515; 95% Wilson CI **[0.066505, 0.309199]** (z=1.95996398454).
- Kind: `census`.
- Scope: Reserve corpus target registry: 5 of 33 reserve targets have a v4 public-query precondition/modulus-class contract; the other 28 are unsupported/fail-closed. Contract coverage census, not spend success or eligibility.
- Sources:
  - `research/axis-a/reserve-target-contracts-v4.json`; field counts.v4_supported / counts.total (counts.v4_unsupported=28)
- Notes: A v4 contract is a prerequisite for eligibility, not a proof or success rate.

### `arm_registry_recognised` — ARM coverage rows recognised by emitter operation registry

- Rate: **300/463** = 0.647948; 95% Wilson CI **[0.603389, 0.690073]** (z=1.95996398454).
- Kind: `census`.
- Scope: ARM rows in coverage.csv admitted to the emitter operation registry (not a close and not a checked theorem): 300 recognised of 463 ARM rows, 163 missing.
- Sources:
  - `research/axis-a/arm-registry-coverage.json`; field summary.recognised / summary.arm_rows (summary.missing=163)
  - `research/axis-a/arm-registry-coverage.md`; line(s) 6
- Notes: Registry admission census only; no control-flow-close or kernel claim.

### `sealed_census_registry_recognised` — Sealed diagnostic census rows recognised by emitter registry

- Rate: **18/18** = 1.000000; 95% Wilson CI **[0.824121, 1.000000]** (z=1.95996398454).
- Kind: `census`.
- Scope: Diagnostic sealed census (18 rows) recognised by the operation registry; this is a registry admission diagnostic, not a proof outcome.
- Sources:
  - `research/axis-a/arm-registry-coverage.json`; field summary.census_recognised / summary.census_rows
  - `research/axis-a/arm-registry-coverage.md`; line(s) 13
- Notes: Diagnostic census, not independent synthesis.

### `sealed_pilot_single_attempt_success` — Sealed pilot development-fixture single-attempt success

- Rate: **0/12** = 0.000000; 95% Wilson CI **[0.000000, 0.242494]** (z=1.95996398454).
- Kind: `development-fixture-census`.
- Scope: Recorded sealed pilot diagnostic population (12 targets, one attempt per target at the recorded 8G cap): 0 answers emitted, all refused. Published development fixture; not a protected reserve attempt and not independent synthesis.
- Sources:
  - `research/axis-a/sealed-report.json`; field populations.pilot.single_attempt_success / populations.pilot.targets
- Notes: Diagnostic census only; no kernel verdict asserted.

### `sealed_population2_single_attempt_success` — Sealed population2 development-fixture single-attempt success

- Rate: **0/35** = 0.000000; 95% Wilson CI **[0.000000, 0.098901]** (z=1.95996398454).
- Kind: `development-fixture-census`.
- Scope: Recorded sealed population2 diagnostic population (35 targets, one attempt per target at the recorded 8G cap): 0 answers emitted, all refused. Published development fixture; not a protected reserve attempt and not independent synthesis.
- Sources:
  - `research/axis-a/sealed-report.json`; field populations.population2.single_attempt_success / populations.population2.targets
- Notes: Diagnostic census only; no kernel verdict asserted.

### `dependency_sweep_judge_ok` — Opt-in dependency-addressed answers judged OK

- Rate: **109/109** = 1.000000; 95% Wilson CI **[0.965957, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-subset`.
- Scope: Judge sweep of opt-in dependency-addressed answers for 210 generated accepted tasks: 109 answers reached the official judge and all 109 returned OK; 25 were syntactically refused and 76 were not run because the 5400 s wall timeout killed the evaluator. Subset of judged answers, not overall coverage.
- Sources:
  - `research/axis-a/dependency-sweep.json`; field totals.judge_ok / evaluator.judged (totals.judge_fail=0)
- Notes: Historical report snapshot; the subset is the 109 judged answers only; not a coverage revision.

### `disclosure_overlap_in_82` — Census targets in the 82

- Rate: **0/35** = 0.000000; 95% Wilson CI **[0.000000, 0.098901]** (z=1.95996398454).
- Kind: `census`.
- Scope: Disclosure-overlap census of the 35 census targets against the 82-name allowlist, existing exposure ledger and default held-out markers; not a success rate.
- Sources:
  - `research/axis-a/disclosure-overlap.md`; field Census targets in the 82; line(s) 60
- Notes: Derived from the committed diagnostic markdown line with regex-extracted k/n.

### `disclosure_already_exposed` — Census targets already in the existing exposure ledger

- Rate: **8/35** = 0.228571; 95% Wilson CI **[0.120659, 0.390173]** (z=1.95996398454).
- Kind: `census`.
- Scope: Disclosure-overlap census of the 35 census targets against the 82-name allowlist, existing exposure ledger and default held-out markers; not a success rate.
- Sources:
  - `research/axis-a/disclosure-overlap.md`; field Census targets already in the existing exposure ledger; line(s) 61
- Notes: Derived from the committed diagnostic markdown line with regex-extracted k/n.

### `disclosure_heldout_marker` — Census targets carrying a default held-out marker

- Rate: **22/35** = 0.628571; 95% Wilson CI **[0.463369, 0.768342]** (z=1.95996398454).
- Kind: `census`.
- Scope: Disclosure-overlap census of the 35 census targets against the 82-name allowlist, existing exposure ledger and default held-out markers; not a success rate.
- Sources:
  - `research/axis-a/disclosure-overlap.md`; field Census targets carrying a default held-out marker; line(s) 62
- Notes: Derived from the committed diagnostic markdown line with regex-extracted k/n.

### `refusal_site_mutation_killed` — Refusal-site mutation score (top-level mutation report)

- Rate: **16/16** = 1.000000; 95% Wilson CI **[0.806392, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-campaign`.
- Scope: Committed top-level mutation-report.json refusal-site campaign: 16 valid mutants, 16 killed, 0 survived, 0 invalid; a complete mutant census, not a sampled estimate.
- Sources:
  - `mutation-report.json`; field killed / valid_mutants (mutation_score, survived, invalid_mutants)
- Notes: Small deterministic refusal-site campaign; not a theorem or benchmark coverage rate.

### `lifecycle_mutation_killed` — Lifecycle mutation score (top-level lifecycle report)

- Rate: **5/5** = 1.000000; 95% Wilson CI **[0.565518, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-campaign`.
- Scope: Committed top-level lifecycle-report.json lifecycle mutant campaign: 5 valid mutants, 5 killed, 0 survived, 0 invalid; complete mutant census.
- Sources:
  - `lifecycle-report.json`; field killed / valid_mutants (lifecycle_mutation_score, survived, invalid_mutants)
- Notes: Complete lifecycle mutant set, not a sample.

### `parser_mutation_killed` — Parser mutation score (lifecycle report field)

- Rate: **16/16** = 1.000000; 95% Wilson CI **[0.806392, 1.000000]** (z=1.95996398454).
- Kind: `deterministic-campaign`.
- Scope: Parser mutation campaign recorded in lifecycle-report.json parser_mutation_score ('16/16 = 1.000'); complete mutant census, not a sampled estimate.
- Sources:
  - `lifecycle-report.json`; field parser_mutation_score
- Notes: Parsed from the committed lifecycle-report.json string field.

## Explicitly not converted

The following committed evidence does not supply a convertible binomial k/n rate (or is excluded by scope/revision rules); it is listed so the omission is explicit.

- `research/axis-a/performance-ambitions.json`; `research/axis-a/performance-ambitions.md`: No binomial k/n rate: contains isolated timing medians and speedup ratios (not binomial proportions); no interval converted.
- `research/axis-a/lifecycle-perf-receipt.json`; `research/axis-a/lifecycle-perf-receipt.md`: No binomial k/n rate: contains stage wall/CPU/RSS measurements and counts (runs/stages), not a success proportion.
- `research/axis-a/marginal-cost.json`; `research/axis-a/marginal-cost.md`: No binomial k/n rate: contains row/window/session cost summaries and medians, not a binomial proportion.
- `research/axis-a/route-census.json`: Historical route-census snapshot (accepted=254/898 at an earlier commit) not mixed with the current 279/898 coverage rate; revision mixing is forbidden (AGENTS.md section 8).
- `research/sealed/reserve3/preregistration.json`: OTS-anchored reserve3 attempt-1 preregistration/run-result, attempt-2 preregistration/run-result and void-attempt1 records are excluded from this task's read scope; no reserve3 outcome rate is converted or asserted.
- `research/sealed/reserve3/run-result.json`: OTS-anchored reserve3 attempt-1 result excluded from this task's read scope; no outcome rate is converted or asserted.
- `research/sealed/reserve3/attempt2/preregistration.json`: OTS-anchored reserve3 attempt-2 preregistration excluded from this task's read scope; no outcome rate is converted or asserted.
- `research/sealed/reserve3/attempt2/run-result.json`: OTS-anchored reserve3 attempt-2 result excluded from this task's read scope; no outcome rate is converted or asserted.
- `research/sealed/reserve3/void-attempt1.json`: OTS-anchored reserve3 void record excluded from this task's read scope; no outcome rate is converted or asserted.
