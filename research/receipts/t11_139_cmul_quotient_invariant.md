# T11.139.28 — CMUL quotient-error invariant and generic quotient certificates

- **Date:** 2026-12-27 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `8bff6f184eb4ac3d835cc6d452a18a4d964be5eb`.
- **Scope:** analyse the residual quotient atoms of the constant-multiply-modulo
  (CMUL) refusal; derive and wire a generic quotient-error certificate
  (bound, sign split, two-case modular correction) into the shared CMUL
  construction bridge; kernel-capture `x86.bignum_cmul_p256`; transfer to the
  public `x86.bignum_cmul_p256_alt`; preserve the 279-row frozen gate and the
  283/898 coverage ledger; perform the native refreeze this production source
  change requires and update its digest ripple with a decision record.
- **Measurement directory:**
  `research/receipts/t11_139_cmul_quotient_invariant_measurements/` (all files
  below 8 MiB; largest `cmul_p256_alt_emitted_new.tactic` 496,692 bytes and
  `cmul_p256_emitted_new.tactic` 496,672 bytes).
- **No protected or sealed target, query, answer, proof or ledger was read,
  probed, modified or spent.** Only the public development objects
  `.bench/objfiles/x86/p256/bignum_cmul_p256.o` and
  `.bench/objfiles/x86/p256/bignum_cmul_p256_alt.o`, the public queries, the
  pinned development HOL Light (Higher-Order Logic) image, and repository
  sources/receipts were used. No held-out evaluation and no official evaluator
  (decision 0043) was run. No git write operation was performed; commit and
  push remain with the orchestrator. The two pre-existing untracked files
  (`Tekmerion 898 proof compiler roadmap.md`,
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
  were not touched.
- **Decision record:** `research/decisions/0045-quotient-error-certificates-and-refreeze.md`.

## 0. Summary

The eight residual quotient atoms were not a separate arithmetic problem: the
residual is not in the rational row span modulo the modulus, the system is
integer-feasible, and the obstruction is the piecewise/binary structure of the
quotient error. A generic quotient-error certificate now proves
`-p <= r < p` for `r = P - q*p`, splits on `r < 0` versus `0 <= r`, proves the
corresponding exact integer identity and result bound in each branch, and
concludes `W = (c*x) MOD p` using the existing exact linear certificate layer
and kernel lemmas. No target, register, modulus or atom name is inspected.

Results:

- `x86.bignum_cmul_p256`: re-emitted 496,672-byte tactic
  (`86e2e86b…`), kernel capture `===CLOSED===` under a 4 GiB cap, inner
  peak 371,712 KiB, 61.3 s.
- `x86.bignum_cmul_p256_alt`: re-emitted 496,692-byte tactic
  (`145240ef…`), kernel capture `===CLOSED===` under a 4 GiB cap, inner
  peak 410,496 KiB, 71.7 s.
- Accepted-row gate: `TOTAL=283 RC0=283 EMITTED=283 MATCHES_FROZEN=279
  FAILED=0`; the 279 frozen answers are byte-identical to the previous gate
  (`gate_279.tsv` identical). Coverage remains 283/898; no ledger or admission
  row changed.
- New generic kernel selftest: `BRIDGE_CMUL_QUOT_OK checks=25 failures=0`;
  existing certificate selftest remains 68/68 and the forward-Montgomery
  selftest remains 445/445.
- Freeze v2 was refrozen natively because it binds `tools/bridge_cmul.ml`:
  old digest `ce512129…` to new digest `4d3458d8…`, `verify=ok`; digest-pinned
  fixtures/records were updated as a content-preserving ripple and validated
  natively (decision 0045).

## 1. Residual analysis

### 1.1 Structure of the refusal state

The saved refusal state (the decoded rows and residual dump behind the
T11.139.23 bounded refusal `CMR_REAL: cannot force residual quotient atoms
count=8 ... rows=24`) was captured in the scratch dump
`residual_dump_excerpt.txt` (copied from the diagnosis scratch
`dbg_lines.txt`). The state has:

- **24 decoded rows** (22 initial integer/word rows plus the two forced
  endpoint rows `&(bitval carry_s10) = &0` and `&(bitval carry_s23) = &0`).
- **8 residual quotient atoms** that are not eliminated by the row system
  modulo the modulus `p` (NIST P-256 prime):
  `&(val mulhi_s8)`, `&(bitval carry_s40)`,
  `&(val (word_and (word 4294967295) sum_s29))`,
  `&(bitval carry_s33)`, `&(bitval carry_s29)`,
  `&(val mulhi_s27)`, `&(bitval carry_s28)`, `&(bitval carry_s9)`.
- Three further residual atoms whose residual coefficients are exact multiples
  of `p` and therefore vanish modulo `p`: `&(val mulhi_s16)` (coefficient
  `+p`), `&(bitval carry_s17)` (`+p`), and `&(bitval carry_s18)`
  (`-p * 2^64`). The old `cmr_quotient` path could not use the residual
  because of these negative/divisible-by-`p` coefficients
  (`lp_run11.out`: `LPTEST br1 QUOTFAIL CMR_REAL: quotient residual has a
  negative coefficient`).

The eight coefficients in the dump are `2^256 - 1` multiples of `p` plus a
small offset, `2^256`, `2^32 * (2^256 - 1)`, `-2^256`, `-2^64`, and
`-(2^256 - 1)` patterns; full values are in `residual_dump_excerpt.txt`
(lines 377-396). The four free input atoms are `&(val a_0)` to
`&(val a_3)` (and `&a` is the guarded input value).

### 1.2 Modular span and rational versus integer feasibility

An exact integer-modular row-reduction script (`modspan_runs.out`, scripts
`spanlib.pl`, `modspan5.pl`, `modspan6.pl`, `modspan7.pl`) computes the row
span over `Z/pZ` using exact `Math::BigInt` arithmetic (no floating point):

- `rows=24 resatoms=12 natoms=57 rank=24` and
  `residual_in_row_span_mod_p: NO`; the witness columns include the low-word
  accumulation and product atoms (`sum_s34..sum_s40`, `mulhi/mullo_s3..s8`).
- Adding all five endpoint equalities of one sign branch makes the residual
  **YES** in the modular span for both signs
  (`sign0 full: YES`, `sign1 full: YES`).
- Any proper subset is still **NO** (for example `sign0 +c29: NO`,
  `sign0 no-s29: NO`, `sign1 no-c40: NO`), and adding only word-split rows
  (`+wordops`) is **NO**.

Exact HOL Light linear-certificate experiments (`lp_evidence.out`) separate
the rational/integer question from the modular question:

- The direct mask relation `mask = (2^32 - 1) * carry_s29` is **not** provable
  by the exact rational Farkas plus bounded Chvátal–Gomory integer-certificate
  layer from the base rows, the `s29 = (2^64 - 1) * c29` relation, the carry
  bounds and `carry_s18 = 0`:
  `# LPTEST mask_rel_direct FAIL CMR_CERT_NOMATCH: no explicit linear
  certificate for LP_mask_rel_direct (168 assumptions)`.
- This is **not** rational infeasibility of the system: the decoded rows are
  satisfiable and 3,001 concrete inputs satisfy all bounds and the correction
  identity (section 3.4). The mask is a **piecewise** function of the integer
  sign of the quotient error (`mask` is `0` on one sign branch and `2^32 - 1`
  on the other), so no single linear combination of the row equalities can
  express it without the integer case split.
- Once a sign branch is assumed and its endpoint values are forced, exact
  linear certificates succeed for every endpoint and for the final identity:
  `LPTEST br0_mask OK nths=169`, `br0_c33 OK`, `br0_c40 OK`,
  `br0_q_nonneg OK`, `br0_w_le OK`, `br0_final_all OK` (and the same for
  `br1`; `lp_run12.out`, `lp_run19.out`, `lp_evidence.out`).
- Honest negative controls: forcing a wrong branch endpoint (`c40=0` or
  `c33=1` where the sign requires the opposite value) fails closed with
  `CMR_CERT_NOMATCH` (`lp_run14.out`), and an earlier formulation without
  branch forcing proves the bounds but fails the final identity
  (`LP15 neg_final FAIL`, `LP15 pos_final FAIL`, `lp_run15.out`). The final
  branch-forcing chain succeeds with 168-173 exact-certificate hypotheses per
  step (`lp_run19.out`).

Thus the obstruction is **integer/binary case and modular/piecewise
structure**, not a missing rational certificate for a single linear target.
The derived invariant supplies that missing structure.

## 2. Derived invariant, certificate and generality

### 2.1 Quotient-error invariant and correction

For `P = c*x` (the dividend), positive modulus `p`, a quotient estimate `q`
from the decoded rows, and integer remainder `r = P - q*p`:

1. Prove `-p <= r` and `r < p` by exact linear certificates from the decoded
   rows and bounds (in the p256 state these use the existing product-bound
   rows and the `2^32`-split bounds).
2. Split with the kernel theorem
   `CMQ_INT_LT_LE_CASES : !x. x < 0 \/ 0 <= x` into `r < 0` and `0 <= r`.
3. In each branch, bounded exact certificates force only the endpoint values
   that follow from that sign (`carry_s29`, the mask, `carry_s33`,
   `carry_s40`, the high word), then prove the exact integer identity
   `P = Q * p + W` with `W < p`, where `Q = q - 1` on the negative branch and
   `Q = q` on the nonnegative branch. This is exactly the two-case correction
   `z = r + p` if `r < 0`, else `z = r`, with `W = z`
   (`P = (q - 1)p + (r + p)` or `P = q*p + r`).
4. Prove `0 <= Q` with `CMQ_INT_QUOTIENT_NONNEG` (from `0 <= P`, `0 < p`,
   `W < p`, and `P = Q*p + W`), convert the quotient to `num` through the
   kernel integer conversion theorems, and apply the existing
   `CMR_MOD_UNIQ` uniqueness lemma to obtain `W = (c*x) MOD p`.

Both branches satisfy `0 <= W < p` and `W ≡ P (mod p)`, so the written result
is the modular product. The kernel proof of every lemma is part of the tactic
application in the HOL Light session; no new axiom, oracle or external solver
is used.

### 2.2 Generic production machinery (`tools/bridge_cmul.ml`)

All new code is generic over term structure, word widths, bounds and the goal
modulus. The `CMR_QUOT_STANDALONE` block (lines 1130-1813) contains:

- kernel lemmas (`CMQ_*`): integer subtraction/order helpers, `0 <= 2^k`,
  `2^k - 1`, division-modulus rearrangement, word value/ushr/subword/shl/join
  identities, mask low-half identities, word-value nonnegativity and width
  bounds, `CMQ_PROD_BOUND`, integer binary/adjacent/order cases, and
  `CMQ_INT_QUOTIENT_NONNEG`;
- structural word-operation linearisation
  (`cmr_q_linearise_word_ops atoms word_eq_thms`): `word_and` with a
  recognised `2^k - 1` mask, `word_subword (word_join ...)` splitting,
  `word_shl`/`word_ushr` equalities, and split rows/bounds for fresh half
  atoms, with constants normalised by exact `DIMINDEX_CONV`/`NUM_REDUCE_CONV`;
- product-bound derivation (`cmr_q_derive_product_bounds`): from any decoded
  row `K*H + L = U*V` with `K = 2^(word width)`, derives both factor
  orientations (using `INT_MUL_SYM` for the second orientation; this was a
  latent orientation bug found by the new selftest and fixed).

The close helpers added outside the block (lines 2857-3260) provide:

- table/row bookkeeping and a bounded endpoint-forcing pass;
- `cmr_q_quotient_candidates`: scans rows for coefficients equal to `±p` and
  for 3-atom scaled-product rows `2^w * h + l = x * kx` (with `|kx|` neither
  `1` nor `2^w`), adding `x` as a candidate quotient with a preferred sign.
  No atom name, modulus literal, register or task is named;
- `cmr_q_try_quotient_error`: tries each candidate with the sign split and
  branch certificates; `cmr_q_branch_force` uses bounded new caps of 48
  (quiet pass) and 80 (per branch) certificate attempts. These are new
  bounded caps; no existing guard threshold (`cmr_int_arith_guard_limit = 8`),
  split limit (`fwd_split_limit = 4` in the untouched
  `tools/bridge_fwd_mont.ml`), memory cap or route selection was increased;
- `cmr_close_branch_tac` routes through word linearisation, product bounds,
  quiet forcing and the quotient-error close before the old residual path.
  The old path remains as a fallback for states the generic route does not
  apply to.

A source scan of the new blocks contains no target, register, atom or modulus
literal (`QUOT_BLOCK_NO_TARGET_LITERALS` and `QUOT_CLOSE_NO_TARGET_LITERALS`).

### 2.3 Generic selftest

`tests/bridge_cmul_quot_selftest.sh` extracts `CMR_QUOT_STANDALONE` verbatim
and runs 25 kernel checks in `tests/bridge_cmul_quot_selftest_driver.ml` over
abstract variables at 16-bit and 64-bit widths, including zero-hypothesis and
bounded-stamp checks on all lemmas, concrete instantiation of
`CMQ_INT_QUOTIENT_NONNEG`, mask recognition at 32/16/64 widths and refusal of
non-masks, tight mask/join/shift/ushr rows and bounds, and both orientations
of the product-bound derivation. Output:

```text
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=25 failures=0)
```

### 2.4 Concrete-input corroboration

`sim3000.pl` evaluates the p256 quotient estimation over 3,001 concrete
inputs (edge cases plus 2,993 pseudo-random `c` in 64 bits and `x < p`; this
is corroboration only, never a proof). Output (`sim3000.out`):

```text
cases=3001 bad=0 zbad=0 carry18_bad=0 top_bad=0 c29_bad=0
sign_split neg=3 nonneg=2998
bounds min_r_ge_neg_p=1 max_r_lt_p=1
min_r=-18446744073709551615
max_r=115791478002619438150125459555112588855174693373985684705835186751379460634307
```

All 3,001 cases satisfy `-p <= r < p`, zero quotient carry, the sign-dependent
top word (`0` or `2^64 - 1`), and `0 <= z < p` with `z ≡ P (mod p)`.

## 3. Kernel evidence

### 3.1 `x86.bignum_cmul_p256` emission

Command and verbatim output (`emit_p256.out`):

```text
$ target/debug/emit_x86 --task x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT \
    --mode answer --out .bench/t11_139_28/final_p256_v2/cmul_p256_emitted_new.tactic
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=4 last=41
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=45 total=351
wrote .bench/t11_139_28/final_p256_v2/cmul_p256_emitted_new.tactic mode=answer task=x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT entry=0 last=41 neg=false accumulate=[3, 4, 5, 6, 7, 8, 9, 10, 16, 17, 18, 19, 21, 22, 23, 24, 25, 27, 28, 29, 33, 34, 36, 38, 40] bytes=496672
cap.sh: group=3088557 rc=0 sampled_group_peak_rss_kb=65412 max_process_vmhwm_kb=67816 elapsed_s=0.257
```

The emitted tactic is retained at
`research/receipts/t11_139_cmul_quotient_invariant_measurements/cmul_p256_emitted_new.tactic`
(496,672 bytes, SHA-256
`86e2e86b7750214fa0108e3285fd52d8f43943965d691cea4b56397690d3c06b`).

### 3.2 `x86.bignum_cmul_p256` kernel capture

The capture used the T11.139.23/T11.139.17 measurement harness
(`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`)
on the plain emitted tactic (no instrumentation markers). `free -g` before
the run (`free_before_capture_p256.txt`) showed 17 GiB available; a
conservative 4 GiB cap was requested (the outer preflight line recorded
`available_gb=18 ... requested_cap_kb=4194304 ... verdict=allow`). Verbatim
capture tail and cap lines (`capture_p256_outer.out`):

```text
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3091859 rc=0 sampled_group_peak_rss_kb=371712 max_process_vmhwm_kb=371712 elapsed_s=61.266
cap.sh: group=3090399 rc=0 sampled_group_peak_rss_kb=486756 max_process_vmhwm_kb=463408 elapsed_s=74.823
```

`===CLOSED===` reports an empty residual goal list; there is no tactic
exception. The outer cap line is 486,756 KiB sampled peak (74.8 s). No 16 GiB
run was needed and none was performed.

### 3.3 Transfer to `x86.bignum_cmul_p256_alt`

Emission (`emit_alt.out`):

```text
$ target/debug/emit_x86 --task x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT \
    --mode answer --out .bench/t11_139_28/final_alt_v2/cmul_p256_alt_emitted_new.tactic
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=4 last=53
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=45 total=351
wrote .bench/t11_139_28/final_alt_v2/cmul_p256_alt_emitted_new.tactic mode=answer task=x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT entry=0 last=53 neg=false accumulate=[3, 7, 9, 10, 12, 14, 15, 17, 19, 20, 26, 27, 28, 30, 31, 32, 33, 34, 35, 36, 37, 39, 40, 41, 45, 46, 48, 50, 52] bytes=496692
cap.sh: group=3101794 rc=0 sampled_group_peak_rss_kb=62612 max_process_vmhwm_kb=64936 elapsed_s=0.270
```

The emitted tactic is retained at
`research/receipts/t11_139_cmul_quotient_invariant_measurements/cmul_p256_alt_emitted_new.tactic`
(496,692 bytes, SHA-256
`145240ef50c1ed115744782c9556656eceb60f87b342b1980074743c51fccd55`).
The previous engine refused this row with 10 residual quotient atoms and 30
rows (`T11.139.23` receipt). Capture (`capture_alt_outer.out`):

```text
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3103806 rc=0 sampled_group_peak_rss_kb=410496 max_process_vmhwm_kb=410496 elapsed_s=71.689
cap.sh: group=3101944 rc=0 sampled_group_peak_rss_kb=485652 max_process_vmhwm_kb=462212 elapsed_s=85.076
```

The public alternate row therefore closes under the same generic route with
no target-specific code. `free_before_alt_capture.txt` recorded 17 GiB
available; the preflight for the 4 GiB cap allowed the run. As with the prior
development captures, this is a kernel-closed tactic goal, not an admission or
a coverage-ledger change.

## 4. Accepted-row gate and invariants

The accepted-row gate (`gate.sh`, replaying all 283 rows of
`research/axis-a/current-emission.csv` against
`results_frozen_898.tsv`) was run under a 4 GiB cap (`gate_279.out`):

```text
TOTAL=283 RC0=283 EMITTED=283 MATCHES_CURRENT=194 MATCHES_FROZEN=279 DIFFS=89 FAILED=0
FROZEN_ACCEPTED_ROWS=279
cap.sh: group=3113063 rc=0 sampled_group_peak_rss_kb=198092 max_process_vmhwm_kb=187172 elapsed_s=75.470
```

`DIFFS=89` is the pre-existing current-emission versus frozen difference
already analysed in T11.139.23 (`gate_identity_analysis.txt`); the new
`gate_279.tsv` is byte-identical to the T11.139.23 gate table
(`GATE_TSV_IDENTICAL`), and all 279 frozen accepted rows remain identical.
The coverage ledger and coverage summary were not modified: coverage remains
283/898 (ARM 129/463, x86 154/435), 0 official failures, 0 superseded.

## 5. Freeze refreeze, fixtures and ripple (decision 0045)

Freeze v2 binds the loaded construction-source closure, including
`tools/bridge_cmul.ml`; the production bridge edit therefore invalidated the
freeze. The native verifier reported the expected differences before
refreezing:

```text
freeze_sealed_engine: verify FAIL: construction_sources[tools/bridge_cmul.ml].bytes: recorded=100736 current=147322
freeze_sealed_engine: verify FAIL: construction_sources[tools/bridge_cmul.ml].sha256: recorded="083e0babb00be5fe1e9feb7015ec1c3db63989dfb474d69c36db2f5efd07dcca" current="28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17"
freeze_sealed_engine: verify FAIL: construction_source_closure_sha256: recorded="b2e7da411812a4a55f0eaae91f6ceacbfed414841769edf6de3b6bfb07761e54" current="ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8"
freeze_sealed_engine: verify=fail manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json errors=3
```

The native refreeze tool from the committed v2 source
(`target/debug/freeze_sealed_engine`, SHA-256 `2fb3c85c…`; the pre-existing
release freeze binary predates `--verify` and was not used) was run twice to
temporary paths; the two generated files are byte-identical
(`4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`), and
the live document was written natively with `--out research/sealed/frozen.json`
and then verified:

```text
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

Digest and identity changes:

- frozen document: `ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1`
  → `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`;
- `tools/bridge_cmul.ml`: `083e0bab…` (100,736 bytes) → `28d63a88…`
  (147,322 bytes);
- construction-source closure: `b2e7da41…` → `ff05e56c…`;
- release `emit` (`d703b3b4…`) and `emit_x86` (`2a6a5706…`) are unchanged.

The only live ripple was the frozen-digest pin update (no semantic admission
or coverage change):

1. `tests/fixtures/t11_131_7h/xcii703.json`: `frozen_json_sha256` updated to
   `4d3458d8…`.
2. `tests/fixtures/t11_131_7h/cli_refusals.json`: the three expected refusal
   stderr strings now name the new actual digest `4d3458d8…` against the same
   canned wrong digests.
3. Four admitted construction records: only the evidence entry
   `research/sealed/frozen.json` digest changed. Native
   `evidence_dimensions --check-construction-record` reports `admitted 1` for
   each of the four (`construction_record_checks.out`).
4. `research/receipts/t11_118_18-entrypoint-rehearsal.json`: the two
   `frozen_sha256` fields updated after native
   `reserve_entrypoint_reachability rehearse` reruns for both private
   development witnesses (`rehearsal_native_p384.json`,
   `rehearsal_native_p521.json`; stdout/stderr/object/query hashes unchanged).
   Native `reserve_entrypoint_reachability audit` exits 0 and reports one
   eligible private witness, no protected-target probe and no spend
   (`rehearsal_audit.json`).

Native checks after the ripple:

```text
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
construction_records 11 invalid 0
independently_constructed: yes=0 no=55 unknown=228
currently_reproducible: yes=0 no=46 unknown=237
```

The fixture-root freeze document
`tests/fixtures/t11_131_6b/freeze_sealed_engine/expected_frozen.json` is
unchanged because that fixture root has its own stub construction sources.

## 6. Tests and tooling

### 6.1 Kernel selftests (final sources)

```text
cert_selftest_final.out:
cap.sh: preflight memory available_gb=14 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=68 failures=0)
cap.sh: group=3175783 rc=0 sampled_group_peak_rss_kb=254852 max_process_vmhwm_kb=221516 elapsed_s=63.328

quot_selftest_final.out:
cap.sh: preflight memory available_gb=14 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=25 failures=0)
cap.sh: group=3168348 rc=0 sampled_group_peak_rss_kb=264396 max_process_vmhwm_kb=226956 elapsed_s=63.527

fwd_cert_selftest.out:
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=445 failures=0)
```

The forward-Montgomery selftest ran against the unchanged
`tools/bridge_fwd_mont.ml` source (`57bbddf2…`), before the refreeze; its
source is not part of this change.

### 6.2 Freeze and ripple suites

Because the host had about 14-16 GiB available (the editor process held about
42 GiB) and cargo compilation of the crate cap-fired (section 6.3), these
tests were executed from the already-built HEAD test binaries of the unchanged
library modules, which read the live files and invoke the current native
binaries. All passed (`freeze_ripple_tests.out`):

```text
xcii228_sealed_freeze: test result: ok. 5 passed; 0 failed; ...
t11_139_25_freeze_completeness: test result: ok. 9 passed; 0 failed; ...
t11_118_18_entrypoint_reachability: test result: ok. 4 passed; 0 failed; ...
evidence_lifecycle: test result: ok. 26 passed; 0 failed; ...
t11_131_7h ... xcii703_reemit_and_sweep_helpers_match_python_fixtures: 1 passed; 0 failed
t11_131_7h ... widened_cli_refusals_match_python: 1 passed; 0 failed
t11_131_2b ... cli_modes_match_recorded_python_outputs: 1 passed; 0 failed
t11_131_6b ... freeze_sealed_engine_parity_and_missing_engine_refusal: 1 passed; 0 failed
```

### 6.3 Instrumentation anchor and honest cargo cap fires

`src/tools/tomont_memory_diagnosis.rs` is the measurement-only memory
instrumenter; its `cmul_close_branch_d_form` anchor was updated to the new
production close block and its unit-test fixture path now points to
`research/receipts/t11_139_cmul_quotient_invariant_measurements/cmul_p256_emitted_new.tactic`.
The full Rust rebuild of the library/test crate was attempted under the
mandatory cap and did not fit the host's available memory:

```text
free_before_cargo_libtest5g.txt: 15 GiB available
CARGO_INCREMENTAL=0 tools/cap_cargo.sh --timeout 1200 5G -- cargo test --offline --lib \
  cmul_mem_stage_instrumentation_anchors_and_markers -- --test-threads=1
memory allocation of 520224 bytes failed ... error: could not compile `tekmerion` (lib test)
cap.sh: group=3152854 rc=101 sampled_group_peak_rss_kb=4238788 max_process_vmhwm_kb=4230460 elapsed_s=90.612
```

This is recorded as a **capped** result (5 GiB RLIMIT_AS; peak 4,238,788 KiB;
no retry without cap). A subsequent attempt that lowered the test profile to
`opt-level=0` was refused by the preflight before running because available
memory had fallen to 14 GiB (`available=14G < 3x requested cap 5G`), and no
run occurred. Earlier scratch attempts in the compacted session
(3 GiB/4 GiB/6 GiB caps) likewise cap-fired; their outputs are in the
starting-context handoff and no uncapped run was attempted.

As an independent corroboration of the anchor update (not a substitute for the
Rust unit test), `anchor_check.pl` parses all 38 anchor pairs from
`cmul_mem_stage_patches()` and the seven final-tactic anchors and checks each
occurs exactly once in the new emitted tactic:

```text
anchors_patch_pairs=38 checks_ok=45 checks_bad=0
```

The orchestrator should rebuild and run the unit test on a host with enough
available memory.

### 6.4 Lints, index and blob sizes

Final lint/index results (`lints_and_index.out`):

```text
todo_index: wrote research/todo-index.json (2169625 B) and research/todo-index.md (1301969 B); total=3679 open=2072 done=1607 active=117 open_backlog=1955 archive=1607
todo_index: OK
todo_lint: OK TODO.md=99526 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

`TODO.md` is 99,526 bytes (below the 100,000-byte limit). Blob-size check
(`blob_sizes.txt`): the largest new measurement file is the emitted alternate
tactic at 496,692 bytes and the largest changed tracked file is
`research/todo-index.json` at 2,169,625 bytes; every changed and new file is
below the 8,388,608-byte limit.

## 7. Resources, caps and disclosures

- `free -g` snapshots before each heavy run are in `free_before_*.txt`;
  captures, selftests, gate, refreeze and rehearsal ran through `tools/cap.sh`
  or `tools/cap_cargo.sh` with one heavy run at a time.
- Caps used: 4 GiB for both kernel captures and the accepted-row gate
  (preflight allowed; peaks 371,712 KiB, 410,496 KiB and 198,092 KiB), 4 GiB
  for the certificate selftest (peak 254,852 KiB), 2 GiB for the new
  quotient selftest (peak 264,396 KiB), 2 GiB for freeze/refreeze/rehearsal
  and freeze-test runs. The 16 GiB cap was not reached or needed; no 16 GiB
  run was performed.
- The 5 GiB cargo attempt cap-fired; it is recorded as a capped result above.
- **Python disclosure:** in the compacted session before this continuation, an
  accidental `python3 -V` version probe occurred, and two accidental no-op
  heredoc probes `python3 - <<'EOF'` printing `placeholder` and `no` occurred;
  none produced a result used by this task, no `.py` file was edited, and no
  Python was used for any script, edit, build, test, measurement or
  verification. A `grep` over test files surfaced a binary `.pyc` path in its
  output; it was not executed. All analysis in this continuation used Rust
  native tools/binaries, HOL Light/OCaml, bash and Perl scripts
  (`sim3000.pl`, `modspan*.pl`, `anchor_check.pl`), never Python.
- Scratch `.bench/t11_139_28` and `.bench/t11_139_cmul_fix` were deleted after
  copying the selected measurements; temporary `/tmp/t11_139_28_fresh*.json`
  and audit CSV files were deleted.
- No protected/sealed target, query, answer, proof tree, admission policy or
  coverage ledger was touched. No official evaluator was run.

## 8. Files changed

- `tools/bridge_cmul.ml` — generic `CMR_QUOT_STANDALONE` block, word-operation
  linearisation, product bounds, quotient-error close helpers and wiring into
  `cmr_close_branch_tac`.
- `tests/bridge_cmul_quot_selftest.sh`,
  `tests/bridge_cmul_quot_selftest_driver.ml` — new generic kernel selftest.
- `tests/bridge_cmul_cert_shim.ml` — added minimal `bridge_word_width` and
  `bridge_finty` copies required by the quotient block (with the existing
  copied support definitions).
- `src/tools/tomont_memory_diagnosis.rs` — updated instrumentation anchor for
  the new close block and saved-tactic fixture path for its unit test.
- `research/sealed/frozen.json` — native refreeze (digest ripple only).
- `tests/fixtures/t11_131_7h/xcii703.json`,
  `tests/fixtures/t11_131_7h/cli_refusals.json` — frozen-digest pins.
- Four admitted construction records under
  `research/axis-a/construction-records/` — only the
  `research/sealed/frozen.json` evidence digest.
- `research/receipts/t11_118_18-entrypoint-rehearsal.json` — two
  `frozen_sha256` pins after native rehearsal reruns.
- `research/decisions/0045-quotient-error-certificates-and-refreeze.md`,
  `research/receipts/t11_139_cmul_quotient_invariant.md`,
  `research/receipts/t11_139_cmul_quotient_invariant_measurements/`.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.*` (updated for
  this work; no semantic ledger changes).

## 9. Honest limits and next lead

- The CMUL closings are kernel-closed tactic goals for public development
  objects, not new sealed verdicts, admissions or coverage rows; no coverage
  claim is made.
- The Rust unit test for the updated instrumentation anchor could not be
  rebuilt on this host because of the memory cap; the base-rule anchor check
  and all unchanged ripple test binaries passed. Next lead for the
  orchestrator: on a host with at least 7-8 GiB available for rustc (the
  5 GiB cap peaked at 4.24 GiB before failing), rerun
  `cargo test --offline --lib cmul_mem_stage_instrumentation_anchors_and_markers`
  and the full freeze/ripple test suite after this commit.
- Refreeze is deterministic and verified; the only open review question is
  the orchestrator's acceptance of the content-preserving digest ripple in the
  four construction records and the private-witness rehearsal receipt, which
  decision 0045 records explicitly.
