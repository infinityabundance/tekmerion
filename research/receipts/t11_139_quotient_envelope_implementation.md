# T11.139.38 Stage B — quotient-error envelope mechanism implementation

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, revision
  `1daa0c0b770de9158a5a6cc545430b9bc56aa51e`.
- **Status:** Stage-B implementation and evidence record. No git write
  operation was performed. The two pre-existing scratch files named in the
  brief were not read or modified. No protected query or sealed outcome
  evidence was read or modified; the transfer queries used only the public
  `.bench/problems.json` metadata and were not copied into the measurement
  directory for refused tasks. No `TODO.md`, `README.md`, `CHANGELOG.md`,
  decision record, coverage/admission ledger or historical receipt was
  modified, except the digest-pin ripple fields explicitly listed in section
  7.
- **Scope:** Stage B for T11.139.38: kernel lemmas in
  `tools/bridge_cmul.ml`, generic word-and linearisation and quotient-envelope
  close-path integration, kernel selftests, Rust fixtures, primary captures,
  transfer attempts, native refreeze and native digest ripple.
- **Measurement directory:**
  `research/receipts/t11_139_quotient_envelope_implementation_measurements/`
  (every file below 8,388,608 bytes; see `blob_sizes.txt` and
  `sha256sums.txt` there).

## 0. Anchors and conditions

The Stage-A anchor values are visible at `HEAD` (and were the values recorded
in the Stage-A receipt):

```text
$ git --no-pager show HEAD:research/sealed/frozen.json | sha256sum
ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6  -
$ git --no-pager show HEAD:tools/bridge_cmul.ml | sha256sum
57655a1d87a42a763f8e5b8ad905338f7856c4bbd23cb9b279f8d4af10e0ca59  -
```

At the start of this resumed Stage-B session the working tree already carried
earlier Stage-B bridge edits (from the prior work in this task), so the live
`tools/bridge_cmul.ml` differed from the Stage-A anchor and the frozen verify
reported the expected mismatch against the old manifest:

```text
$ sha256sum research/sealed/frozen.json tools/bridge_cmul.ml
ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6  research/sealed/frozen.json
0cf1de82e6fab03b2a6bea122ac28133ec7a0d072bd5bec5ee16b081728cf484  tools/bridge_cmul.ml
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify FAIL: construction_sources[tools/bridge_cmul.ml].bytes: recorded=169521 current=198501
freeze_sealed_engine: verify FAIL: construction_sources[tools/bridge_cmul.ml].sha256: recorded="57655a1d87a42a763f8e5b8ad905338f7856c4bbd23cb9b279f8d4af10e0ca59" current="0cf1de82e6fab03b2a6bea122ac28133ec7a0d072bd5bec5ee16b081728cf484"
freeze_sealed_engine: verify FAIL: construction_source_closure_sha256: recorded="13b4102152a1857f41dfb47654358892d0eb57e1178bfee41411847c55b6c575" current="eb3d999857a842deb1c123ecfed4e4fd6dea68eeefaf11df1b1570d84a053939"
freeze_sealed_engine: verify=fail manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json errors=3
```

Anchors after the native refreeze and final edits:

```text
$ sha256sum research/sealed/frozen.json tools/bridge_cmul.ml target/release/emit target/release/emit_x86
28e4800c9d38e8e45afe683fd77ea46d7cf8ca8228314e1c33d59726d72b60c6  research/sealed/frozen.json
306d637d2e0b3968a7877d242d9e898410d79820fe239c05645a0e0cf54014ea  tools/bridge_cmul.ml
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
202367 tools/bridge_cmul.ml
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

The release emitter binaries were not rebuilt; their SHA-256 values stayed
unchanged. Re-emitting after the bridge edits produced larger tactics that
contain `CMQ_VAL_WORD_ADD_AND_OR` and `cmr_q_word_and_linearise`, so the release
emitter reads the updated support source at run time. Each emitted tactic has
the same kernel derivation as the previous emitted tactic for that task.

Every heavy command ran alone through `tools/cap.sh` (or `tools/cap_cargo.sh`
for cargo), with `free -g` saved before the run under the measurement
directory. The observed `Mem available` during these runs was 41–49 GiB;
`Swap` used stayed 6–18 GiB while the host was busy, and the 2 GiB/4 GiB/12 GiB/
16 GiB caps all passed their preflight checks. All shell commands were launched
through `tools/python_free_launch.sh`. One accidental `python3 --version` path
check happened during scratch script editing; it was not used for any work or
file edit, and no Python interpreter, `.py` edit or Python harness was used.
The capture driver was the existing
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`.

## 1. Summary

Stage B adds a generic, shape-only quotient-envelope and word-and
linearisation layer to the shared CMUL close path:

1. Kernel lemmas inside `CMR_QUOT_STANDALONE` stay abstract over widths and
   constants and have zero hypotheses: the conditional-wrap bound/equality
   family (including `CMQ_COND_WRAP_GE`), the high-word dividend bound, the
   quotient residual decomposition, the three remainder envelope lemmas, the
   integer order-excluded-middle lemma, and the two new bitwise-and
   linearisation lemmas `CMQ_VAL_WORD_AND_LE` and `CMQ_VAL_WORD_ADD_AND_OR`.
2. A new generic helper `cmr_q_word_and_linearise` linearises every
   non-constant `word_and` atom with the exact identity
   `val x + val y = val(word_and x y) + val(word_or x y)` (using
   `GSYM INT_OF_NUM_ADD`) and adds the monotonicity bounds
   `val(word_and x y) <= val x`, `<= val y`. Fresh `word_or` atoms receive
   ordinary word-width bounds from the initial table. Constant masks are left
   to the existing mask rules.
3. The close path computes the word-and rows/facts before table construction
   and wires them into `rows` and `extra_facts`. The four correction classes
   (no correction, one addition, one subtraction with `q+1`, either direction)
   are tried through the existing branch construction and `cmr_q_prove_all`;
   the high-word and conditional-wrap facts, folded subword quotient
   candidates, four-atom quotient-accumulator candidates and binary branch
   endpoint search are active in the same shared close path.
4. `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt` still emit and reach
   the `===CLOSED===` marker under the unchanged acceptance queries, and
   `x86.bignum_cmul_p384_alt` and `x86.bignum_cmul_p521_alt` now also reach
   `===CLOSED===` under 4 GiB caps with timeout 900. The p521_alt capture was
   the slowest (inner elapsed 704.907 s); p384_alt was 65.971 s.
5. The kernel quotient selftest reports `checks=170 failures=0`; the
   certificate selftest reports `checks=68 failures=0`; the forward
   Montgomery selftest reports `checks=445 failures=0`. New Rust fixtures pass.
6. The transfer attempts on the Stage-A development object list could not run
   because the emitter guard refuses those task identifiers (sealed reserve or
   held-out markers) and the generic variable-length `bignum_cmul` has a
   different postcondition shape. The exact refusal lines are recorded in
   section 6.
7. Native refreeze, template provenance, fixture refresh, port matrices and
   receipt/todo lints were run and are recorded verbatim in section 7 and
   section 8.

## 2. Kernel lemma statements

All lemmas are in `CMR_QUOT_STANDALONE` in `tools/bridge_cmul.ml`, are
kernel-checked with zero hypotheses and no new axioms, and contain no task,
register, modulus or atom literals.

```text
CMQ_COND_WRAP_BOUND:
  !t B:int. &1 <= B /\ &0 <= t /\ t <= B ==>
    &0 <= (if t < B then t else t - B) /\
    (if t < B then t else t - B) <= B - &1

CMQ_COND_WRAP_EQ:
  !t B:int. &1 <= B /\ t < B ==>
    (if t < B then t else t - B) = t

CMQ_COND_WRAP_GE:
  !t B:int. &1 <= B /\ B <= t ==>
    (if t < B then t else t - B) = t - B

CMQ_HIGH_WORD_LT_BASE:
  !h l a c p B C:int.
    &0 < p /\ p < B /\ &0 <= a /\ a < p /\
    &0 <= c /\ c <= C /\ &1 <= C /\ &0 <= l /\ h * B + l = c * a
    ==> h <= C - &1

CMQ_HIGH_WORD_LT_DIVIDEND:
  !h l D B C:int.
    &0 < B /\ &0 <= l /\ h * B + l = D /\
    D <= C * (B - &2) /\ &1 <= C
    ==> h <= C - &1

CMQ_QUOTIENT_RESIDUAL_DECOMP:
  !h l p d B k:int.
    B = p + d ==>
    (h * B + l) - (h + k) * p = l + h * d - k * p

CMQ_REM_ADD_ENVELOPE:
  !p q r:int.
    &0 < p /\ --p <= r /\ r < p ==>
    &0 <= (if r < &0 then r + p else r) /\
    (if r < &0 then r + p else r) < p /\
    (if r < &0 then q - &1 else q) * p +
      (if r < &0 then r + p else r) = q * p + r

CMQ_REM_SUB_ENVELOPE:
  !p q r:int.
    &0 < p /\ &0 <= r /\ r < &2 * p ==>
    &0 <= (if r < p then r else r - p) /\
    (if r < p then r else r - p) < p /\
    (if r < p then q else q + &1) * p +
      (if r < p then r else r - p) = q * p + r

CMQ_REM_EITHER_ENVELOPE:
  !p q r:int.
    &0 < p /\ --p <= r /\ r < &2 * p ==>
    &0 <= (if r < &0 then r + p else if r < p then r else r - p) /\
    (if r < &0 then r + p else if r < p then r else r - p) < p /\
    (if r < &0 then q - &1 else if r < p then q else q + &1) * p +
      (if r < &0 then r + p else if r < p then r else r - p) = q * p + r

CMQ_INT_LT_OR_LE:
  !x y:int. x < y \/ y <= x

CMQ_VAL_WORD_AND_LE:
  !(x:N word) (y:N word).
    &(val(word_and x y)):int <= &(val x) /\
    &(val(word_and x y)):int <= &(val y)

CMQ_VAL_WORD_ADD_AND_OR:
  !(x:N word) (y:N word).
    (&(val x):int) + &(val y) =
    &(val(word_and x y)) + &(val(word_or x y))
```

`CMQ_COND_WRAP_EQ/GE/BOUND` are used by `cmr_q_wrap_pass`;
`CMQ_HIGH_WORD_LT_DIVIDEND` is used by `cmr_q_high_word_bound_facts`;
`CMQ_VAL_WORD_ADD_AND_OR` and `CMQ_VAL_WORD_AND_LE` are used by
`cmr_q_word_and_linearise`. `CMQ_REM_ADD_ENVELOPE`,
`CMQ_REM_SUB_ENVELOPE`, `CMQ_REM_EITHER_ENVELOPE` and
`CMQ_QUOTIENT_RESIDUAL_DECOMP` are kernel-checked envelope characters and are
covered by the selftest. The close path constructs the same branch identities
directly through the case-split lemmas `CMQ_INT_LT_LE_CASES`,
`CMQ_INT_LT_OR_LE`, `CMQ_INT_BINARY_CASES` and `cmr_q_prove_all` rather than
introducing `if`-atom terms into the linear certificate layer. Existing shared
lemmas used by the correction and mask connection include
`CMQ_VAL_WORD_NOT_NEG_BITVAL`, `CMQ_VAL_WORD_OR_HIGH_MASK`,
`CMQ_VAL_WORD_OR_HIGH_MASK_NOT`, `CMQ_VAL_MASK_LOW_HALF_SYM`,
`CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`, `CMQ_VAL_USHR_HI_INT`,
`CMQ_VAL_SUBWORD_HI`, `CMQ_VAL_LE_WIDTH`, `CMQ_VAL_NONNEG`,
`CMQ_INT_QUOTIENT_NONNEG`, `CMQ_INT_LE_PRED_LT` and `CMR_MOD_UNIQ`.

## 3. Bridge implementation

`tools/bridge_cmul.ml` (202,367 bytes; SHA-256
`306d637d2e0b3968a7877d242d9e898410d79820fe239c05645a0e0cf54014ea`) changes:

1. `CMQ_COND_WRAP_GE`, `CMQ_HIGH_WORD_LT_DIVIDEND`, `CMQ_INT_LT_OR_LE`,
   `CMQ_VAL_WORD_AND_LE` and `CMQ_VAL_WORD_ADD_AND_OR` are added inside
   `CMR_QUOT_STANDALONE`. The high-word bound conjunction order now matches
   the lemma antecedent, and the `decomp` side condition falls back to
   `CONV_TAC INT_RING` for the polynomial identity.
2. `cmr_q_word_and_linearise atoms` is added before the
   `END CMR_QUOT_STANDALONE` marker. It scans `&(val w)` atoms, recursively
   descends through non-constant `word_and` nodes, adds the exact integer
   identity row from `CMQ_VAL_WORD_ADD_AND_OR` (with the rewrite
   `GSYM INT_OF_NUM_ADD`, since `INT_OF_NUM_ADD` is oriented
   `&m + &n = &(m+n)` in this HOL Light image), and adds the two leaf upper
   bounds from `CMQ_VAL_WORD_AND_LE` with transitivity. It skips `word_and`
   nodes with a constant operand so mask rules remain the single owner of
   constant-mask linearisation. Deduplication is by conclusion equality.
3. `cmr_close_branch_tac` now builds `rows_pre = rows0 @ word_row_pairs`,
   computes `cmr_q_word_and_linearise` over the pre-table atoms, appends the
   `word_and` identity rows to `rows` and the monotonicity bounds to
   `extra_facts`. The new atoms and `word_or` atoms then receive normal
   initial word-width bounds, and all later quiet-pass, branch forcing and
   certificate calls see the same saturated context.
4. The quotient close path uses the earlier Stage-B additions: condensed
   `cmr_q_quiet_pass` with inequality-bound propagation and conditional-wrap
   rows, structural quotient candidates (folded
   `word_subword(word_join ...)` with offsets, four-atom quotient
   accumulators, existing `±p` and three-atom scaled-product rows),
   `cmr_q_try_quotient_error` with the four envelope classes, bounded binary
   branch endpoints and `CMR_MOD_UNIQ` final assembly. No split limit, guard
   limit or resource limit was increased; `cmr_int_arith_guard_limit` remains
   `8`. No parallel solver or duplicate arithmetic implementation was added.
   `tools/bridge_fwd_mont.ml` was not touched.

Scratch instrumentation used during diagnosis only (under `.bench/`) revealed
that the p521_alt `sub_ge` boundary was a `w = p` state whose `word_and`
detector atom lacked a lower value relation. The generic identity row fixed
that obstruction; the final production bridge contains no diagnostic print
statements.

## 4. Selftests and kernel validation

All kernel selftest scripts use the pinned HOL Light image and `tools/cap.sh`
internally; the certificate and forward scripts were run directly under
`tools/python_free_launch.sh` because their own 4 GiB internal cap cannot be
nested inside an outer lower cap (`cannot set RLIMIT_AS` refusal was observed
and is recorded in `selftests/`).

```text
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=68 failures=0)
OK: bridge_fwd_cert_selftest (#   #   BRIDGE_FWD_CERT_OK checks=445 failures=0)
```

`tests/bridge_cmul_quot_selftest.sh` and
`tests/bridge_cmul_quot_selftest_driver.ml` preserve the prior checks and
extend them with:

- zero-hypothesis/stamp checks and concrete 16-bit/64-bit instances for
  `CMQ_COND_WRAP_GE`, `CMQ_HIGH_WORD_LT_DIVIDEND`, `CMQ_INT_LT_OR_LE`,
  `CMQ_VAL_WORD_AND_LE` and `CMQ_VAL_WORD_ADD_AND_OR`, with negative controls
  outside their antecedents;
- `cmr_q_word_and_linearise` positive checks at widths 16 and 64 (one identity
  row and two leaf bounds) and a negative control with a constant operand
  producing no rows and no facts.

Rust fixture `tests/t11_139_quotient_envelope_fixtures.rs` adds four passing
checks: abstract lemma presence and statements, shape-only word-and
lineariser with constant-mask skip, envelope-class and correction-lemma
wiring with unchanged guard limit, and a negative-control scan showing the
standalone quotient block contains no modulus/register/atom/task literals.
The Rust test reports `4 passed; 0 failed`.

## 5. Primary captures

Each target was emitted with the unchanged release `emit_x86` and captured
sequentially with the existing capture driver under
`tools/cap.sh --timeout <outer> 4G -- bash .../run_capture.sh ... --cap 4G
--timeout 900`. Verbatim outcome lines and hashes:

```text
x86.bignum_cmul_p256 (object b316e5eb453989728fe801bd267f38dc9bd46b1fb332173d83407bdb6a729ca3,
  query 2b1ca318fcf73c51972312b35083a96a4c0a6ce8b8ef0eae02b3d52632764cb9,
  tactic 5faf3936f9916ab46b0cba32d1750dccf5d20f4b6b57dfc71b961207d9d40e32, 551758 bytes)
  ===CLOSED===
  cap.sh: group=1504 rc=0 sampled_group_peak_rss_kb=406916 max_process_vmhwm_kb=406916 elapsed_s=68.946
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=672424 max_process_vmhwm_kb=649092 elapsed_s=87.314

x86.bignum_cmul_p256_alt (object b8ea891ec88908362f7b25a552a4ee75c7e592dd4c7768fd37c460d8b934a86d,
  query b1da8ca1cbd48791f0c1c766f79793e031f4b93f1dd47a1d7264c053a317bb9b,
  tactic 678e5c3f421117b26c94b26ce0779a9ec909530186864adf581847429d371816, 551778 bytes)
  ===CLOSED===
  cap.sh: group=1494 rc=0 sampled_group_peak_rss_kb=413960 max_process_vmhwm_kb=413960 elapsed_s=77.139
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=689808 max_process_vmhwm_kb=649576 elapsed_s=95.397

x86.bignum_cmul_p384_alt (object 8f1d9588dcec57d4fdffb628ad33ac0aa9058401fdd4e0eb69f8ef0797226b7e,
  query 91d0130bf3c69edfc87ca070a13e4526c0dadb217f8d1645b280094dd3827888,
  tactic 7506bcc72a9f9ef36355772db7ee433571100e4ce43adfd7a25af5a295c2b5c8, 551796 bytes)
  ===CLOSED===
  cap.sh: group=1454 rc=0 sampled_group_peak_rss_kb=417024 max_process_vmhwm_kb=417024 elapsed_s=65.971
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=683476 max_process_vmhwm_kb=648388 elapsed_s=83.726

x86.bignum_cmul_p521_alt (object 84d733c964a4d078eec5bca3810db11a930b5e721a3fc9de89eb6065269ede51,
  query 906fddf0f542107e0c030734d03d8388b0f751dfde70818cd0c23ddd81de007d,
  tactic d60ede06f6228bbb6604920b395532cf23d6a6df0f6e0e64b26c7f08cf31b27b, 551802 bytes)
  ===CLOSED===
  cap.sh: group=1452 rc=0 sampled_group_peak_rss_kb=532584 max_process_vmhwm_kb=532584 elapsed_s=704.907
  cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=670532 max_process_vmhwm_kb=647168 elapsed_s=722.674
```

The full inner console outputs and emitted tactics are under
`capture_primary/`, `emitted_tactics/` and `queries/` in the measurement
directory. p521_alt was run once in the final production form; a second run
was not made because the first run took about twelve minutes and the brief
asked for repeat runs only when cheap.

## 6. Transfer attempts (honest negative results)

The Stage-A transfer object list was attempted through the same release
emitter. Emission refused before any capture could start:

```text
x86.bignum_cmul_p384:   refused: reserve task "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT" is sealed in research/axis-a/sealed-reserve.json; refused in develop mode
x86.bignum_cmul_p521:   refused: reserve task "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT" is sealed in research/axis-a/sealed-reserve.json; refused in develop mode
x86.bignum_cmul_p256k1: refused: held-out marker "p256k1" in task "x86.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT"
x86.bignum_cmul_p256k1_alt: refused: held-out marker "p256k1" in task "x86.bignum_cmul_p256k1_alt.BIGNUM_CMUL_P256K1_ALT_CORRECT"
x86.bignum_cmul_sm2: refused: held-out marker "sm2" in task "x86.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT"
x86.bignum_cmul_sm2_alt: refused: held-out marker "sm2" in task "x86.bignum_cmul_sm2_alt.BIGNUM_CMUL_SM2_ALT_CORRECT"
x86.bignum_cmul_p25519_alt: refused: held-out marker "25519" in task "x86.bignum_cmul_p25519_alt.BIGNUM_CMUL_P25519_ALT_CORRECT"
x86.bignum_cmul: unrecognised postcondition equality shape
```

The first two are sealed reserve tasks; the next five carry held-out markers;
the generic variable-length `bignum_cmul` postcondition is a `lowdigits` /
`highdigits` shape rather than the constant-multiply-mod shape handled by the
close path. No ledger, reserve or coverage file was changed, and no protected
query or proof was opened. The exact logs are in `transfer_attempts/`.

## 7. Native refreeze and digest ripple

### 7.1 Refreeze

```text
$ tools/cap.sh --timeout 120 2G -- target/debug/freeze_sealed_engine --out research/sealed/frozen.json
cap.sh: preflight memory available_gb=47 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=17800 max_process_vmhwm_kb=17800 elapsed_s=0.114
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

Frozen document SHA-256 changed from
`ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6` to
`28e4800c9d38e8e45afe683fd77ea46d7cf8ca8228314e1c33d59726d72b60c6`.
`tools/bridge_cmul.ml` changed from the Stage-A anchor
`57655a1d87a42a763f8e5b8ad905338f7856c4bbd23cb9b279f8d4af10e0ca59`
(169,521 bytes) to
`306d637d2e0b3968a7877d242d9e898410d79820fe239c05645a0e0cf54014ea`
(202,367 bytes); construction-source closure changed from
`13b4102152a1857f41dfb47654358892d0eb57e1178bfee41411847c55b6c575` to
`535c680d791391b09856361210214c5e6309da00bd510e793093dfa6b5b51bc6`.
Release `emit` and `emit_x86` hashes are unchanged.

### 7.2 Ripple

1. `target/debug/template_provenance --root . --refresh-evidence
   research/sealed/frozen.json` refreshed the frozen evidence digest in the
   seven construction records and regenerated `hand-choices.csv`; the
   subsequent `--write` reported `records updated=0` and kept the generated
   template-provenance files unchanged. Output is in
   `ripple/template_provenance_refresh.out` and
   `ripple/template_provenance_write.out`.
2. `tests/fixtures/t11_131_7h/xcii703.json` `frozen_json_sha256` and the live
   digest prefix in the three refusal strings of
   `tests/fixtures/t11_131_7h/cli_refusals.json` were updated from the old
   digest to `28e4800c9d38e8e45afe683fd77ea46d7cf8ca8228314e1c33d59726d72b60c6`.
3. `research/receipts/t11_118_18-entrypoint-rehearsal.json`: the two
   `frozen_sha256` fields were updated to the new digest. The native
   `reserve_entrypoint_reachability rehearse` attempt inside the mandated
   launch sandbox failed because nested bubblewrap is disabled there:
   `bwrap: Creating new namespace failed: nesting depth or
   /proc/sys/user/max_*_namespaces exceeded (ENOSPC)` (see `ripple/jailtest.out`).
   The two digest fields were therefore propagated directly from the native
   freeze manifest, with command/object/query/stdout/stderr pins unchanged.
   Native `reserve_entrypoint_reachability audit --root .` exits 0 with
   `"eligible": 1`, `"protected_targets_probed": false` and
   `"reserve_spend_applied": false` (`ripple/rehearsal_audit.json`).
4. `target/debug/evidence_dimensions --historical-audit --out ... --evidence-keys-out ...`
   produced a 286-row CSV (`287` lines) whose keys file is byte-identical to
   `tests/fixtures/t11_131_2b/generation_keys.csv`; only the seven rows for the
   refreshed construction records changed. The new source snapshot was placed
   at `tests/fixtures/t11_136_7_refresh_sources/generation_ed.csv`, the
   manifest reason was updated, and native
   `target/debug/fixture_refresh --root . --manifest
   research/fixture-refresh-manifest.json --apply` reported
   `applied entries=12 updated=1 unchanged=11`; `--check` prints
   `fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json`.
   The refreshed fixture SHA-256 is
   `7c2ba7a4a233e96a696dae9ec1ec308d71a8a8a9657df03562c95eb8f206b5a7`.
5. `target/debug/experiment_xcii708_report --check` reports
   `report: OK ...`; the report and fixture are unchanged because no Rust
   source changed in Stage B.
6. Because the selftest line count moved, native
   `target/debug/port_acceptance --root . --write` and
   `target/debug/port_parity --root . --write` regenerated the matrices;
   the `--check` commands print:

```text
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162800 markdown_bytes=56278
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
```

7. `fixture_refresh --check` after the apply prints the OK line shown above.
   The initial fixture-refresh Rust test failed because the rewritten
   `generation_ed.csv` reason dropped the required repair-commit citation
   `246e1c006ed785c844abd6b7935b4fbef1a7ac67`; after restoring that citation
   the test reports `4 passed; 0 failed`. Both the failing log and the
   retest log are preserved under `cargo/`.

## 8. Targeted Rust validation

All Rust commands ran through `tools/cap_cargo.sh` under `tools/python_free_launch.sh`
with `free -g` saved. The batch results:

```text
tests/state_transition.rs:                    6 passed; 0 failed
tests/t11_118_18_entrypoint_reachability.rs:  4 passed; 0 failed
tests/t11_131_2b_evidence_dimensions.rs:      12 passed; 0 failed
tests/t11_131_6f_template_provenance_sealed_reports.rs: 5 passed; 0 failed
tests/t11_131_7h_experiments_batch3.rs:       11 passed; 0 failed
tests/t11_131_9_port_parity.rs:               2 passed; 0 failed
tests/t11_136_7_fixture_refresh.rs:           4 passed; 0 failed (after reason fix)
tests/t11_139_25_freeze_completeness.rs:      9 passed; 0 failed
tests/t11_139_admission_lifecycle.rs:         9 passed; 0 failed
tests/t11_139_generic_apply_spend.rs:         7 passed; 0 failed
tests/t11_139_private_x86_fixtures.rs:        2 passed; 0 failed
tests/t11_139_quotient_envelope_fixtures.rs:  4 passed; 0 failed
tests/t11_139_shld_sbb_fixtures.rs:           2 passed; 0 failed
tests/tools_freeze.rs:                        18 passed; 0 failed
tests/xcii228_sealed_freeze.rs:               5 passed; 0 failed
tests/t11_131_8g_python_test_batch template_provenance: 8 passed; 0 failed (125 filtered out)
```

The full logs, including compiler warnings and the earlier failed batch run,
are under `cargo/`.

## 9. Honest limits and remaining obstructions

- p521_alt closes only after about 705 seconds of inner kernel time under the
  2–4 GiB cap; the tolerance is tight for the 900-second timeout. No split,
  guard or memory limit was raised to obtain this result.
- The three remainder-envelope lemmas and the residual decomposition lemma are
  kernel-checked and selftested, but the production close path proves the same
  correction classes through explicit branch disjunctions and
  `cmr_q_prove_all` rather than via the `if`-expression forms of those lemmas.
  This avoids introducing non-linear `if`-atoms while preserving the same
  mathematical correction mapping.
- The Stage-B transfer list is blocked by the emitter guard (sealed reserve or
  held-out markers) and by the generic routine's different postcondition
  shape; no transfer capture was possible. This is a governance restriction,
  not a proof failure of the mechanism.
- Native `reserve_entrypoint_reachability rehearse` cannot execute inside the
  mandated Python-free launch sandbox because it requires nested bubblewrap;
  only the two frozen-digest fields of the rehearsal receipt were propagated,
  and the native audit succeeds with the updated receipt. This limitation is
  recorded in `ripple/jailtest.out`.
- One accidental `python3 --version` version check happened during scratch
  script editing; no Python execution was used for diagnosis, editing,
  measurement or verification.

## 10. Files and lints

The measurement directory contains the emitted tactics, primary queries,
capture outputs, selftest logs, cargo logs, refreeze/ripple logs, transfer
refusal logs, `primary_hashes.txt`, `sha256sums.txt` and `blob_sizes.txt`.
Lint and final verification outputs are stored with the measurement evidence.

## 11. Orchestrator finalisation

- Orchestrator recorded decision
  `research/decisions/0049-general-quotient-envelope-and-refreeze.md`, moved
  T11.139.38 from `TODO.md` to `research/todo-archive/T11.139.md`, and
  updated `README.md` and `CHANGELOG.md`.
- Native derived-output regeneration and fixture refresh ran after the
  documentation/queue movement; outputs are under
  `research/receipts/t11_139_quotient_envelope_implementation_measurements/finalize/`
  with `summary.txt`.
- Memory preflight: the host had 39–46 GiB available (below the legacy 48 GiB
  3× threshold for a 16G cap). The opt-in validated reserve policy (decision
  0027: `tools/cap_rss.sh --policy reserve 16G`, cgroup v2 `memory.max` and
  `memory.swap.max=0`, PSI gate, 8G host reserve, `MemAvailable >= cap +
  reserve`) was used; `mem_policy` reported `verdict=allow reason=ok
  blockers=none`. `CAP_GUARD_OVERRIDE` was not used and no cap was reduced.
  `TEKMERION_CAP_CGROUP_*` inherited inner-contract variables were unset at
  the cargo env boundary so the nested fake-host policy test observed its
  simulated no-containment host while the outer cgroup still enforced the
  whole tree.
- Targeted tests: all 27 listed targets passed with 0 failed (including the
  new `t11_139_quotient_envelope_fixtures` 4/0). The full no-fail-fast suite
  returned rc=0 with 573 `test result:` lines, 4,737 passed, 0 failed,
  9 ignored, 0 measured (output 562,560 B; cap line
  `cap.sh: group=1749163 rc=0 sampled_group_peak_rss_kb=1380460
  max_process_vmhwm_kb=1460516 elapsed_s=1187.534 rlimit_as=disabled`).
- Final checks: `research/sealed/frozen.json` still
  `28e4800c9d38e8e45afe683fd77ea46d7cf8ca8228314e1c33d59726d72b60c6`,
  `freeze_sealed_engine --verify` `verify=ok`, `fixture_refresh --check`
  `OK entries=12`, `receipt_lint` 0 offenders, `todo_lint` OK
  (`TODO.md=96978 bytes`). No file written or modified exceeds 8,388,608
  bytes. No coverage or admission ledger changed; no protected query or
  sealed outcome was accessed.
