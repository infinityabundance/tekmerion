# XCII.37 — independent re-verification, token-level provenance re-audit, and ledger at 185

- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Base revision:** `c435bb5` (`XCII.36: grouped negation close text and cycle receipt (14 accepted)`).
- **Resources at start:** `free -g` reported `available 69` GB; every heavy step ran through
  `tools/cap.sh 12G --`, one evaluator run at a time.
- **Scope:** (A) independently re-verify the 14 XCII.36 acceptances; (B) replace the
  line-based provenance detector with a layout-invariant token detector and re-audit
  every accepted answer; (C) land the ledger at 185 and correct the public claims.

All numbers below are from commands recorded in this receipt, from
`research/receipts/xcii37-token-table.csv` (185 rows), or from
`research/receipts/xcii37-reclassifications.csv` (80 changed rows). Nothing is hand-typed.

## Phase A — independent verification of the 14

Fresh rebuild (sources touched to force recompilation), under the cap:

```
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
  sha256(target/debug/emit)     = d0db427b4f8bb8e48342218f6e88d3a608d395561b7868e3cc76459b5c0d7379
  sha256(target/debug/emit_x86) = c1c749df894aad0a822dc628ca631be057bb7b17893c180b3b5e002253a7bfe4
  cap.sh: group=1610278 rc=0 sampled_group_peak_rss_kb=544192 max_process_vmhwm_kb=526644
```

Protocol per task: fresh `.bench/verify-xcii36/wd_<task>/`, `retrieve-problem.py retrieve`,
emitter `--mode answer`, `combine-answer-and-setup.py <wd> 1`, then
`tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <evaldir> 1`. One evaluator
run at a time. The driver is `.bench/verify-xcii36/run-phase-a.sh`; raw output is
`.bench/verify-xcii36/phase-a-results.txt`.

| task | judge | PROFILE elapsed (s) | `cap.sh` (evaluator run) | answer sha256 | integrity |
|---|---|---|---|---|---|
| `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | OK | 0.711 | `cap.sh: group=1612643 rc=0 sampled_group_peak_rss_kb=825868 max_process_vmhwm_kb=809388` | `8162fecfd9d49af4c5ca12bce6b9f2300d7d5c3b7cdd73a7381b9ac703199b31` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `arm.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | OK | 0.882 | `cap.sh: group=1614287 rc=0 sampled_group_peak_rss_kb=940984 max_process_vmhwm_kb=806404` | `263cd7cdc040d93f0095ac5bb9be0142b25efe577febd4a282f6db43ca4cb23d` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `arm.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | OK | 1.072 | `cap.sh: group=1615959 rc=0 sampled_group_peak_rss_kb=930452 max_process_vmhwm_kb=807228` | `1c5ba139c95e0b530492a36b5749f5c6bdd6ad85be3344a664b1a06b6072dee0` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | OK | 1.143 | `cap.sh: group=1617649 rc=0 sampled_group_peak_rss_kb=891180 max_process_vmhwm_kb=865428` | `e8dd288c11bb30fe4802ee858603c3ccd10cb28f533443a27fbfb071eb7d57b5` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | OK | 1.554 | `cap.sh: group=1620270 rc=0 sampled_group_peak_rss_kb=900788 max_process_vmhwm_kb=865692` | `bf4eb48f71e0dfd14560d9c44b01f0ff44ea410c4f50198a1fc2ba5575ed87e7` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | OK | 1.651 | `cap.sh: group=1622689 rc=0 sampled_group_peak_rss_kb=902544 max_process_vmhwm_kb=863324` | `16e2c11f2e3cd25987e10eb4dc67a47d5a906c57f556ceeca90ebf78d95609ff` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | OK | 0.670 | `cap.sh: group=1625378 rc=0 sampled_group_peak_rss_kb=851480 max_process_vmhwm_kb=811564` | `fd6ecf85e4095bbbf6d653842a1fbaa59c84dac7faff7d58561159768f42d42e` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | OK | 0.796 | `cap.sh: group=1626997 rc=0 sampled_group_peak_rss_kb=823580 max_process_vmhwm_kb=807184` | `eaf65574d1bc9226c38010eab1e9a9befbf24e874b5d9e3460f9a0fe561737e3` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | OK | 0.791 | `cap.sh: group=1628614 rc=0 sampled_group_peak_rss_kb=904080 max_process_vmhwm_kb=851940` | `1e133fccc31149a0f5b9ecf3cba560d8993e1c69d71be9fec8178528e8fb2871` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | OK | 0.971 | `cap.sh: group=1631253 rc=0 sampled_group_peak_rss_kb=922368 max_process_vmhwm_kb=860292` | `04354a05466a4647d4ce6f2cc647c656f117fa71fc29ba9182a211ccffeb5c04` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | OK | 0.559 | `cap.sh: group=1633841 rc=0 sampled_group_peak_rss_kb=844256 max_process_vmhwm_kb=805292` | `f458b74f2936bec9abf84bd3a4d4ee808a6f90dc0077940f42c54926d50a1d16` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | OK | 0.579 | `cap.sh: group=1635439 rc=0 sampled_group_peak_rss_kb=833872 max_process_vmhwm_kb=807740` | `3b4a5335bd15945645e56dc171c3fc1c5e58f14b27db810e80f85a3a5a3558b9` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | OK | 0.674 | `cap.sh: group=1637091 rc=0 sampled_group_peak_rss_kb=896880 max_process_vmhwm_kb=852436` | `90dd37b12afb0e91d36348bd1c2400f63aa7608b38dbea3f9c8096030f3814b0` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |
| `x86.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | OK | 0.712 | `cap.sh: group=1639478 rc=0 sampled_group_peak_rss_kb=893456 max_process_vmhwm_kb=851940` | `827447c24653f04eb46277660c58242b3ec4b5d6986c8f99859c4805b163afb2` | CORE=0 AXIOM=0 CHEAT_WHOLE=1 CSAT_BODY=0 CHEAT_BODY=0 |

Every answer SHA-256 equals the XCII.36 receipt value. Integrity counts are whole-file for
`_CORE_CORRECT`, `new_axiom`, and `CHEAT_TAC`; `CSAT_BODY`/`CHEAT_BODY` are counted from the
last `(fun g ->`. `CHEAT_WHOLE=1` is the known inert comment in the inlined preamble; the
applied body has none. The bench tree was unchanged: `git -C .bench/s2n-bignum-bench
--no-optional-locks status --short` was 39 untracked lines before and after, with no tracked
modifications (`diff` of the two snapshots is empty).

**Phase A verdict: 14/14 OK.** Proceeded to Phase B.

## Phase B — token-level, layout-insensitive detector

The line detector in `tests/provenance_span.rs` measures a contiguous run of normalised
source lines. `src/tools/emit.rs::regroup_lines` changed only line layout and made the six
`optneg` ports report `own_run = 4`; that was **detector gaming**, not independent synthesis.
XCII.37 adds `src/tools/provenance.rs`:

- take the applied tactic body (from the final `(fun g ->`), excluding the OCaml
  `try ( … ) g with e -> …` wrapper;
- remove HOL comments (`(* … *)`, nested; string literals preserved);
- split on whitespace and punctuation into alphanumeric/underscore tokens;
- record `token_run` (longest common **contiguous** token run) and `token_coverage`
  (`token_run / body_tokens`);
- also record `token_lcs` (longest common **subsequence**) and `lcs_coverage`
  (`token_lcs / body_tokens`).

Two layouts of the same token stream measure identically (unit test
`two_line_layouts_of_the_same_tokens_measure_identically`). The comparison is against the
task's own upstream proof (`{arch}/{routine}.ml` under `.bench/s2n-bignum/{arch}/proofs/`).

### Calibration (known anchors)

| cluster | n | lcs_coverage min | lcs_coverage max |
|---|---:|---:|---:|
| known ports (27 pre-existing + six XCII.36 `optneg`) | 33 | 0.9923 | 1.0000 |
| known independent `arm.bignum_sqr_4_8` | 1 | 0.8752 | 0.8752 |

The **contiguous** run does not separate the clusters: the six `optneg` ports have
`token_coverage` 0.3716–1.0000, while many structural tasks reach 1.0000. A single renamed
variable (`q` vs `p`) or one swapped equivalent tactic collapses it. The **ordered-token**
coverage does separate the anchors. The classifier is therefore:

```
ported      if lcs_coverage >= 0.99
structural  if lcs_coverage <  0.88
mixed       otherwise (ambiguous; never forced)
```

with `PORTED_MIN_LCS_COVERAGE = 0.99` and `STRUCTURAL_MAX_LCS_COVERAGE = 0.88` in
`src/tools/provenance.rs`. The thresholds lie in the observed gaps: structural max 0.8752,
next value up 0.8830; highest non-port 0.9899, lowest port 0.9923.

### Measured result (all 185 accepted answers)

| class | n | lcs_coverage min | lcs_coverage max |
|---|---:|---:|---:|
| `ported` | 55 | 0.9923 | 1.0000 |
| `mixed` | 51 | 0.8830 | 0.9899 |
| `structural` | 79 | 0.2145 | 0.8752 |

`arm.bignum_sqr_4_8` is `structural` (0.8752). The six `optneg` are `ported`:

| task | old line class | line own_run | token_run | token_coverage | token_lcs | lcs_coverage | new class |
|---|---|---:|---:|---:|---:|---:|---|
| `arm.bignum_optneg_p256` | structural | 4 | 154 | 0.6039 | 254 | 0.9961 | ported |
| `arm.bignum_optneg_p384` | structural | 4 | 255 | 1.0000 | 255 | 1.0000 | ported |
| `arm.bignum_optneg_p521` | structural | 4 | 261 | 1.0000 | 261 | 1.0000 | ported |
| `x86.bignum_optneg_p256` | structural | 4 | 212 | 0.7138 | 296 | 0.9966 | ported |
| `x86.bignum_optneg_p384` | structural | 4 | 212 | 0.7138 | 296 | 0.9966 | ported |
| `x86.bignum_optneg_p521` | structural | 4 | 97 | 0.3716 | 259 | 0.9923 | ported |

**The earlier `own_run = 4` was a line-layout artefact.** The emitted token streams differ
from the upstream only at a few edited tactics or a renamed modulus argument; 99.2–100% of
each body's tokens appear in order.

### Reclassifications

80 rows changed class (full list, with both detectors' numbers, in
`research/receipts/xcii37-reclassifications.csv`):

- 51 `structural → mixed` (0.8830–0.9899, ambiguous);
- 28 `structural → ported` (the six `optneg` plus 22 short formulaic proofs whose tactic
  text the 15-line detector could not see; the 22 have contiguous coverage 0.7600–1.0000);
- 1 `mixed → structural` (`arm.bignum_mul_4_8`, lcs_coverage 0.5448).

The eight `mux`/`nonzero` closes are `mixed` (0.9683–0.9870), not forced to `structural`.
The structural count **fell** from 143 to 79; that is the measured result, not a regression.

Hash reconciliation: 181/185 current emissions match the audit's `answer_sha256`.
The four exceptions are the documented XCII.25 solver-free p25519 identity updates
(`arm.bignum_{add,double,neg,sub}_p25519`); the audit keeps the XCII.22 hash and the
measurement uses the current artefact of record. The audit has 185 task entries and
`counts = {structural: 79, ported: 55, mixed: 51, unknown: 0}`.

**Limits stated plainly.** `structural` here means *text-structural*: no long common token
run with the upstream proof. It is not proof-DAG independence. DAG corroboration exists for
only 13 tasks (XCII.29): the ports at exactly 1.0 and `arm.bignum_sqr_4_8` at 0.34. The 51
`mixed` rows are genuinely ambiguous under the token measure; they are not assigned a
provenance. No claim of autonomous synthesis is made for a `ported` or `mixed` row.

The XCII.28 inference-profile block is regenerated from the current audit
(`tools/provenance_profiles.sh --write`): its `classification_source` is now the token-level
detector, `structural_measured = 2` (`mul_4_8` and `sqr_4_8`), `mixed_measured = 0`. The
histogram-distance separation still holds; the `total_ratio` separation no longer does,
because the reclassified `mul_4_8` (ratio 0.946) sits below the ported ratio range while
`sqr_4_8` (2.497) sits above it, so the structural set straddles the ported range. The tests
were updated to that measured fact; no threshold was widened.

## Phase C — ledger at 185, guards, public claims

- **Verdict CSV:** `research/receipts/xcii36-official-eval-fixed-width.csv` (`Problem,Verdict`,
  14 rows, all `OK`), from Phase A.
- **`coverage.csv`:** the 14 rows are `official_accepted`, `solver-free`, with the measured
  provenance (six `ported`, eight `mixed`); every accepted row's provenance was replaced by
  the token classification. Derived totals:

```
total=898 accepted=185 unsupported=713 failure=0 arm_accepted=88 x86_accepted=97
op optneg: 14,6,8
op mux: 6,4,2
op nonzero: 6,4,2
provenance: structural 79, ported 55, mixed 51
solver: solver-free 116, solver-assisted 69
```

  `coverage-summary.json`, `coverage-by-op.csv` and `coverage-by-family.csv` were regenerated
  from `coverage.csv` by `.bench/ledger-gen36/gen_aggregates.py`; the key sets are unchanged.

- **`tests/axis_a_ledger.rs`:** the XCII.36 verdict CSV is included; the accepted totals are
  185; the 14 ids are in the solver-free set; the provenance counts are 79/55/51; and a new
  invariant re-derives every class from the audit's `lcs_coverage` and checks
  `token_coverage == token_run/body_tokens` and `lcs_coverage == token_lcs/body_tokens`.
- **`research/axis-a/REPORT.md`:** 185/898 = **20.60%**; ARM 88, x86 97; unsupported 713;
  accepted-by-op refreshed from the ledger.
- **`README.md`:** official acceptance **185/185**; no target-specific cheat **185/185**;
  dependency-closed **157/185** (the XCII.25/30/34 replay set; the 28 answers added afterwards
  — 14 XCII.35 word closes and the 14 XCII.36 fixed-width closes — are not replayed, and no
  claim is made for them); autonomous **text-structural** synthesis **79** (with the caveat
  and the 13-task DAG corroboration); ported **55**; mixed **51**; solver-free **116**. The
  old 93/92/94 "corroborated autonomous structural synthesis" wording and the "answers do not
  contain their proof text" claim are removed.
- **`research/receipts/xcii36-fixed-width-select.md`:** a `## Phase B/C` section records the
  six `optneg` old/new classes and both detectors' numbers, and states that the earlier
  `own_run = 4` was a layout artefact.

## Gates

```
tools/cap.sh 12G -- cargo test --offline
  88 suites, 949 passed, 0 failed   (cap.sh rc=0)
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile ... clean  (cap.sh rc=0)
```

## Files changed

- New: `src/tools/provenance.rs`, `src/bin/provenance_tokens.rs`,
  `research/receipts/xcii37-verification.md`, `research/receipts/xcii37-token-table.csv`,
  `research/receipts/xcii37-reclassifications.csv`,
  `research/receipts/xcii36-official-eval-fixed-width.csv`.
- Modified: `src/tools/mod.rs`, `src/tools/emit.rs` (comment only),
  `research/receipts/xcii22-provenance-audit.json`, `research/receipts/xcii36-fixed-width-select.md`,
  `research/axis-a/coverage.csv`, `research/axis-a/coverage-summary.json`,
  `research/axis-a/coverage-by-op.csv`, `research/axis-a/coverage-by-family.csv`,
  `research/axis-a/REPORT.md`, `README.md`, `tests/axis_a_ledger.rs`,
  `tests/provenance_span.rs` (classification expectations only), `tools/provenance_profiles.sh`.
- No answer bytes changed: `regroup_lines` is unchanged; the 14 Phase A answers are the
  artefacts of record.
