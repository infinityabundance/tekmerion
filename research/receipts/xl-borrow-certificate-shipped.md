# XL — the two-sided borrow certificate shipped as `BRIDGE_BORROW_FLAG_TAC`

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `0da12fe` (probe `xxxix-borrow-certificate.md`)
- **Status:** **shipped** for the `sub` early-borrow split. `add`/`neg` apply the
  same *mechanism* nowhere yet: their blocker is stated in §5, and their measured
  task-only counts are unchanged.
- **One line:** the probe's 4,050-inference certificate is now a generic bridge
  tactic, the emitter uses it for the `sub` shape with the human block as the
  `ORELSE` fallback, and matched-session `sub` is **683,597** (vs 938,444;
  0.5327× human, 0.6894× human-on-Tek). Three plain runs, one phase run and the
  matched session all close with `STATEMENT_OK`; the phase run reports
  `LEVER borrow fired=1` and `LEVER_REPORT_OK`.

## 1. What moved

| file | change |
|---|---|
| `tools/bridge.ml` | new section 9d: `bridge_borrow_flat_words`, `bridge_borrow_same_words`, `bridge_borrow_connect`, `BRIDGE_BORROW_FLAG_TAC`. 170 lines appended; no existing tactic changed. |
| `src/tools/emit.rs` | `sub_borrow_characterisation` now emits `BRIDGE_BORROW_FLAG_TAC ORELSE (<human FLAG_FROM_CARRY_LT block>)`, so an unrecognised shape keeps the old route. |
| `tests/ix89/lever_report.sh` | new `borrow` lever on `^BORROW certificate fired=1`; absent is a declared skip, not a failure. |
| `tests/fixtures/answers/**` | 27 answers re-recorded (the inlined bridge text grew). |
| `tests/fixtures/curve_check_bridge.txt` | regenerated (line numbers moved). |
| `tests/tools_receipt.rs` | `BRIDGE_DIGEST`, curve_check statement count and golden, instrument phrase count/digest, inline_answer part count and four digests. |

The tactic keeps the probe's scanner, telescope, `BIGNUM_BOUND` at the discovered
limb count, and `SUB_CHAIN_FLAG` + `SUB_FLAG_ARITH`. The one ad-hoc part — the
`bignum_of_wordlist xs ↔ m`, `ys ↔ n` reconciliation — is now parameterised:
`bridge_borrow_connect` identifies each digit-sum variable by matching the
accumulator-derived **word list** against the flat `val`-word list of the
context's digit-sum equation. No variable name, limb index, width or curve
constant is fixed; the weight stays `2^(64·LENGTH xs)` inside `SUB_CHAIN_FLAG`
and the bound is `BIGNUM_BOUND` at `LENGTH xs`. The tactic raises `Failure` on
any shape it cannot derive the two variables for; the emitted `ORELSE` then runs
the unchanged human block.

## 2. Measured (`sub`, p25519)

All builds one at a time through the harness (`tools/cap.sh 12G -- make -j1`),
cap never raised. `free -g` at the start: **71 GB available**; after: 67 GB.

### The characterisation block (bracket `07 bridge` → `08 play`)

| run | `07 bridge` | `08 play` | block | `STAMP_INFERENCES` | statement |
|---|---:|---:|---:|---:|---|
| plain 1 | 69,414,050 | 69,418,100 | **4,050** | 2,180,194 | OK |
| plain 2 | 69,414,050 | 69,418,100 | **4,050** | 2,180,194 | OK |
| plain 3 | 69,414,050 | 69,418,100 | **4,050** | 2,180,194 | OK |
| phase | 69,414,050 | 69,418,100 | **4,050** | 2,180,194 | OK |

The marker is exactly `BORROW certificate fired=1 limbs=4` between the two
marks. The block is **4,050**, identical to the probe. The rest of the proof is
byte-identical in its marks: `08→09` 184,450, `09→10` 153,128, `10→11` 333,
`11→12` 68.

### Task-only (matched session, `XXX.E` split)

```text
MATCHED_RESULT task=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT \
  l7=1496597 task=683597 total=2180194 strict=683597
STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3
```

| | baseline | shipped | delta |
|---|---:|---:|---:|
| task-only | 938,444 | **683,597** | **−254,847 (−27.16 %, 0.7284×)** |
| strict total | 2,435,041 | **2,180,194** | −254,847 |
| vs human 1,283,174 | 0.7313× | **0.5327×** | |
| vs human-on-Tek 991,532 | 0.9465× | **0.6894×** | |

The probe measured 683,298; the shipped line adds **299**, the eager
construction charge of the human block that now sits inside the `ORELSE`
(the probe's own §1 accounting, reproduced). Acceptance is
**≤ 683,298 + 2,000 = 685,298**; measured **683,597**, margin **1,701**. The
release gate 1,283,174 is cleared.

## 3. Lever report (phase `sub`)

```text
LEVER liveness fired=1 skipped=0 reasons=none
LEVER supersede fired=10 skipped=0 reasons=none
LEVER frame fired=17 skipped=0 reasons=none
LEVER aggregate cache fired=0 skipped=0 reasons=replaced-by-residue
LEVER carry certificate fired=0 skipped=0 reasons=replaced-by-residue
LEVER hoist fired=0 skipped=0 reasons=replaced-by-residue
LEVER selector fold fired=0 skipped=1 reasons=not-instrumented
LEVER borrow fired=1 skipped=0 reasons=none
LEVER_REPORT_OK
```

## 4. Add and neg are not regressed

Both are re-measured under the enlarged library; the emitted add/neg tactics are
byte-identical, and a top-level `let` costs no inference until applied, so `L7`
and the task-only counts are unchanged:

```text
MATCHED_RESULT task=arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT \
  l7=1496597 task=1844583 total=3341180 strict=1844583
MATCHED_RESULT task=arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT \
  l7=1496597 task=688058 total=2184655 strict=688058
```

Both `STATEMENT_OK … aconv=1 hyps=0 axioms=3`.

## 5. Why add/neg do not take this certificate (blocker, not a forced fit)

**Add.** The emitted route is

```text
TEKMERION_ARM_ACCSTEPS_TAC BIGNUM_ADD_P25519_EXEC [3;4;7;8;10;11;12;13] (1--19)
… BRIDGE_ADD_REF_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519
```

with no early split. The top carry is `carry_s13`, the carry-out of the second
ADC chain whose limbs are `[d0;d1;d2;d3]` (the sum) plus the constant
`[19;0;0;2^63]` with carry-in 0; its meaning is
`carry_s13 ⇔ p_25519 ≤ m + n`, i.e. `2^256 ≤ m + n + (2^255 + 19)`. Three
things block reusing the borrow certificate as-is:

1. `BRIDGE_CMP_FLAG_TAC` scans `PAT_SBC0/1` and `PAT_ADC` (`x + bit`), not the
   `PAT_ADD0/1` form with a word constant that this chain emits, so it matches
   no limb. The additive analogue of `SUB_CHAIN_FLAG` is
   `M + N + bitval b = S + R·bitval cf ∧ S < R ⇒ (cf ⇔ R ≤ M+N+bitval b)`;
   today the bridge reaches the same facts through the generic
   aggregate/carry-cert oracle (`AGGREGATE … carry_s13`, `ORACLE fact
   &(bitval carry_s8) = 0 why=carry-cert`), not through a chain certificate.
2. Splicing a substituted `carry_s13 ⇔ p ≤ m+n` into the existing single
   `BRIDGE_ADD_REF_ALG_TAC` close does not remove work: `ref_add`'s branch is
   the word comparison `word_ule pw s`, which the algebra close still decides;
   the flag fact is not consumed by that close.
3. A real saving needs an add **direct-residue close** analogous to
   `BRIDGE_SUB_RESIDUE_ALG_TAC` (written value is `m+n` or `m+n−p`, no mask).
   No such close exists, and building it was not part of the shipped
   mechanism. So add is left at **1,844,583** (targets <1,844,583 / <1,576,920
   not attempted), unchanged.

**Neg.** The branch condition is an OR zero test — `orr c,d0,d1`,
`orr c,c,d2`, `orr c,c,d3`, then `cmp c,xzr` — not a subtract-with-borrow
chain. There is no `M + R·bitval cf = N + S` aggregate and `SUB_CHAIN_FLAG`
does not apply. The routine's subtraction chain (`carry_s4/s6/s9/s12`) carries
its own borrows but is logically unrelated to `c = 0`; the mechanism proves a
*comparison*, and the neg branch is a *zero test*. Neg stays at **688,058**
(targets <688,058 / <562,053 not attempted), unchanged.

## 6. Digest and fixture pins (from the failing assertions, then verified green)

- `BRIDGE_DIGEST`: `b6f96d17…` → `35d63b5c26ba04caf7198ba5ddeb6a9dc7efc20a90eca066151522f82a3b5029`.
- `curve_check`: statements **100 → 102** (the two new `prove` calls: the
  bignum/digit-sum identity and the limb-count equality); golden regenerated,
  `statements=102 hits=0`.
- `instrument`: phrases **320 → 324**; output sha256
  `c32d571846a3c6220b6ef34c28dd6ffe0fc46cf512c19ce8e87ba6f52b0e5ca8`.
- `inline_answer`: parts **364 → 368**; digests
  `add-ref 1cba40a4…`, `sub 790fc73c…`, `neg dcc8482c…`,
  `add-p384 a92cf433…`.
- 27 `tests/fixtures/answers/**` re-recorded with
  `TEKMERION_RECORD_ANSWERS=1 cargo test --offline --test tools_emit`.

## 7. Validation

- `cargo test --offline --no-fail-fast` → **rc 0** (all targets).
- `cargo clippy --offline --all-targets -- -D warnings` → **rc 0**.
- `tests/ix89/framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`.
- Sub: three plain runs identical at 2,180,194; phase identical; matched
  `task=683597 total=2180194`; `LEVER_REPORT_OK`.
- Add/neg: matched sessions unchanged (1,844,583 / 688,058), `STATEMENT_OK`.
- `.bench/dropin/arm/proofs/bignum_sub_p25519.ml` restored to
  `bc54029e010efe10aa5ff55b8793019fd453729e11f503aca62283a2945761a2`.
- No commit, tag or branch created; no network; `tools/cap.sh`, `-j1`, one
  build at a time, cap never raised.
