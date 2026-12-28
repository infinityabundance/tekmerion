# T11.139.39 — Exact SBB/NOT mask composition and double-negation lifting

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  revision `e18b7d73`.
- **Status:** working-tree draft; no git write operation was performed.
  Committing and pushing remain with the orchestrator. The two pre-existing
  untracked files (`Tekmerion 898 proof compiler roadmap.md`,
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
  were not read, added or modified.
- **Scope:** add generic exact kernel lemmas for the `sbb r,r` mask, its `not`
  complement mask, the double-negation bitval involution and the corresponding
  `word_subword`/`word_ushr` splits; wire shape-only recognition into the
  production CMUL bridge; add compositional `sbb r,r; not r` lifting in
  `arith_derive` with incorrect-control refusals; add positive and negative
  kernel tests plus a private `sbb; not` fixture; re-capture the four CMUL
  development rows; refreeze the sealed engine natively and propagate the
  digest-only ripple.
- **Measurement directory:**
  `research/receipts/t11_139_sbb_not_mask_measurements/` (largest file
  794,451 bytes; every file is below 8 MiB).
- **No protected or sealed target, query, answer, proof or ledger was read,
  probed, modified or spent.** Only public development objects under
  `.bench/s2n-bignum/x86/`, public development queries saved from earlier
  receipts, the pinned HOL Light development image, and repository sources and
  receipts were used. No held-out evaluation and no official evaluator was run.
  No Python command or `.py` edit was used.

## 0. Summary

- Added generic zero-hypothesis kernel lemmas at abstract width `N` for
  `&(val(word_neg(word(bitval b))))`,
  `&(val(word_not(word_neg(word(bitval b)))))`,
  `&(val(word_not(word(bitval b))))`,
  `&(val(word_neg(word_neg(word(bitval b)))))`, the complement-mask word and
  `word_sub word_UINT_MAX` identities, and the exact low-subword / high-ushr
  values of both the materialised mask and its complement.
- Wired shape-based recognition into `cmr_q_linearise_word_ops` in
  `tools/bridge_cmul.ml` inside the production `CMR_QUOT_STANDALONE` block. No
  task, register, modulus or atom literal is inspected. Split atoms generated
  through `register_split` now add the exact mask/base and split/ushr rows.
- Extended the kernel selftest to `checks=59 failures=0` (25 earlier checks
  preserved, 34 added) and kept the certificate selftest at `checks=68
  failures=0`.
- Added `TransitionRelation::ComplementMask` / `DecodedOperation::ComplementMask`
  and `SymbolicTerm::MaskComplement` in `src/tools/arith_derive/state_transition.rs`,
  with context-sensitive composition for immediate `sbb r,r; not r`, refusal
  for unknown values or malformed operands, and refusal when the `sbb` carry is
  live after the pair. Targeted Rust tests pass (state_transition 4/4, private
  fixture 2/2).
- Re-emitted and captured the CMUL development rows on the updated bridge:
  - `x86.bignum_cmul_p384_alt`: refusal reduced from 9 atoms / 36 rows to
    **4 atoms / 42 rows** (all SBB/NOT/double-neg/subword/ushr mask atoms
    eliminated; exact refusal line below). Not closed.
  - `x86.bignum_cmul_p521_alt`: unchanged 9 atoms / 39 rows, byte-identical
    refusal line to the baseline.
  - `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt`: both `===CLOSED===`
    under the 4 GiB cap.
- Refroze `research/sealed/frozen.json` natively:
  `1a386754…` → `09eed656…`, `verify=ok`; release `emit` `d703b3b4…` and
  `emit_x86` `2a6a5706…` unchanged; construction-source closure
  `ff05e56c…` → `3a9874b1…` (19 sources, only `tools/bridge_cmul.ml` changed).
- Propagated the digest-only ripple natively: 7 construction records,
  `hand-choices.csv`, the two `t11_131_7h` fixture pins, the rehearsal JSON
  `frozen_sha256` fields, and the `evidence_dimensions`/`xcii708` fixtures via
  `fixture_refresh` with written reasons. Targeted freeze/ripple tests pass.

## 1. Mathematical derivation and exact kernel lemmas

For a word of width `n = dimindex(:N)` and a carry/borrow bit `b : bool`,
`sbb r,r` materialises the all-zero / all-ones borrow mask
`word_neg(word(bitval b))`; a following `not` complements it:

- `&(val(word_neg(word(bitval b)))) = &(2^n - 1) * &(bitval b)`
  (`CMQ_VAL_WORD_NEG_BITVAL`, using `INT_VAL_WORD_MASK` and the exact
  `2 EXP n - 1` normalisation).
- `&(val(word_not(word_neg(word(bitval b))))) =
   &(2^n - 1) * (&1 - &(bitval b))` (`CMQ_VAL_WORD_NOT_NEG_BITVAL`,
  from `INT_VAL_WORD_NOT` and `INT_RING`).
- `word_not(word_neg(word(bitval b))) = word_neg(word(bitval (~b)))`
  (`CMQ_WORD_NOT_NEG_BITVAL`, the existing `WORD_NOT_MASK` relation), so its
  integer value also equals `&(2^n - 1) * &(bitval (~b))`
  (`CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT`). This is the complement mask in the
  existing mask-inference vocabulary (`word_neg(word(bitval p))`).
- `word_not x = word_sub word_UINT_MAX x` (`CMQ_WORD_NOT_AS_SUB_UINT_MAX`) and
  `word_not(word_neg(word(bitval b))) =
   word_sub (word(2^n - 1)) (word_neg(word(bitval b)))`
  (`CMQ_WORD_NOT_NEG_BITVAL_AS_SUB`), tying the complement mask to the
  existing conditional-correction/select-mask shape.
- `&(val(word_not(word(bitval b)))) = &(2^n - 1) - &(bitval b)`
  (`CMQ_VAL_WORD_NOT_BITVAL`) for the symmetric unary composition.
- `&(val(word_neg(word_neg(word(bitval b))))) = &(bitval b)`
  (`CMQ_VAL_WORD_NEG_NEG_BITVAL`, via `WORD_NEG_NEG` and
  `VAL_WORD_BITVAL`), the double-negation bitval involution.
- Exact split values at any `k <= dimindex(:N)`:
  `CMQ_VAL_WORD_SUBWORD_MASK_BITVAL`,
  `CMQ_VAL_WORD_USHR_MASK_BITVAL`,
  `CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL`,
  `CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL`; supporting `CMQ_WORD_NEG_1_UINT_MAX`,
  `CMQ_WORD_SUBWORD_NEG_1`, `CMQ_WORD_USHR_NEG_1`, `CMQ_EXP_MASK_LT`,
  `CMQ_VAL_WORD_BITVAL_SCALE`, `CMQ_BITVAL_NOT`. Every lemma is proved with
  zero hypotheses and bounded kernel axiom stamps; no axiom, oracle,
  `CHEAT_TAC`, task name, register, modulus or atom literal is used.

## 2. Production bridge wiring (`tools/bridge_cmul.ml`)

Inside the existing `CMR_QUOT_STANDALONE` block (the production support inlined
for `BRIDGE_CMUL_TAC`), the new helpers are shape-only:

- `cmr_q_word_bitval`, `cmr_q_word_neg_operand`, `cmr_q_word_not_operand` and
  `cmr_q_unary_bitval_thm` recognise `word_neg(word(bitval b))`,
  `word_not(word_neg(word(bitval b)))`, `word_not(word(bitval b))` and
  `word_neg(word_neg(word(bitval b)))` at any concrete width.
- `cmr_q_unary_split_info` / `cmr_q_unary_split_thms` specialise the exact
  subword/ushr lemmas for the mask and complement-mask shapes.
- In `cmr_q_linearise_word_ops`, `add_unary_row` adds the exact base row for a
  recognised unary bitval atom, and `add_unary_split_rows` is called from
  `register_split` so `word_subword` / `word_ushr` atoms and their split bounds
  connect to the base row. No standalone alternative path was added.

No change was made to `tools/bridge_fwd_mont.ml`.

## 3. Compositional lifting in `arith_derive` (optional deliverable)

`src/tools/arith_derive/state_transition.rs` now certifies an immediate
`sbb r,r; not r` pair as:

- `TransitionRelation::ComplementMask { target }` and
  `DecodedOperation::ComplementMask { target }` with law
  `target_after = mask complement of the immediately preceding self-borrow
  materialisation; carry and every other state atom framed`;
- `SymbolicTerm::MaskComplement(Box<SymbolicTerm>)` in the symbolic state.

`compose_transitions` accepts `not r` only when the immediately preceding
certified transition is `BorrowMaterialise` of the same target, the operand is
a single general register, and the carry written by that `sbb` is not live
after the pair (no later carry/flag reader before a clobber). Otherwise it
refuses fail-closed (unknown value, wrong register, intervening instruction,
malformed operand, or live-carry ambiguity).

Tests in `tests/state_transition.rs`:
`sbb_r_r_then_not_r_composes_as_the_complement_mask` and
`complement_mask_refuses_unknown_values_and_live_carry_ambiguity` pass.
A private fixture `research/dev-corpus/private-x86-t11_139/sbb_not_mask.{S,o,dis}`
with `tests/t11_139_private_x86_fixtures.rs` exercises the decoded order and
the refusal controls; both tests pass.

## 4. Kernel tests and fixtures

Commands (all under `tools/cap.sh`, one at a time):

```text
tools/cap.sh --timeout 600 2G -- bash tests/bridge_cmul_quot_selftest.sh
cap.sh: preflight memory available_gb=75 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=59 failures=0)
cap.sh: group=2653454 rc=0 sampled_group_peak_rss_kb=268460 max_process_vmhwm_kb=234548 elapsed_s=63.913

tools/cap.sh --timeout 600 4G -- bash tests/bridge_cmul_cert_selftest.sh
cap.sh: preflight memory available_gb=75 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=68 failures=0)
cap.sh: group=2648283 rc=0 sampled_group_peak_rss_kb=255960 max_process_vmhwm_kb=221992 elapsed_s=63.066
```

The driver checks multiple widths (16 and 64) for all new lemmas, exact row
coefficients and constants, split-row connectivity for both `ushr` and
`subword` at `k=1` and `k=bits/2`, the wording ``~b`` mask value identity,
and the `word_sub UINT_MAX` complement form. Negative controls verify the
wrong (non-complement) mask formula is not accepted and that a non-bitval
application `word_not(word_neg(word 1))` yields no rows and no bounds.

Private fixture hashes (`tests/fixtures` does not cover this new private
directory; hashes are in the manifest):

```text
f9d532feedcae608117827e042c123dc226e02954e5b2473feacfc936f44ad3f  sbb_not_mask.S
380b38a23d3bc6ece7b42acf405c5884b7c344f25cb45baa3f727f50f621028a  sbb_not_mask.o
47f47c80c35701ec9a1672340e1151501546d4ad37a2780c62673829d1995c49  sbb_not_mask.dis
```

## 5. Kernel validation and transfer

All emissions used `target/release/emit_x86 --mode answer --out ...` under
`tools/cap.sh --timeout 60 2G` (exit `rc=0`, about 0.21 s each). Captures used
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`
with the recorded objects and public queries, one at a time; free-memory
receipts are saved alongside the outputs.

### 5.1 `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT`

- Object `.bench/s2n-bignum/x86/p384/bignum_cmul_p384_alt.o` SHA-256
  `8f1d9588dcec57d4fdffb628ad33ac0aa9058401fdd4e0eb69f8ef0797226b7e`;
  query `research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p384_alt.txt`
  SHA-256 `91d0130bf3c69edfc87ca070a13e4526c0dadb217f8d1645b280094dd3827888`.
- Re-emitted tactic `cmul_p384_alt_emitted.tactic`, 507,875 bytes, SHA-256
  `6b623b676392f00c977f4bd0c8c1e29babed348603e4ffd55c2d0b76ecc2b811`.
- Capture under `tools/cap.sh --timeout 900 2G -- bash .../run_capture.sh
  --task x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT --arch x86
  --object .bench/s2n-bignum/x86/p384/bignum_cmul_p384_alt.o --query ...
  --tactic ... --workdir .bench/t11_139_39/p384_alt_v2 --cap 2G --timeout 300`.
  Inner cap line: `cap.sh: group=2460553 rc=0
  sampled_group_peak_rss_kb=383180 max_process_vmhwm_kb=383180 elapsed_s=60.710`.
  Outer cap line: `cap.sh: group=2459260 rc=0
  sampled_group_peak_rss_kb=503308 max_process_vmhwm_kb=459192 elapsed_s=75.422`.
- Outcome: tactic refusal, not closed. Baseline was 9 residual quotient atoms
  / 36 rows; the updated bridge leaves 4 residual quotient atoms / 42 rows
  (all SBB/NOT mask, complement, double-negation, low-subword and ushr atoms
  are eliminated). Exact new refusal line (`refusal_p384_alt.txt`):

```text
ANSWER_EXCEPTION: Failure("CMR_REAL: cannot force residual quotient atoms count=4 bad=[&(bitval carry_s63) coeff=-39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816; &(bitval carry_s51) coeff=18446744073709551616; &(bitval carry_s45) coeff=39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258956448605680682663935; &(bitval carry_s30) coeff=6277101736848182401166692341332123086322820870600132657152] free=[&(val a_0), &(val a_1), &(val a_2), &(val a_3), &(val a_4), &(val a_5)] rows=42")
```

Full console: `capture_p384_alt_console.out` (791,575 bytes). The remaining
four atoms are carry bitvals outside the SBB/NOT mask family.

### 5.2 `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` (control)

- Object SHA-256
  `84d733c964a4d078eec5bca3810db11a930b5e721a3fc9de89eb6065269ede51`;
  query SHA-256
  `906fddf0f542107e0c030734d03d8388b0f751dfde70818cd0c23ddd81de007d`.
- Re-emitted tactic 507,881 bytes, SHA-256
  `8b0cf43304d2f3c71204f3f5eee6744a7c8dd937a283cf74e18f992cb9d5f914`.
- Capture under 2 GiB: inner `cap.sh: group=2467140 rc=0
  sampled_group_peak_rss_kb=415636 max_process_vmhwm_kb=415636
  elapsed_s=61.051`; outer `cap.sh: group=2465842 rc=0
  sampled_group_peak_rss_kb=483788 max_process_vmhwm_kb=460460
  elapsed_s=75.572`.
- Outcome: unchanged refusal `count=9`, `rows=39`; `cmp` reports the new
  refusal line is byte-identical to the baseline refusal. Full console:
  `capture_p521_alt_console.out` (794,451 bytes).

### 5.3 `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt`

- `x86.bignum_cmul_p256`: object SHA-256
  `b316e5eb453989728fe801bd267f38dc9bd46b1fb332173d83407bdb6a729ca3`,
  query SHA-256
  `2b1ca318fcf73c51972312b35083a96a4c0a6ce8b8ef0eae02b3d52632764cb9`,
  emitted tactic 507,837 bytes, SHA-256
  `bd989fa85ae8722ff2bbbd5f4b085156e54bea4da486cd89ed4bd73b2d6c489c`.
  Capture under 4 GiB: inner `cap.sh: group=2473550 rc=0
  sampled_group_peak_rss_kb=393432 max_process_vmhwm_kb=393432
  elapsed_s=62.358`; outer `cap.sh: group=2472250 rc=0
  sampled_group_peak_rss_kb=481560 max_process_vmhwm_kb=458092
  elapsed_s=76.899`; `===CLOSED===` emitted.
- `x86.bignum_cmul_p256_alt`: object SHA-256
  `b8ea891ec88908362f7b25a552a4ee75c7e592dd4c7768fd37c460d8b934a86d`,
  query SHA-256
  `b1da8ca1cbd48791f0c1c766f79793e031f4b93f1dd47a1d7264c053a317bb9b`,
  emitted tactic 507,857 bytes, SHA-256
  `efe8a541f2992488d03f638c768e7d95ac4bc90dc59d5f7175a22e349652f10f`.
  Capture under 4 GiB: inner `cap.sh: group=2494424 rc=0
  sampled_group_peak_rss_kb=411340 max_process_vmhwm_kb=411340
  elapsed_s=72.148`; outer `cap.sh: group=2493124 rc=0
  sampled_group_peak_rss_kb=482868 max_process_vmhwm_kb=459428
  elapsed_s=86.673`; `===CLOSED===` emitted.

## 6. Native refreeze and digest-only ripple

### 6.1 Refreeze

```text
target/debug/freeze_sealed_engine --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

- Frozen document SHA-256: `1a38675426b564b6402170c0076e5907f5530026c50d450011a96ae87e3615f6`
  → `09eed65668b2eb2ee5a6d8098e97ce3adf5faadcb025878234f94813632f9899`
  (`verify=ok`).
- Release `emit` `d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f`
  and `emit_x86` `2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163`
  are unchanged.
- Constructor closure: `ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8`
  → `3a9874b1af8ca69a130f62e1adff2a53b40ad107d54549bcc63c88f3333dbbc2`;
  count 19 unchanged; `tools/bridge_cmul.ml`
  `28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17`
  (147,322 bytes) → `355788bd120cb61fa74cc44cfd5d01b775bb2e8e349e4e267ca0d55c2dab6998`
  (158,466 bytes).

### 6.2 Ripple

1. `target/debug/template_provenance --root . --refresh-evidence research/sealed/frozen.json`
   refreshed the evidence digest of `research/sealed/frozen.json` in 7 admitted
   construction records and regenerated `hand-choices.csv`:
   `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`,
   `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT`,
   `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT`,
   `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`,
   `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`,
   `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`,
   `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`.
   Only the `evidence[].sha256` entry for `research/sealed/frozen.json`
   changed in each record; native `target/debug/template_provenance --root . --write`
   then returned `records updated=0` and left the generated template-provenance
   files unchanged.
2. Fixture digest pins updated: `tests/fixtures/t11_131_7h/xcii703.json`
   (`frozen_json_sha256`) and `tests/fixtures/t11_131_7h/cli_refusals.json`
   (the live-digest prefix of the three expected refusal stderr strings).
3. `research/receipts/t11_118_18-entrypoint-rehearsal.json`: native
   `reserve_entrypoint_reachability rehearse --root .` was rerun for the two
   private development witnesses (`research/dev-corpus/tomont-real/` p384 and
   p521, both `returncode=0`); only the two `frozen_sha256` fields in the JSON
   changed. All other hashes (`emitter`, `jail`, `object`, `query`, `stdout`,
   `stderr`) matched the existing records. Native
   `reserve_entrypoint_reachability audit --root .` exits `0` with
   `eligible=1`, `protected_targets_probed=false`, `reserve_spend_applied=false`.
4. `tests/fixtures/t11_131_2b/generation_ed.csv` was regenerated from native
   `target/debug/evidence_dimensions --historical-audit` after the 7
   construction-record evidence digests moved; normalized difference is exactly
   those 7 rows, and the keys CSV and stdout counts are unchanged. Refreshed
   through native `target/debug/fixture_refresh --root . --manifest
   research/fixture-refresh-manifest.json --apply` with the written reason in
   `research/fixture-refresh-manifest.json`; `fixture_refresh --check` prints
   `fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json`.
5. `research/experiments/xcii708/report.json` and `report.md` were regenerated
   natively by `target/debug/experiment_xcii708_report` after the
   `state_transition.rs` source size/line change; the corresponding fixture
   `tests/fixtures/t11_131_7h/xcii708_report.json` and its source snapshot were
   refreshed through `fixture_refresh` with a written reason. No other fixture
   digest pin referenced the old frozen digest.

## 7. Targeted validation results

All Rust commands used `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline ...`
with `free -g` saved before each run:

- `--test state_transition --test t11_139_private_x86_fixtures`:
  `4 passed; 0 failed` and `2 passed; 0 failed`.
- `--test state_transition --test t11_139_private_x86_fixtures --test
  t11_139_25_freeze_completeness --test xcii228_sealed_freeze --test
  t11_131_7h_experiments_batch3 --test t11_131_2b_evidence_dimensions --test
  t11_118_18_entrypoint_reachability --test evidence_lifecycle --test
  t11_136_7_fixture_refresh`: every listed binary reported `0 failed`
  (26/26, 4/4, 4/4, 12/12, 11/11, 4/4, 9/9, 2/2, 5/5).
- `--test t11_131_8g_python_test_batch template_provenance`:
  `8 passed; 0 failed` (125 filtered out).
- `--test t11_131_8a_python_test_batch xcii708`: `6 passed; 0 failed`
  (98 filtered out).

Final native check lines:

```text
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
todo_lint: OK TODO.md=99286 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

## 8. Files changed in the working tree (no git write)

- `tools/bridge_cmul.ml` — generic kernel lemmas and shape-based recognition.
- `tests/bridge_cmul_quot_selftest.sh`,
  `tests/bridge_cmul_quot_selftest_driver.ml` — extended kernel checks and
  controls.
- `src/tools/arith_derive/state_transition.rs`, `tests/state_transition.rs`,
  `tests/t11_139_private_x86_fixtures.rs`,
  `research/dev-corpus/private-x86-t11_139/` — optional compositional lifting,
  tests and private fixture.
- `research/sealed/frozen.json` — native refreeze.
- `research/axis-a/construction-records/{arm.bignum_montsqr_p256_alt…,x86.bignum_cmul_p256…,x86.bignum_cmul_p256_alt…,x86.bignum_montsqr_p256_alt…,x86.bignum_tomont_p256…,x86.bignum_tomont_p256_alt…,x86.bignum_tomont_p384_alt…}.construction.json`
  and `research/axis-a/construction-records/hand-choices.csv` — evidence-digest
  ripple.
- `tests/fixtures/t11_131_7h/{xcii703.json,cli_refusals.json,xcii708_report.json}`,
  `tests/fixtures/t11_131_2b/generation_ed.csv`,
  `tests/fixtures/t11_136_7_refresh_sources/{generation_ed.csv,xcii708_report.json}`,
  `research/fixture-refresh-manifest.json`,
  `research/experiments/xcii708/{report.json,report.md}` — ripple/generated
  fixture updates through native tools and `fixture_refresh`.
- `research/receipts/t11_118_18-entrypoint-rehearsal.json` — two
  `frozen_sha256` fields.
- `research/receipts/t11_139_sbb_not_mask.md` and
  `research/receipts/t11_139_sbb_not_mask_measurements/` — this receipt and
  measurements.

## 9. Honest limits and non-claims

- `x86.bignum_cmul_p384_alt` is **not closed**: the exact SBB/NOT mask,
  complement-mask, double-negation and split/ushr atoms are eliminated, but
  4 carry-bitval atoms remain outside the mask family. No closure, coverage,
  admission or ledger change is claimed.
- The implementation agent ran targeted Rust tests and the two HOL kernel
  selftests; the orchestrator final full-suite pass is recorded in section 10.
- The new fixture is a synthetic private development routine under
  `research/dev-corpus/`; it is not a benchmark, reserve or held-out target.
- No protected query, sealed proof, held-out target or reserve budget was
  accessed, read, printed or spent. No Python was invoked for any command or
  edit.
- All measurement files are below 8 MiB; largest is
  `capture_p521_alt_console.out` at 794,451 bytes.

## 10. Orchestrator finalisation (2026-12-28)

The orchestrator recorded decision
`research/decisions/0047-sbb-not-mask-composition-and-refreeze.md`, moved
T11.139.39 from `TODO.md` to `research/todo-archive/T11.139.md`, and added the
T11.139.39 milestone to `README.md` and `CHANGELOG.md`. Those documentation and
queue provenance changes were followed by the native derived-output
regeneration chain (coordinates stored under
`research/receipts/t11_139_sbb_not_mask_measurements/finalize/`): the final
state passed every native `--check` (except the pre-existing
`template_provenance` census drift, which is not a cargo test), 23 targeted test
targets, `fixture_refresh --check` (`OK entries=12`), `receipt_lint` (0
offenders) and `todo_lint` (OK). Final full no-fail-fast Rust suite:

```text
tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline --no-fail-fast
`test result:` lines = 571; passed=4729 failed=0 ignored=9 measured=0
cap.sh: group=2848315 rc=0 sampled_group_peak_rss_kb=5233996 max_process_vmhwm_kb=5230900 elapsed_s=1253.078
```

`research/sealed/frozen.json` remains
`09eed65668b2eb2ee5a6d8098e97ce3adf5faadcb025878234f94813632f9899`
(`freeze_sealed_engine --verify` -> `verify=ok`), and release `emit`
`d703b3b4…` / `emit_x86` `2a6a5706…` are unchanged.
