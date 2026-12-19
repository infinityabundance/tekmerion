# XCII.756 — T11.118.14 certified general bound synthesis with exact inequality certificates

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit
  `030b08030de16a79696574be6f1302a85457b96a`
- supersedes: []
- superseded_by: null
- Task: T11.118.14 (P0), under decision 0010 (`16G` heavy cap; targeted checks
  capped at `1G`/`2G`/`3G` because available memory was `12–13G`)
- Related: `AGENTS.md` §4/§7a/§7b/§8, `TODO.md` T11.118.14, XCII.733/734/744/
  745/740, `tools/linear_bound_cert.py`, `tools/sparse_linear_cert.rs`,
  `tools/incremental_dsfb.rs`, `tools/native_arith_check.rs`,
  `tools/modular_arith.py`,
  `research/fixtures/dsfb-discovery/folded_correction.semantics`,
  `research/fixtures/modular-arithmetic/cases.json`

Repository state line generated with `tools/receipt_state.sh` before the
receipt was added:

```text
base=030b08030de16a79696574be6f1302a85457b96a branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

`tools/linear_bound_cert.py` is a standalone exact-rational prototype extending
the relational equality certificate architecture to linear inequality bounds:
for `A x = b`, `C x <= d`, `q^T x <= u` it constructs exact multipliers
`lambda, mu` with `A^T lambda + C^T mu = q`, `mu >= 0`,
`b^T lambda + d^T mu <= u`, records an exact feasible witness, seals a canonical
SHA-256 certificate, and independently replays every certificate; synthesized
Farkas infeasibility and unbounded-ray refusals are also exact and verified.
On the committed fixture it certifies 6 bounds, including real carry/quotient/
correction bounds derived from the committed residual-directed discovery (DSFB)
semantics and a real Barrett quotient-error relaxation bound, and refuses 5
infeasible, unbounded, tighter-than-implied and integer-only cases without
faking nonlinear/modular/integer completeness.

## 2. Files added

Digests are `sha256sum` on the committed implementation tree:

| path | role | size (B) | sha256 |
|---|---|---:|---|
| `tools/linear_bound_cert.py` | standalone exact rational Phase-I simplex bound engine, canonical certificate emitter/parser, independent verifier, Farkas/unbounded witnesses, native equality export, fixture report/check/bench CLI | 62,614 | `64186eae3eb5a6f9209285d7ca2837a8123536d86f084147821d3825683a32ab` |
| `tests/test_linear_bound_cert.py` | 14 stdlib-only tests: independent exact `Fraction` certificate/witness/multiplier replay, committed DSFB/Barrett fixtures, correlated transfer, Farkas/ray refusal checks, tamper/malformed/digest/report refusals, native interop, path guard | 31,560 | `befb20fff44e30e8565ca9a129e2b84612f77a09c522ba80d9081a60b3b0e383` |
| `research/fixtures/linear-bounds/cases.json` | committed fixture: 11 cases (6 certified, 5 typed refusals) with sources and canonical system texts | 5,240 | `a2e5a55c057776170b886776c2a75f35737fa304c4066216c08effb950fd23ed` |
| `research/fixtures/linear-bounds/*.system` | 12 canonical input systems matching the fixture cases (real DSFB carry/quotient/correction, Barrett relaxation/integer-target, correlated pairs, infeasible/unbounded/not-certified controls) | — | (each < 500 B) |
| `research/fixtures/linear-bounds/README.md` | fixture provenance, exact expected bounds/refusals and declared linear-fragment limits | 4,858 | `9ec57985f8a0ac7a918ed26f88c8c8dbcef9eb99e560a09db812f213976ab413` |
| `research/receipts/xcii756-linear-bound-cert-results.json` | deterministic evidence report: per-case canonical certificates/refusals, exact witnesses/multipliers, LP operation counts, fixture digest and summary | 13,647 | `f0ae77afbb40b0197376087ef8e67a2f086dd8abd05d991d851a39c3eb8d33d7` |

No `src/**`, frozen sealed-clean manifest/meta, or `research/sealed/frozen.json`
file changed relative to pre-task base `0d394a10`:

```text
$ git --no-pager diff --name-only 0d394a10 HEAD -- src research/sealed/frozen.json research/sealed/sealed-clean | wc -l
0
```

## 3. Exact mechanism and verification boundary

- **Input fragment and certificate.** The input grammar
  `tekmerion-linear-bound-system/v1` declares sorted variables, canonical exact
  rational equalities `A x = b`, non-strict inequalities `C x <= d`, and one
  target `q^T x <= u`. A certificate
  `tekmerion-linear-bound-cert/v1` embeds the system, an exact feasible point
  `witness`, ordered exact rational multipliers `lambda=e*` and `mu=i*`, and a
  SHA-256 digest of the canonical payload.
- **Construction.** Exact `Fraction` Phase-I simplex with Bland's smallest-index
  rule and exact ratio tests (no floating point) is used in this order:
  1. primal feasibility over free variables `x = x+ - x-` plus inequality
     slacks produces the feasible witness;
  2. if primal infeasible, a Farkas search constructs exact `lambda` (free),
     `mu >= 0` with `A^T lambda + C^T mu = 0` and
     `b^T lambda + d^T mu < 0` (normalized to `<= -1`), independently rechecked
     before reporting `Infeasible`;
  3. dual multiplier feasibility over `lambda = lambda+ - lambda-`,
     `mu >= 0` and bound slack `s >= 0` solves
     `A^T lambda + C^T mu = q`, `b^T lambda + d^T mu + s = u`;
  4. if no multiplier exists, homogeneous ray feasibility solves `A r = 0`,
     `C r <= 0`, `q^T r >= 1`, independently rechecked before reporting
     `Unbounded`; otherwise `NotCertified` is refused.
- **Independent checker.** `verify_certificate_text` checks strict LF/canonical
  grammar, exact payload SHA-256, that the witness satisfies every equality and
  inequality, that every `mu >= 0`, the exact coefficient identity for every
  declared variable, and the derived bound `b^T lambda + d^T mu <= u`. Wrong
  sign, coefficient, bound, witness, non-canonical rational/ordering, malformed
  shape, digest tamper and infeasible-system certificates all fail closed with
  typed refusals; missing files fail with `MissingCertificate` (rc 2).
- **Correlated variables.** The joint polyhedron is kept intact; no interval
  abstraction exists in the tool. The fixture pairs `x - y = 0, x <= 3` with
  target `y <= 3`: the certificate uses equality multiplier `-1` and inequality
  multiplier `1`, and removing the equality makes `y` unbounded with exact ray
  `r = (1, 0)` (proved by the independent refusal test).
- **Formal fragment limits.** The exact fragment is rational linear equalities
  and non-strict linear inequalities over finitely many free rational variables
  (the rational LP/Farkas fragment). It does not cover nonlinear/bilinear terms,
  floor/modular or integer congruences, strict inequalities, mixed-integer or
  disjunctive reasoning, or quantified formulas. The Barrett integer error bound
  `q - q_hat <= 2` needs floor/integrality; the rational relaxation only yields
  `q - q_hat <= 1039/512`, so the stronger integer target is refused
  `NotCertified` rather than claimed.
- **Interoperation and blocker.** The equality part of a verified bound
  certificate is exported as a canonical `tekmerion-native-arith-cert/v1` and
  accepted by compiled `tools/native_arith_check.rs` (tested). The tool reads
  the committed DSFB semantics and modular fixtures as exact provenance; it does
  not call or replace `sparse_linear_cert.rs`/`incremental_dsfb.rs`. Honest
  integration blocker into production `src/tools/arith_derive/**`: the
  production pipeline currently constructs equality-only scaled certificates
  and has no shared typed inequality-multiplier/witness object or LP/no-good
  certificate consumer, so wiring these bound certificates into `arith_derive`
  and the emitter remains the exact unimplemented step.

## 4. Real bound extraction (actual outputs)

Committed DSFB semantics `folded_correction.semantics` facts:
`s0: c + x_c = 7`, `s1: cr - x_c = 8`, `n0: cr >= 0`; `s6: q + y_q = 0`,
`s7: qr - y_q = 1`, `n1: qr >= 0`; `s2: d + 2*z_d = 0`, `s3: z_d = 0`,
`s8: raw - z = 3`, `s9: corr + 11*d - z = 3`.

Derived exact certificates (from `research/receipts/xcii756-linear-bound-cert-results.json`):

```text
folded_correction_carry: lambda=(1/1,1/1) mu=(1/1) derived_bound=15/1 target=15/1
  digest=e6fc234a165f34bddafbd5ccca17f3e76dba3cfcb7e84accfdbe65c4e947f68c
  witness: c=15/1 cr=0/1 x_c=-8/1
folded_correction_quotient: lambda=(1/1,1/1) mu=(1/1) derived_bound=1/1 target=1/1
  digest=c4289241620943bf59e021d0faa1ff7ccedba41c26df0a00cab67201104732b3
  witness: q=1/1 qr=0/1 y_q=-1/1
folded_correction_correction: lambda=(11/1,-22/1,1/1,-1/1) derived_bound=0/1 target=0/1
  digest=99dcbb6bb95f026353bf990584535f61197f334e4432a7003aa8c91792ccd3be
  witness: corr=3/1 d=0/1 raw=3/1 z=0/1 z_d=0/1
barrett_relaxed_bound: lambda=(15/256,1/512,-1/17,1/4352)
  mu=(15/256,0/1,1/512,0/1,0/1,1/17) derived_bound=1039/512 target=1039/512
  digest=5dea29b345ae967c8253b61051eadae0e1f3c5cc2012a30234dbd15782790521
  (committed bar17_error2_2703: p=17 base=8 n=2 x=2703; exact integer error 2
   is outside the linear rational fragment and refused NotCertified)
```

Other fixture dispositions from the report: correlated transfer `y <= 3`
(digest `e8cd16d24bbf848a8527cf13712d3d452a6c77b435e23e30137a64f8c06f8238`);
correlated sum `2x+2y <= 10` (digest
`19e2d55bf4ace967304d2b332980f7d804195650ba54963580c0615a87a3703b`);
`infeasible_equalities` and `infeasible_inequalities` refused `Infeasible` with
verified Farkas witnesses (`constant=-1/1`); `unbounded_target` refused
`Unbounded` with verified ray `x=1/1 y=0/1` gain `1/1`;
`not_certified_tighter_bound` and `barrett_integer_target` refused
`NotCertified`.

## 5. Tests, benchmark and checks (actual outputs)

Targeted tests (capped `2G`, one process at a time):

```text
$ TEKMERION_CAP_LEDGER=.bench/t11_118_14/sessions.jsonl tools/cap.sh --timeout 600 2G -- python3 -m unittest tests.test_linear_bound_cert -q
cap.sh: preflight memory available_gb=13 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
----------------------------------------------------------------------
Ran 14 tests in 0.744s

OK
cap.sh: group=2948107 rc=0 sampled_group_peak_rss_kb=209252 max_process_vmhwm_kb=216008 elapsed_s=0.787
```

Measured operations/timing (200 iterations, capped `1G`; exact median wall
milliseconds and deterministic simplex operation counts):

```text
$ tools/cap.sh --timeout 300 1G -- python3 tools/linear_bound_cert.py bench research/fixtures/linear-bounds/folded_correction_carry.system --iterations 200
carry: solve median_ms=0.321971 mean_ms=0.32386 max_ms=0.446171 min_ms=0.317532;
       verify median_ms=0.053961 mean_ms=0.054385 max_ms=0.070512 min_ms=0.052758;
       ops primal rows=3 cols=7 pivots=3, dual rows=4 cols=6 pivots=4;
       digest=e6fc234a165f34bddafbd5ccca17f3e76dba3cfcb7e84accfdbe65c4e947f68c
       cap.sh: group=2962456 rc=0 sampled_group_peak_rss_kb=25840 max_process_vmhwm_kb=26932 elapsed_s=0.119
$ tools/cap.sh --timeout 300 1G -- python3 tools/linear_bound_cert.py bench research/fixtures/linear-bounds/barrett_relaxed_bound.system --iterations 200
barrett: solve median_ms=2.648137 mean_ms=2.651893 max_ms=2.828644 min_ms=2.6335;
         verify median_ms=0.170318 mean_ms=0.170532 max_ms=0.186267 min_ms=0.167422;
         ops primal rows=10 cols=20 pivots=11, dual rows=8 cols=15 pivots=16;
         digest=5dea29b345ae967c8253b61051eadae0e1f3c5cc2012a30234dbd15782790521
         cap.sh: group=2962509 rc=0 sampled_group_peak_rss_kb=27352 max_process_vmhwm_kb=27352 elapsed_s=0.609
```

A broader `python3 -m unittest discover -s tests -p 'test_*.py'` run under a
`3G` cap ran 508 tests in 74.881s and exited 1 with pre-existing/environment
failures unrelated to this prototype: 2 stale lifecycle/perf derived checks and
2 stale performance-ambitions derived checks (the prior commit changed
`TODO.md`/marginal-cost without refreshing them; this mark commit refreshes all
four derived reports), 4 self-containment admission fixture errors caused by
`reserve_populations`'s process-global audit hook ordering (the module passes
alone: 7 tests, rc 0), and 1 nested-cap failure in `sealed_clean_tomont` because
the outer `3G` cap cannot be raised to the inner `4G` request (the module passes
alone: 6 tests, rc 0). No new test failed.

Tool/report self-check:

```text
$ python3 tools/linear_bound_cert.py --check
linear_bound_cert: OK (cases=11 certified=6 refused=5 refusal_kinds=3)
$ python3 tools/linear_bound_cert.py verify-report research/receipts/xcii756-linear-bound-cert-results.json
linear_bound_cert: verified cases=11 certified=6 refused=5 sha256=9a803e6499613009c68b40bd9c0f7d09061dce899b3c4c49e49af5f2099103c6
```

Capped session ledger summary (7 sessions: targeted tests, benches, and the
one broader-suite run above; the sole nonzero rc is that unrelated broader run):

```text
$ python3 tools/session_budget.py --ledger .bench/t11_118_14/sessions.jsonl
kernel_sessions=7 elapsed_s=78.004 max_session_s=74.968 nonzero_rc=1
```

Proof access and exposure log:

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"'
"content_read": false,
  "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 6. Derived reports, lint and blob-size check

Derived reports refreshed after the task mark and receipt insertion
(`research_dashboard.py`, `marginal_cost.py`, `lifecycle_perf_receipt.py`,
`performance_ambitions_report.py`); all checks pass byte-current.  Relevant
Python modules also pass after refresh (44 tests rc 0; dashboard tool 11 tests
rc 0).

```text
$ python3 tools/linear_bound_cert.py --check
linear_bound_cert: OK (cases=11 certified=6 refused=5 refusal_kinds=3)
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=61 measured_kernel_sessions=2744 measured_elapsed_s=105502.343 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
$ python3 tools/arith_boundary.py --check | tail -3
arith_boundary: baseline proof_string_blocks=82 proof_string_bytes=385893 emit_lines=44357 emit_bytes=2017370 delta_lines=649 delta_bytes=25880
arith_boundary: refusals=0
arith_boundary: check=ok
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ python3 tools/self_containment_replay.py --check | tail -3
self_containment_replay: OK accepted=279 self_contained=246 unbound=33 replay_verified=11 evidence_derived=268 unrun=0 overall_pass=246 overall_fail=33
$ python3 tools/receipt_lint.py --self-test
receipt_lint self-test ok: 19 cases
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify=ok artifacts=2 store=research/sealed/artifacts
$ python3 -m unittest tests.test_lifecycle_perf_receipt tests.test_performance_ambitions_report tests.test_marginal_cost tests.test_self_containment_admission -q
Ran 44 tests in 13.441s
OK
$ python3 tools/test_research_dashboard.py -q
Ran 11 tests in 3.847s
OK
```

Blob sizes of changed/new paths (all below the 8,388,608-byte limit; this
receipt itself is below 20,000 bytes):

```text
2010335 TODO.md
491454 research/axis-a/marginal-cost.json
98519 research/axis-a/performance-ambitions.json
83403 research/axis-a/lifecycle-perf-receipt.json
66856 research/dashboard.json
62614 tools/linear_bound_cert.py
48738 research/axis-a/marginal-cost.md
45250 research/axis-a/performance-ambitions.md
39539 research/DASHBOARD.md
32640 research/axis-a/lifecycle-perf-receipt.md
31560 tests/test_linear_bound_cert.py
13647 research/receipts/xcii756-linear-bound-cert-results.json
5240 research/fixtures/linear-bounds/cases.json
4858 research/fixtures/linear-bounds/README.md
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=7 elapsed_s=78.004 max_session_s=74.968 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
