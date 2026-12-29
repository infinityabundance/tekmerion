# T11.140.4 — CMUL phase-cost measurements and cause analysis

- **Date:** 2026-12-29 (Coordinated Universal Time, UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
  `c3b77e7510367dced24e574d628005953c127838`.
- **Scope:** measurement-only diagnostic for the constant-multiply-modulo
  (CMUL) cost disparity between `x86.bignum_cmul_p521_alt` and
  `x86.bignum_cmul_p384_alt`, with `x86.bignum_cmul_p256` and
  `x86.bignum_cmul_p256_alt` as controls, decomposed into mathematical phases.
  No engine optimisation and no bound-source change are claimed or made.
- **Measurement directory:**
  `research/receipts/t11_140_4_cmul_phase_costs_measurements/` (largest blob
  207,574 bytes, well below 8 MiB; full console logs are gzip-compressed and
  tiny `CMR_STATS` extracts are uncompressed).
- **Acronyms:** CMUL = constant-multiply modulo; HOL = Higher Order Logic;
  OCaml = Objective Caml; CPU = central processing unit; SHA-256 = Secure Hash
  Algorithm 256-bit; RC = return code; GiB = gibibyte; KiB = kibibyte;
  UTC = Coordinated Universal Time; LP = linear programming; CG =
  Chvátal–Gomory; MiB = mebibyte.

## 0. Anchors, conditions and compliance

Anchors before instrumentation and after restoration:

```text
$ sha256sum tools/bridge_cmul.ml
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml
$ sha256sum research/sealed/frozen.json target/release/emit_x86
3be2d50367f5fd26ff5207bd4663db863c91232fe06aeb69d6b42d1ab4866a78  research/sealed/frozen.json
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
RC=0
$ git diff --exit-code tools/bridge_cmul.ml research/sealed/frozen.json
RC=0
```

The temporary diagnostic source copy (207,574 bytes, SHA-256
`e736df5720a0128a776ba59c0af2724f2b23ee8056bf131151a2432c2a250b31`) was
archived only as the evidence text file `instrumented_bridge_cmul.ml.txt`; it
is a measurement copy, not engine source. The tracked source was restored to
the original 202,337-byte file before any capture ran.

No Python was invoked for editing, measurement or verification; no `.py` file
was edited. No `.bench/s2n-bignum/*/proofs` path was read. Only development
objects and public queries already used in T11.139 were read. All four targets
are development-exposed accepted rows. Git writes were left to the
orchestrator.

Resource state was recorded with `free -g` before each stage; the observed
available memory was 55 GiB before instrumentation and emission, 54 GiB before
the p384_alt validation capture, 55 GiB before the p256 capture, 55 GiB before
the p256_alt capture and 54 GiB before the p521_alt capture. Every value is
above the 12 GiB required by the 3× rule for the 4 GiB cap. The files
`free_before_*.txt` are in the measurement directory. Captures ran strictly
one at a time through `tools/cap.sh --timeout 1100 4G` with the unchanged inner
`--cap 4G --timeout 900`; no cap or timeout fired and all four outer captures
returned `rc=0`.

## 1. Methodology

The diagnostic instrumentation is default-off and environment-gated exactly in
the style of the existing `fwd_stat_*` counters in `tools/bridge_fwd_mont.ml`:
`cmr_stat_enabled` reads `TEKMERION_CMUL_STATS = "1"` once at load time, and
only the emitted diagnostic copies contain the instrumentation. Timings use
`Sys.time()` (process CPU time), not wall time. A stack records exclusive CPU
time per phase and inclusive CPU time when nested phases are active; each phase
records its call count. The emitted lines are:

```text
CMR_STATS event=phase phase=<name> calls=<n> seconds=<exclusive> inclusive_seconds=<inclusive>
CMR_STATS event=summary total_seconds=<cpu inside BRIDGE_CMUL_TAC> phase_exclusive_seconds=<sum>
```

The summary line is printed from the `BRIDGE_CMUL_TAC` entry point in a
`try`/exception path so it also appears on failure. Phase wrappers (all at
single definition or call sites to avoid double counting):

| Requested phase | Instrumented site(s) |
|---|---|
| semantic lifting / candidate discovery | `cmr_expand_bignum_int`, `cmr_expand_num_int`, `cmr_initial_rows`, `cmr_q_derive_product_bounds`, `cmr_q_linearise_word_ops`, `cmr_q_word_and_linearise`, atom `setify` steps, `cmr_initial_tbl`, initial bound table fold, `cmr_q_apply_bounds`, `cmr_find_guard_bound` |
| certificate saturation | `cmr_propagate`, `cmr_derive_shift_facts`, `cmr_forced_eqs` |
| quotient candidate | `cmr_q_try_quotient_error`, `cmr_q_quotient_candidates`, `cmr_q_quiet_pass` |
| exact linear certificate solving | `cmr_prove_imps` (single site for `cmr_linear_cert_prove` and `cmr_guarded_int_arith`; path counters `linear_cert_solve_cert_calls` and `linear_cert_solve_int_arith_calls`), direct `cmr_linear_cert_prove` calls in `cmr_forced_eqs` and final assembly, `cmr_solve_linear`, `cmr_eliminate` |
| branch-local reasoning | `cmr_q_branch_force`, `branch_for` recursion, `cmr_q_force_endpoint_pass` |
| certificate replay | `cmr_q_prove_all` (builds the hypothesis bundle, calls `cmr_prove_imps`, applies implications) |
| kernel reconstruction | `finish_branch`, `cmr_prove_w_lt_p`, `cmr_combine_theorems`, final theorem assembly |

The fallback-path wrappers (`kernel_reconstruct_final`,
`kernel_reconstruct_combine`, `kernel_reconstruct_w_lt_p`,
`linear_cert_solve_rational`, `linear_cert_solve_final_direct`) do not appear
in the stats tables because on all four targets `cmr_q_try_quotient_error`
returns a theorem and the close path returns directly from that branch.

Procedure: backup `tools/bridge_cmul.ml` to
`.bench/t11_140_4/bridge_cmul.orig.ml`; apply bounded instrumentation; parse
the source with the pinned HOL Light camlp5 preprocessor (RC=0); emit all four
diagnostic tactics with the release `target/release/emit_x86`, which reads
`tools/bridge_cmul.ml` at run time; immediately restore `tools/bridge_cmul.ml`
from the backup and verify SHA-256 and `git diff --exit-code` (RC=0) before
running any capture. The exact command transcript is `commands.sh`; the hash
record is `source_before.sha256`, `instrumented_source.sha256`,
`source_restored.sha256`, `restore_proof.txt` and `emitted_tactic_hashes.txt`.

Representative capture command (all four are verbatim in `commands.sh`):

```bash
TEKMERION_CMUL_STATS=1 tools/python_free_launch.sh -- \
  tools/cap.sh --timeout 1100 4G -- \
  bash research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p521/bignum_cmul_p521_alt.o \
  --query research/receipts/t11_139_quotient_envelope_implementation_measurements/queries/query_cmul_p521_alt.txt \
  --tactic .bench/t11_140_4/cmul_p521_alt.tactic \
  --workdir .bench/t11_140_4/work_p521_alt --cap 4G --timeout 900
```

An emission command was:

```bash
tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- \
  target/release/emit_x86 --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT \
  --mode answer --out .bench/t11_140_4/cmul_p256.tactic
```

Emission returned RC=0 for all four targets; diagnostic tactic sizes were
591,703–591,747 bytes (original-style T11.139 tactics were about 551,800
bytes).

## 2. Per-target captures and kernel closure

| Target | Limbs | Outer RC | `===CLOSED===` | Inner cap elapsed (s) | Outer cap elapsed (s) | Inner peak RSS (KiB) | Tactic `total_seconds` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `x86.bignum_cmul_p256` | 4 | 0 | 1 | 68.682 | 87.892 | 403,864 | 11.467 |
| `x86.bignum_cmul_p256_alt` | 4 | 0 | 1 | 78.390 | 97.760 | 422,412 | 20.791 |
| `x86.bignum_cmul_p384_alt` | 6 | 0 | 1 | 67.255 | 86.482 | 416,932 | 9.247 |
| `x86.bignum_cmul_p521_alt` | 9 | 0 | 1 | 757.496 | 776.593 | 535,252 | 679.296 |

Every capture log has exactly one `===CLOSED===`, no
`===TACTIC EXCEPTION===`, no `ANSWER_EXCEPTION` and no
`===EXTRACTION FAILURE===`. The HOL kernel accepted the reconstructed theorem
on the captured goal; this is a kernel closure measurement, not an official
evaluator adjudication.

The inner capture elapsed includes proof work outside `BRIDGE_CMUL_TAC`
(loader, ELF definition, instruction simulation, rewriting and
`BIGNUM_LEXPAND_CONV`), while `total_seconds` is CPU time inside
`BRIDGE_CMUL_TAC`. Their differences are 57.215 s (p256), 57.599 s
(p256_alt), 58.008 s (p384_alt) and 78.200 s (p521_alt); the outer-minus-inner
compile/link part is 19.097–19.370 s for all four. Thus the headline capture
elapsed ratio is diluted by roughly 58–78 s of target-independent/proof-plumbing
overhead.

## 3. Phase-cost measurements

All times below are process CPU seconds from `CMR_STATS`; `seconds` is
exclusive (self) time, so the category sum equals `total_seconds` within
0.003 s rounding. `inclusive_seconds` is available in the raw stats files and
is used where nesting matters.

### 3.1 Exclusive CPU cost by instrumented phase category

| Phase category (exclusive) | p256 calls / s (% of total) | p256_alt calls / s (% of total) | p384_alt calls / s (% of total) | p521_alt calls / s (% of total) |
|---|---:|---:|---:|---:|
| Semantic lifting / candidate discovery | 14 / 0.047 (0.41%) | 14 / 0.053 (0.25%) | 14 / 0.061 (0.66%) | 14 / 0.099 (0.01%) |
| Certificate saturation | 6 / 0.013 (0.11%) | 7 / 0.019 (0.09%) | 5 / 0.014 (0.15%) | 5 / 0.032 (0.00%) |
| Quotient candidate control (try + enumerate) | 2 / 0.001 (0.01%) | 2 / 0.001 (0.00%) | 2 / 0.001 (0.01%) | 2 / 0.007 (0.00%) |
| Quotient candidate quiet pass | 1 / 0.003 (0.03%) | 1 / 0.004 (0.02%) | 1 / 0.002 (0.02%) | 1 / 0.008 (0.00%) |
| Branch-local control (`branch_for` + `branch_force`) | 6 / 0.159 (1.39%) | 6 / 0.262 (1.26%) | 6 / 0.025 (0.27%) | 6 / 0.232 (0.03%) |
| Endpoint forcing overhead (self) | 106 / 0.001 (0.01%) | 149 / 0.002 (0.01%) | 39 / 0.001 (0.01%) | 135 / 0.003 (0.00%) |
| Certificate replay overhead (self) | 161 / 0.115 (1.00%) | 218 / 0.190 (0.91%) | 77 / 0.079 (0.85%) | 262 / 0.626 (0.09%) |
| **Exact linear certificate solve (`cmr_prove_imps`)** | **318 / 11.056 (96.39%)** | **394 / 20.171 (97.01%)** | **114 / 8.987 (97.18%)** | **372 / 678.148 (99.83%)** |
| Other linear solve/elimination (`direct`, `eliminate`) | 78 / 0.024 (0.21%) | 88 / 0.037 (0.18%) | 24 / 0.013 (0.14%) | 61 / 0.055 (0.01%) |
| Kernel reconstruction (`finish_branch`) | 6 / 0.010 (0.09%) | 6 / 0.009 (0.04%) | 6 / 0.014 (0.15%) | 6 / 0.024 (0.00%) |
| Pipeline and close-branch glue | 2 / 0.041 (0.36%) | 2 / 0.045 (0.22%) | 2 / 0.051 (0.55%) | 2 / 0.059 (0.01%) |

The detailed uncompressed per-phase `CMR_STATS` extracts are
`stats_p256.txt`, `stats_p256_alt.txt`, `stats_p384_alt.txt` and
`stats_p521_alt.txt`; the aggregated table is also `phase_costs.tsv` and
`phase_summary.txt`.

### 3.2 Inclusive nesting and path counts

| Inclusive phase | p256 s | p256_alt s | p384_alt s | p521_alt s |
|---|---:|---:|---:|---:|
| `pipeline` (whole tactic, 1 call) | 11.467 | 20.791 | 9.247 | 679.295 |
| `close_branch` (1 call) | 11.433 | 20.754 | 9.204 | 679.246 |
| `quotient_candidate_try` (1 call) | 11.354 | 20.664 | 9.114 | 679.084 |
| `quotient_candidate_quiet_pass` (1 call) | 1.301 | 1.530 | 4.413 | 14.095 |
| `branch_local_branch_for` (2 calls) | 9.954 | 18.995 | 4.466 | 659.780 |
| `branch_local_force` (4 calls) | 8.192 | 17.112 | 2.355 | 641.587 |
| `endpoint_forcing` (39–149 calls) | 9.266 | 18.290 | 6.720 | 655.244 |
| `certificate_replay` (`cmr_q_prove_all`, 77–262 calls) | 11.116 | 20.299 | 9.049 | 678.702 |
| `kernel_reconstruct_finish_branch` (6 calls) | 1.696 | 1.796 | 1.904 | 17.534 |

Path split inside `linear_cert_solve`: explicit certificate path
(`cmr_linear_cert_prove`, above the 8-assumption guard) calls were 161 (p256),
218 (p256_alt), 77 (p384_alt), 263 (p521_alt); at-or-below-guard path
(`cmr_guarded_int_arith`) calls were 157, 176, 37 and 109 respectively. The
explicit-certificate call count matches the `certificate_replay` call count
almost one-for-one (161/161, 218/218, 77/77, 263/262), so virtually every
replay call uses the explicit linear certificate route.

## 4. Cause analysis

The measured answer is unambiguous: the p521_alt disparity is dominated by
the **per-call cost of exact linear certificate solving inside certificate
replay**, reached mainly through branch-local endpoint forcing. It is not
explained by lifting, saturation, candidate enumeration or the number of
branch searches.

1. **No lifting/saturation/candidate cost.** On p521_alt, semantic lifting
   used 0.099 s, certificate saturation 0.032 s, quotient candidate control
   0.007 s and the quiet-pass wrapper 0.008 s. All are three or more orders of
   magnitude below the 679.296 s tactic total.
2. **No branch-search explosion.** The search structure is identical in call
   counts across all four targets: `branch_local_branch_for` 2 calls,
   `branch_local_force` 4 calls, `finish_branch` 6 calls. `endpoint_forcing`
   calls are 135 for p521_alt versus 39 for p384_alt (3.46×) and 106/149 for
   the p256 controls; `certificate_replay` calls are 262 versus 77 (3.40×) and
   161/218. The total `linear_cert_solve` calls are 372 (p521_alt) versus 114
   (p384_alt, 3.26×), 318 (p256, 1.17×) and 394 (p256_alt, 0.94×). Thus
   p521_alt makes **fewer** certificate-solve calls than p256_alt and only
   3.3× more than p384_alt, while using 679.3 s versus 9.2 s and 20.8 s.
3. **Per-call linear certificate cost carries the gap.** The mean
   `linear_cert_solve` CPU cost is 0.0348 s (p256), 0.0512 s (p256_alt),
   0.0788 s (p384_alt) and 1.8230 s (p521_alt). The p521_alt per-call cost is
   23.12× p384_alt, 35.61× p256_alt and 52.44× p256. The total ratio factors
   as call-count ratio 3.26 × per-call ratio 23.12 ≈ 73.5, matching the
   observed 679.296 / 9.247 = 73.46 (versus p256_alt: 0.94 × 35.61 ≈ 32.7,
   matching 32.67).
4. **Where the calls occur.** Of the 678.148 s in `linear_cert_solve` on
   p521_alt, 678.076 s is nested inside `certificate_replay`
   (`cmr_q_prove_all` inclusive 678.702 s minus its own 0.626 s), i.e. 99.99%
   of linear-certificate time is spent proving goals in
   `cmr_q_prove_all`. The `certificate_replay` wrapper's own deduplication and
   implication application is only 0.626 s; the expense is inside
   `cmr_prove_imps`. That replay work is reached mainly through
   `endpoint_forcing` (inclusive 655.244 s, 96.46% of the tactic total) and
   `branch_local_branch_for` (inclusive 659.780 s, 97.13%), whose own
   exclusive control times are 0.003 s and 0.001 s. `finish_branch` is
   17.534 s inclusive (2.58%) with only 0.024 s exclusive; its cost is also
   nested certificate solving.
5. **Mathematical reading and relation to T11.139.** In
   `cmr_prove_imps`, every goal with more than 8 assumptions goes to the
   bounded exact rational certificate solver (`cmr_linear_cert_prove`: exact
   `Num` Phase-I simplex/LP feasibility, bounded CG rounding cuts, exact
   certificate replay), and `cmr_q_prove_all` passes all rows, extra facts and
   table bounds as its hypothesis bundle. As the modulus/limb count grows
   (6 limbs for p384_alt, 9 for p521_alt) the row/atom dimensions and branch
   assumptions grow, and the exact LP/certificate work grows superlinearly per
   call. The T11.139 Stage-A receipts recorded 42 rows/81 atoms for p384_alt
   and 43 rows for p521_alt at refusal, with p521_alt needing a folded
   quotient candidate and extra branch-endpoint reasoning (258 assumptions in
   the negative-branch dry run versus 220 for p384_alt); Stage B added the
   generic quotient candidate, conditional-wrap and word-and rules, which
   makes p521_alt close but feeds a larger hypothesis bundle to each
   `cmr_q_prove_all`. That is consistent with the measured 23× per-call cost
   at nearly unchanged call counts. This receipt does not independently
   re-count hypothesis-bundle sizes per call, so the bundle-size explanation is
   an inference supported by the T11.139 system dumps, not a separately
   instrumented count here.

## 5. Historical baseline comparison

The committed T11.139.38 Stage-B logs under
`research/receipts/t11_139_quotient_envelope_implementation_measurements/capture_primary/`
are historical (earlier freeze/source than this tree). Each of the four
committed console logs contains one `===CLOSED===`; their verbatim cap
elapsed times were 68.946 s (p256), 77.139 s (p256_alt), 65.971 s
(p384_alt) and 704.907 s (p521_alt) inner, with outer elapsed 87.314, 95.397,
83.726 and 722.674 s. The new inner elapsed times are 68.682, 78.390, 67.255
and 757.496 s. A separate committed fresh check on the current tree
(T11.140.1, quoted in
`research/receipts/t11_140_memory_priority_consolidation.md`) recorded
p384_alt 67.692 s and p521_alt 757.697 s, agreeing with the new inner values
within 0.4 s and indicating that the diagnostic instrumentation did not
materially change runtime. The historical logs contain no phase breakdown; the
new measurement supplies the decomposition above. All historical facts are
stored in `baseline_historical.txt` and labelled historical there.

## 6. Validation and honest limits

- **Closure:** all four diagnostic captures returned outer RC 0, reached
  `===CLOSED===` (one occurrence each), had no tactic/extraction exception, and
  the HOL kernel accepted the reconstructed theorem. Cap and timeout lines
  show `rc=0` with no cap fire; inner peaks were 400,176–535,252 KiB.
- **Source restoration:** `tools/bridge_cmul.ml` SHA-256 before instrumentation
  and after restoration is
  `c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27`;
  `git diff --exit-code tools/bridge_cmul.ml` and
  `git diff --exit-code research/sealed/frozen.json` both returned RC=0;
  `freeze_sealed_engine --verify` returned `verify=ok` with RC=0. The
  instrumented text was never retained as engine source.
- **Limits:** timings are single-run process CPU times, not wall times; they
  include small `Sys.time()`/stack overhead from the default-off diagnostic
  wrappers (default off in production). Host load variation affects single
  runs. The capture elapsed includes 57–78 s of proof-plumbing/startup work
  outside `BRIDGE_CMUL_TAC` and about 19 s of compile/link in the outer
  wrapper. The explicit-certificate versus at-or-below-guard paths are counted
  separately but their CPU times are combined in `linear_cert_solve`; the
  per-call mean uses all calls, with the certificate-path mean shown only as
  an upper-bounds cross-check (`linear seconds / cert calls`: 0.0687, 0.0925,
  0.1167 and 2.5785 s). Hypothesis-bundle sizes per call were not
  re-instrumented; assumption-bundle growth is inferred from T11.139 dumps.
  Fallback-path phase wrappers were not exercised because the quotient-error
  path succeeded. No optimisation, bound-source change, refreeze or official
  evaluator verdict is claimed.

## 7. Evidence files and lints

The measurement directory contains `commands.sh`, `phase_costs.tsv`,
`phase_summary.txt`, `stats_<target>.txt`, `capture_outer_<target>.out`,
`console_<target>.out.gz`, `free_before_*.txt`, `source_before.sha256`,
`instrumented_source.sha256`, `source_restored.sha256`, `restore_proof.txt`,
`emitted_tactic_hashes.txt`, `baseline_historical.txt`,
`instrumented_bridge_cmul.ml.txt` and `sha256sums.txt`.

`target/debug/receipt_lint research/receipts` was run after writing this
receipt; its output and RC are recorded in
`research/receipts/t11_140_4_cmul_phase_costs_measurements/receipt_lint.out`.
