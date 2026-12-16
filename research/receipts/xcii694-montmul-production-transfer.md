# XCII.694 — production Montgomery-multiplication constructor transfer (T11.111.4)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Base:** `a600674d6c0c576d78507c83985232f2ea438f70`
- **State at write time (`tools/receipt_state.sh`):**

```text
base=a600674d6c0c576d78507c83985232f2ea438f70 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** transfer the width-general dev-corpus Montgomery multiplication
  constructor toward production benchmark constructors, with acceptance either
  (A) a fully admitted production row or (B) a named, tested constructor refusal
  at the exact missing relation/shape plus a deterministic classification of all
  remaining unsupported production Montgomery-multiplication rows.
- **Outcome:** **(B)** — no source change, no admitted row, no kernel run. All
  **80** unsupported production rows (`op` in `montmul`, `montsqr`, `amontmul`,
  `amontsqr`) are classified deterministically: **0 emit**, **8** are held-out
  policy refusals, and **72** are named structural/parse/close refusals across
  12 refusal tokens. No unsupported row decodes to the dev synthetic unrolled
  schoolbook word-carry constant-modulus layout, and no row has a valid
  same-shape kernel-checked constructor witness.

Nothing was committed, pushed, tagged, merged, published, or branch-switched.
`TODO.md`, `research/decisions/**`, historical receipts, historical experiment
directories, `README.md`, `CHANGELOG.md`, `research/axis-a/coverage.csv`,
canonical coverage/evidence ledger cells, and the locked proof tree were not
edited. Scratch writes are under the git-ignored `.bench/xcii694/**`.

## 0. Resources, caps and limits

`free -g` immediately before the final checks:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          98          21           0           7          27
Swap:            125         125           0
```

No HOL/kernel proof was run (outcome B; no candidate emitted), so no 8G proof
cap or `mem_guard.sh --cap 8G` run was needed. Every Python/emitter command ran
sequentially through `tools/cap.sh --timeout 900 6G -- …` with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii694/sessions.jsonl`;
no memory cap fired. The first classifier invocation returned rc=1 from a bug in
this work (it read the wrong `manifest["widths"]` list — the demont list — instead
of `manifest["montmul"]["widths"]`); the manifest lookup was corrected and the
classifier rerun cleanly. That single rc=1 is the one `nonzero_rc=1` in the
harness footer.

Proof tree remained locked and the exposure log stayed at zero lines:

```text
$ python3 tools/proof_access.py status
"locked": true, "mode": "0000" for `.bench/s2n-bignum/arm/proofs`, `.bench/s2n-bignum/x86/proofs`, `.bench/ml_files`
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

The classifier installs a Python `sys.addaudithook` that refuses any open whose
path contains `/proofs/`, ends in `.ml`, is under `.bench/ml_files`, or is under
`s2n-bignum-bench/`. Only public benchmark queries/objects
(`.bench/problems.json`, `.bench/s2n-bignum/**/*.o` outside `proofs/`), committed
ledgers/receipts, the committed dev-corpus sources/objects, and the existing
frozen emitters were read. No human proof was opened or read.

## 1. Investigation and honest outcome

### 1.1 Dev-corpus constructor shape

`research/dev-corpus/mont/manifest.json` (`montmul`) and the committed dev
objects define the width-general constructor:

```text
scheme = full 2n-limb schoolbook product, then n in-place Montgomery rounds
         (subtract q_i*C at word i, add q_i at word n+i), then one correction
modulus = p_dev_n = 2^(64n) - C_n, C_n = 2^32 + (2n+1)
widths  = 4..9 (6 objects), each bound to a fixed-width unrolled schedule
```

The per-width tactic generator (read-only reference, not a runtime input) is
`.bench/xcii637/gen_tactics.py`, with `gen_helpers.py` and
`recur_n4_full.tactic`; it rewrites the n=4 tactic body by exact step indices,
hard-coded `p_dev_n{n}`/`C` constants and the `layout(n)` instruction structure.
The committed gate is `research/dev-corpus/mont/mont_help_widths.ml` and the six
kernel verdict lines are in `research/receipts/xcii637-montmul-top-carry.md`
(n=4..8) and `research/receipts/xcii638-montmul-width9.md` (n=9):

```text
n=4 ===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=81a432bf… 
n=5 ===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5d996ebe…
n=6 ===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT conclusion_sha256=dd4f9979… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4337f75c…
n=7 ===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N7_CORRECT conclusion_sha256=2a5d8459… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=aa46f09e…
n=8 ===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N8_CORRECT conclusion_sha256=a88c4657… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f00dfb60…
n=9 ===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N9_CORRECT conclusion_sha256=6400dc21… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=393d4675…
```

The classifier re-validates all six exact lines against the receipt digests and
the committed object SHA-256 values (`all_widths_kernel_checked=true`).

### 1.2 Unsupported production rows and object resolution

Coverage has **80** rows with `op` in `{montmul, montsqr, amontmul, amontsqr}`
and `status != official_accepted`:

| arch | montmul | montsqr | amontmul | amontsqr | total |
|---|---:|---:|---:|---:|---:|
| arm | 27 | 29 | 1 | 1 | 58 |
| x86 | 9 | 11 | 1 | 1 | 22 |
| total | 36 | 40 | 2 | 2 | 80 |

Object resolution is deterministic from public objects only:

- accepted rows use `research/axis-a/artifact-bindings.csv` if present;
- an `_UNOPT` theorem resolves to `<arch>/**/unopt/<routine>_base.o` (public `.S`
  comments identify `bignum_*` as functionally equivalent to
  `unopt/bignum_*_base`; the theorem-object pairing is unambiguous from the
  public names). This differs from XCII.578's basename fallback, which selected
  the optimised object for unopt rows and reported `core-theorem-cheated`
  instead of the unopt scalar-Karatsuba reason;
- every other row resolves to the unique `<arch>/**/<routine>.o` outside
  `proofs/`.

All 80 rows resolve uniquely; none is in `artifact-bindings.csv`.

### 1.3 What the current constructor / emitter can actually do

The current production emitter already has the decoded conclusion parser
(`NatMontMul`/`NatMontSqr`/`NatAMontMul`), `shape::classify_mont*`,
`MontPlan` and the ported route table. Running the frozen release emitters on
all 80 rows (with `--spent --spent-manifest
research/axis-a/disclosed-development-allowlist.json` for the 16 rows that the
existing disclosed development manifest lists) gave:

- **0 emitted**;
- **12** rows decode to a `MontPlan` — all `montgomery-karatsuba` (ARM non-`_alt`
  main/core mul/sqr for p256/p384/p521) — and are refused with
  `montgomery-core-theorem-cheated` because the only close cites a
  `<OP>_CORE_CORRECT` theorem proved by `CHEAT_TAC`;
- **68** rows never produce a decoded `MontPlan`: 8 held-out guard refusals
  (sm2 `AMONTMUL`/`AMONTSQR` rows not in the disclosed allow-list), 14
  almost-Montgomery-square congruence `NatAMontSqr` parse refusals, 16 scalar
  Karatsuba (`montgomery-karatsuba-no-vector-product`), 8 almost-Karatsuba
  refusals, 4 ARM word `n'`-constant refusals, 2 x86 almost-`mulx` refusals,
  4 x86 select-count refusals, 4 x86 `n'`-constant refusals, 3 variable-length
  close refusals, 1 x86 return-offset mismatch, 1 x86 `ALLPAIRS` parse refusal,
  and 1 ARM op-token registry refusal.

Why no row is within a modest general extension and why the dev constructor does
**not** cover any of them:

| production group | rows | decoded / refusal | why the dev constructor is not a modest transfer |
|---|---:|---|---|
| ARM non-`_alt` main/core mul/sqr p256/p384/p521 | 12 | `KaratsubaProduct` plan, refused as cheated core | dev corpus proves an unrolled schoolbook product decomposition with exact step indices and its own constants; Karatsuba product needs a different product-split arithmetic proof |
| ARM unopt base + p256k1/sm2 non-`_alt` scalar Karatsuba | 16 | `montgomery-karatsuba-no-vector-product` | scalar Karatsuba has a sign-magnitude cross but no vector partial product; not the dev schoolbook layout and no vector/popcount lift exists |
| ARM almost-Montgomery Karatsuba (main/core/unopt) | 8 | `montgomery-karatsuba-almost-unregistered` | `classify_mont_karatsuba` rejects `almost` before any product split; needs an almost-Montgomery Karatsuba congruence tail |
| ARM `_alt` p256k1/sm2 (word-carry style) | 4 | `montgomery-word-no-nprime-multiply` | recogniser accepts only the fixed p256/p384 `MONT_CONSTANTS` set; needs modulus-constant propagation and a new field close (and these rows are held-out/disclosed only) |
| ARM/x86 fixed almost-Montgomery squares | 14 | `unrecognised-postcondition-equality-shape` | `parse_nat_at` maps `==` only to `NatAMontMul`; no `NatAMontSqr` conclusion and no arithmetic tail for an almost-Montgomery square |
| x86 non-`_alt` almost-Montgomery `mulx` p256/p384 | 2 | `montgomery-x86-almost-unregistered` | needs an almost-Montgomery congruence tail for `MulxDualCarry`; existing mulx closes are reduced-equality only |
| x86 p256k1/sm2 (disclosed / held-out) | 8 | `montgomery-x86-select-count` / `montgomery-x86-no-nprime-multiply` (the 8 MONTMUL/MONTSQR disclosed rows); 8 AMONTMUL/AMONTSQR sm2 guard-refused | correction-select / `n'`-constant recogniser is specialized to p256/p384 and held-out policy applies |
| generic variable-length arm/x86 montmul/montsqr/amontmul/amontsqr | 8 | 3 variable-length close, 1 x86 return-offset, 2 almost-square close, 1 op-registry, 1 `ALLPAIRS` parse | routines loop over `val k` with modulus read from memory; needs a loop-inductive-step constructor and dynamic-modulus propagation, not a fixed-width unrolled template |

Therefore the dev constructor cannot be ported by decoded roles/constants alone
without new arithmetic proof development (Karatsuba product split,
almost-Montgomery congruence tails, dynamic-modulus loop induction, and an
almost-Montgomery square conclusion/close). This is the honest outcome (B).

## 2. Deterministic classifier and outputs

Added `research/experiments/xcii694/classify_montmul_rows.py` and generated
(exact, no timestamps; sorted rows; `classification.json` 297,583 B and
`classification.csv` 44,265 B, both under the 8 MiB limit):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii694/sessions.jsonl \
    tools/cap.sh --timeout 900 6G -- \
    python3 research/experiments/xcii694/classify_montmul_rows.py
cap.sh: group=3979038 rc=0 sampled_group_peak_rss_kb=330268 max_process_vmhwm_kb=186364 elapsed_s=19.543
wrote research/experiments/xcii694/classification.json sha256=3661294917579fe721a16181e4952ab89f1670cbb79be3536bf3753f900e0c12
wrote research/experiments/xcii694/classification.csv sha256=d492194e23327eeac7bb763a27df5a5e389c031dcf45fad63b11697a8ebee634
rows=80 emitted=0 guard_refused=8 outcome=B
refusal_classes:
  close_refusal: 5
  op_registry_refusal: 1
  policy_guard_held_out: 8
  statement_parse_refusal: 15
  structure_refusal: 51
refusal_tokens:
  almost-montgomery-square-no-constructor: 2
  guard-held-out:sm2: 8
  montgomery-core-theorem-cheated: 12
  montgomery-karatsuba-almost-unregistered: 8
  montgomery-karatsuba-no-vector-product: 16
  montgomery-word-no-nprime-multiply: 4
  montgomery-x86-almost-unregistered: 2
  montgomery-x86-no-nprime-multiply: 4
  montgomery-x86-select-count: 4
  no-nonoverlapping-shape: 1
  op-token-not-registered: 1
  unrecognised-postcondition-equality-shape: 14
  variable-length-modifier-no-close: 3
  x86-return-offset-mismatch: 1
decoded_idioms:
  montgomery-karatsuba: 12
  none: 68
dev_shape_matches=0 same_shape_kernel_constructor_true=0
```

Determinism check (fresh rerun and byte comparison):

```console
$ ... tools/cap.sh --timeout 900 6G -- \
    python3 research/experiments/xcii694/classify_montmul_rows.py --check
cap.sh: group=3981031 rc=0 sampled_group_peak_rss_kb=329468 max_process_vmhwm_kb=186360 elapsed_s=19.472
check=ok rows=80
```

Per-row records carry `arch`, `routine`, `op`, `family`, public query SHA-256,
resolved object path/digest, typed query shape class, decoded plan/idiom if any,
decoder candidate/reason token, exact refusal class/message, route reasons,
missing relation, next constructor requirement, dev-shape match, and same-shape
kernel witness status. Representative exact refusal lines:

```text
arm.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT:
  REFUSED by structure: "..." (montmul) matches the non-`_alt` Karatsuba Montgomery route, whose only close cites a `<OP>_CORE_CORRECT` theorem that the benchmark `setup.ml` proves with CHEAT_TAC; an OK from it is not a proof, so no close is emitted (reason=montgomery-core-theorem-cheated)
arm.bignum_montmul.BIGNUM_MONTMUL_CORRECT:
  REFUSED at close: "..." parses as variable-length modifier (phases=6 direction=up counter=X8 head=0x54 test=0xfc ret=0x14c); no structural close is registered [...] - needs full long division of a k-limb value mod an odd n
x86.bignum_montmul.BIGNUM_MONTMUL_CORRECT:
  REFUSED by structure: "..." returns at offset 0x177 but the postcondition names pc + 0x169 (stated exit 0x169 is not the epilogue entry: 0x169 is "add", not a pop)
x86.bignum_montmul_p256.BIGNUM_AMONTMUL_P256_CORRECT:
  REFUSED by structure: "..." (montmul) is not a recognised x86 Montgomery shape (montgomery-x86-almost-unregistered); no close is registered
arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT:
  refused: held-out marker "sm2" in task "arm.bignum_montmul_sm2.BIGNUM_AMONTMUL_SM2_CORRECT"
```

The classifier's typed query-shape counts are: fixed-width reduced mul 20,
fixed-width almost mul 14, fixed-width reduced sqr 20, fixed-width almost sqr
18, variable-length reduced mul 2, almost mul 2, reduced sqr 2, almost sqr 2.
No row has `dev_shape_match=true` or a same-shape kernel-checked constructor.

### 2.1 Witness validation

The classifier follows the `tools/reserve_scope.py` fail-closed idea with a
local witness table derived from committed sources:

- **Dev-corpus montmul witnesses:** 6/6 widths (4..9) validated against exact
  `===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N{4..9}_CORRECT`
  lines in `xcii637`/`xcii638`, receipt SHA-256 values, object SHA-256 values
  and `hyp=0 frees=0 axiom_mask=1,2,3`.
- **Accepted production mont constructors:** the 22 accepted `montmul`/`montsqr`
  rows were re-emitted to derive their typed decoded shape keys; 12 have an
  `observation.json` with a valid `adjudication.checked_verdict` bound to the
  object SHA-256 (`hyp=0`, `frees=0`, mask `1,2,3`), and their shape keys are
  recorded. The other 10 accepted rows have no such checked-verdict observation
  and are recorded as not counted as kernel witnesses (conservative).
- **Same-shape lookup:** every one of the 80 unsupported rows has either no
  decoded plan (`68`) or decoded shape
  `arm:montgomery-karatsuba:{mul|sqr}:{4|6|9}:almost=false` (`12`), neither of
  which matches a validated production witness key nor a dev witness key; hence
  `same_shape_kernel_constructor.present=false` for all 80 (count 0).

## 3. Tests and validation

New experiment tests (`9` tests):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii694/sessions.jsonl \
    tools/cap.sh --timeout 900 6G -- \
    python3 research/experiments/xcii694/test_classifier.py -v
test_dev_witnesses_are_exact_checked_verdicts_bound_to_objects ... ok
test_every_row_has_named_missing_relation_and_exact_refusal ... ok
test_expected_refusal_token_distribution ... ok
test_full_regeneration_is_deterministic_and_byte_identical ... ok
test_production_witness_validation_fails_closed ... ok
test_proof_open_guard_fails_closed ... ok
test_query_form_and_object_resolution_units ... ok
test_representative_verbatim_refusals ... ok
test_scope_is_all_80_unsupported_mont_rows ... ok
----------------------------------------------------------------------
Ran 9 tests in 19.599s
OK
cap.sh: group=3982182 rc=0 sampled_group_peak_rss_kb=449112 max_process_vmhwm_kb=306320 elapsed_s=19.705
```

The tests cover full byte-identical regeneration of both outputs from the live
release emitters, the exact 80-row scope and refusal distribution, per-row
required fields/query/object binding, exact representative refusal text,
fail-closed dev/production witness validation, query-shape/object-resolution
unit cases (including the unopt base object), and the proof-open guard.

Existing Python suite (unchanged baseline):

```console
$ ... tools/cap.sh --timeout 900 6G -- \
    python3 -m unittest discover -s tests -p 'test_*.py'
Ran 117 tests in 18.425s
OK
cap.sh: group=3981808 rc=0 sampled_group_peak_rss_kb=245836 max_process_vmhwm_kb=234432 elapsed_s=18.481
```

Focused baseline Rust test for the already-refused non-`_alt` Montgomery route
(no Rust source changed):

```console
$ ... CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 900 6G -- cargo test --offline --lib \
    the_non_alt_montgomery_routes_are_refused_as_cheated_cores -- --nocapture
running 1 test
test tools::emit::mul_slice_grammar_tests::the_non_alt_montgomery_routes_are_refused_as_cheated_cores ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1063 filtered out; finished in 0.00s
cap.sh: group=3989845 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.028
```

Because no Rust/source/canonical-ledger file changed, the frozen engine,
279-row census, evidence dimensions, dashboard, and CLAIMS were not modified;
the existing `target/release/emit` (`65b56baf…`) and `target/release/emit_x86`
(`74c8c699…`) already match `research/sealed/frozen.json` and are recorded in
`emitter_identity` in `classification.json`.

## 4. Changed files (new only)

- `research/experiments/xcii694/classify_montmul_rows.py` — deterministic classifier
  (`sha256 13895d5043c45fa9dfb6d391695e9fbbeeb768e6a065b7c7536c2c902a11f43c`)
- `research/experiments/xcii694/classification.json` — 80-row JSON
  (`sha256 3661294917579fe721a16181e4952ab89f1670cbb79be3536bf3753f900e0c12`)
- `research/experiments/xcii694/classification.csv` — 80-row table
  (`sha256 d492194e23327eeac7bb763a27df5a5e389c031dcf45fad63b11697a8ebee634`)
- `research/experiments/xcii694/test_classifier.py` — 9 tests
  (`sha256 f9ed133f7996fd9df1ce419833ff6b3e60aa3f924314a977c8c8388c2c774cb5`)
- `research/experiments/xcii694/README.md`
- `research/receipts/xcii694-montmul-production-transfer.md` (this receipt)

No tracked file was modified; `git status --short` showed only the new
experiment directory before the receipt was written.

## 5. Limits and what the next general constructor must supply

- The dev-corpus constructor is a fixed-width (4..9) unrolled schoolbook
  product + in-place Montgomery-round tactic generator tied to its synthetic
  `p_dev_n` constant family, exact layout step indices, and committed helper
  lemmas. It is not a general decoded-role/constant constructor and no
  production row decodes to its shape.
- The next general constructor needs, at minimum, one of: a Karatsuba product
  split with sign-magnitude/vector lift (and an almost-Montgomery congruence
  tail for Karatsuba and x86 `mulx`); modulus-constant propagation and a
  general `n'`-rotation/correction decoder; a typed `NatAMontSqr` conclusion
  plus its congruence-square close; or a dynamic-modulus variable-length loop
  constructor with induction over `k` limbs. None is a modest extension of the
  current decoded dev constructor.
- Eight `AMONTMUL`/`AMONTSQR` sm2 rows are held-out policy refusals (task id
  contains `sm2` and the disclosed development allow-list does not list them);
  they were not decoded and no disclosure bypass was attempted.
- No kernel proof was run because no row emitted; no coverage, admission,
  synthesis, or official-evaluator claim is made.

## 6. Harness footer

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=8 elapsed_s=111.903 max_session_s=19.788 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
