# T11.139.20 — General SHLD and SBB-mask semantic relationships

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  revision `6d091972`.
- **Status:** working-tree draft; no git write operation was performed.
  Committing and pushing remain with the orchestrator. The two pre-existing
  untracked files (`Tekmerion 898 proof compiler roadmap.md`,
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
  were not read, added or modified.
- **Scope:** complete TODO item T11.139.20: generic exact kernel lemmas for
  arbitrary-shift SHLD/join-subword splitting and high-ones `word_or` masks;
  shape-only bridge recognition; certified immediate `shld`/`shrd` semantics
  in the Rust decoded state-transition calculus and lifter with fail-closed
  refusals; private positive and incorrect-control fixtures; kernel selftests;
  sequential CMUL re-emits/captures; native refreeze and digest ripple; and
  targeted validation.
- **Measurement directory:**
  `research/receipts/t11_139_shld_sbb_mask_measurements/` (largest file
  792,524 bytes; every file is below 8 MiB).
- **No protected or sealed target, query, answer, proof or ledger was read,
  probed, modified or spent.** Only public development objects under
  `.bench/s2n-bignum/x86/`, public development queries saved from earlier
  receipts, the pinned HOL Light development image, and repository sources and
  receipts were used. No held-out evaluation and no official evaluator was
  run. No Python command or `.py` edit was used.

## 0. Summary

- Added generic zero-hypothesis kernel lemmas at abstract width `N` for
  arbitrary-shift join-subword splitting (`CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`),
  with the previous half-width `CMQ_VAL_SUBWORD_JOIN_SPLIT` retained and proved
  from the general lemma, and for high-ones masks
  `word(2^N - 2^k) = word_not(word(2^k - 1))` plus the exact `word_or` value
  identities in both orientations and in the `word_not` complement form.
- Wired shape-only recognition into `cmr_q_linearise_word_ops` inside the
  production `CMR_QUOT_STANDALONE` block of `tools/bridge_cmul.ml`. General
  join-subword splits register both operand splits; high-ones `word_or`
  (constant or `word_not`-mask operand, either order) adds the exact row and
  registers the split on the data operand. No task, register, modulus or atom
  literal is inspected; no axiom, oracle, `CHEAT_TAC` or resource-cap change
  was added.
- Extended the kernel quotient selftest to `checks=96 failures=0` (the 59
  previously counted checks preserved; 37 added) and kept the certificate
  selftest at `checks=68 failures=0`.
- Added certified immediate `shld`/`shrd` double-shift semantics in
  `src/tools/arith_derive/state_transition.rs` (`DoubleShiftDirection`,
  `DoubleShiftEffect`, `TransitionRelation::DoubleShift`,
  `DecodedOperation::DoubleShift`, `SymbolicTerm::DoubleShift`,
  `decode_double_shift_step`) and wired it into the decoded transition path,
  the lifter (`StateEffectKind::DoubleShift`), the effect/flag models
  (`derive.rs`, `flags.rs`) and sequential boundary export. Register-shift
  counts, memory operands, mismatched widths, out-of-range/zero counts and
  malformed operands fail closed; the T11.139.39 `sbb r,r; not r` mask remains
  fail-closed on live-carry ambiguity.
- Added private fixtures:
  `research/dev-corpus/private-x86-t11_139_shld/shld_sbb_mask.{S,o,dis}` and
  the incorrect-control fixture `shld_reg_count.{S,o,dis}`, with
  `tests/t11_139_shld_sbb_fixtures.rs` and new tests in
  `tests/state_transition.rs`.
- Re-emitted and captured the CMUL rows sequentially on the updated bridge:
  - `x86.bignum_cmul_p521_alt`: refusal reduced from 9 atoms / 39 rows to
    **4 atoms / 43 rows** (the `word_subword (word_join ...)`, `word_or`
    high-ones mask, `mulhi_s37`, `mulhi_s42`, `mullo_s42` and `carry_s38`
    atoms are eliminated; two `word_ushr` atoms and two carry-bitval atoms
    remain). Not closed.
  - `x86.bignum_cmul_p384_alt` control: unchanged 4 atoms / 42 rows,
    byte-identical refusal line to the T11.139.39 baseline. Not closed.
  - `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt`: both
    `===CLOSED===` under the 4 GiB cap.
- Refroze `research/sealed/frozen.json` natively:
  `09eed656…` → `ae112db0…`, `verify=ok`; release `emit` `d703b3b4…` and
  `emit_x86` `2a6a5706…` unchanged; construction-source closure
  `3a9874b1…` → `13b41021…` (19 sources, only `tools/bridge_cmul.ml` moved).
- Propagated the native digest ripple: 7 construction records and
  `hand-choices.csv`, the two `t11_131_7h` fixture pins, the rehearsal JSON
  `frozen_sha256` fields (audit rc=0), the native `evidence_dimensions` CSV and
  `xcii708` report fixtures through `fixture_refresh` with written reasons, and
  the generated port-acceptance/parity matrices after the checked shell
  selftest line count moved. Targeted Rust tests pass.

## 1. Mathematical identities and kernel lemmas

For an `N`-bit word width `n = dimindex(:N)` and `0 <= k <= n`:

- **Arbitrary-shift SHLD/join-subword split**
  (`CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`):

  ```
  &(val(word_subword (word_join h l : (N tybit0)word) (k,n) : N word)) =
    &(2 EXP (n - k)) * &(val(word_subword h (0,k) : N word)) +
    &(val(word_ushr l k))
  ```

  proved from `VAL_WORD_SUBWORD_JOIN_FULL` by rewriting the low subword and
  right-shift values. `CMQ_VAL_SUBWORD_JOIN_SPLIT` retains its original
  half-width statement (`n = 2*k`) and is proved from the general lemma, so the
  two conclusions are identical at `k = n/2`.

- **High-ones mask**
  (`CMQ_WORD_HIGH_MASK`, `CMQ_VAL_WORD_HIGH_MASK`):

  ```
  word(2^n - 2^k) = word_not(word(2^k - 1))
  &(val(word_not(word(2^k - 1)))) = &(2^n - 2^k)
  ```

  The mask has its low `k` bits free and its high `n - k` bits set.

- **High-ones mask OR values** (`CMQ_VAL_WORD_OR_HIGH_MASK` and `_SYM`,
  `CMQ_VAL_WORD_OR_HIGH_MASK_NOT` and `_NOT_SYM`):

  ```
  &(val(word_or x (word(2^n - 2^k)))) =
    &(2^n - 2^k) + &(val(word_subword x (0,k)))
  ```

  with either operand order and with the constant mask written as
  `word_not(word(2^k - 1))`. The proof decomposes
  `word_or x (word_not(word(2^k - 1)))` into the disjoint low part
  `word_and x (word(2^k - 1))` and the high mask, applies
  `VAL_WORD_OR_DISJOINT`, and links the low part to
  `word_subword x (0,k)` with `CMQ_VAL_MASK_LOW_HALF_SYM`. Existing
  `CMQ_VAL_USHR_HI_INT`, `CMQ_VAL_SUBWORD_HI`, `CMQ_VAL_NONNEG` supply the
  exact split bounds.

Every lemma is proved with zero hypotheses and bounded kernel axiom stamps; no
axiom, oracle, `CHEAT_TAC`, task name, register, modulus or atom literal is
used.

## 2. Production bridge wiring (`tools/bridge_cmul.ml`)

Inside the existing `CMR_QUOT_STANDALONE` block:

- `cmr_q_elim_high_mask_exponent` recognises `2^N - 2^k` for `0 <= k <= N`;
  `cmr_q_elim_not_mask_exponent` recognises `2^k - 1` for the complement form
  (including `k = 0`); `cmr_q_word_not_const` recognises `word_not(word m)`.
- `or_mask_spec`, `or_mask_lemma` and `or_mask_row` select the correct
  zero-hypothesis lemma from operand shape and orientation. In both the atom
  pass and the word-equality (`word_eq_thms`) pass, a recognised
  `word_or x mask` adds the exact row linking it to
  `word_subword x (0,k)` and calls `register_split x k`.
- The join-subword recogniser in both the atom pass and
  `handle_join_subword` now accepts any `k <= dimindex(:N)` (not only
  `2*k = dimindex(:N)`), uses `CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`, and registers
  splits on both `h` and `l`.
- Rows are deduplicated by conclusion (`add_row`), splits by `(word, k)`
  (`register_split`); existing mask/join/shift recognition is unchanged.
- No standalone alternative solve path or target literal was added; no change
  was made to `tools/bridge_fwd_mont.ml`.

## 3. Kernel tests and fixtures

Commands (all under `tools/cap.sh`, one at a time; exact outputs):

```text
tools/cap.sh --timeout 300 2G -- bash tests/bridge_cmul_quot_selftest.sh
cap.sh: preflight memory available_gb=69 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=96 failures=0)
cap.sh: group=3379042 rc=0 sampled_group_peak_rss_kb=272016 max_process_vmhwm_kb=238232 elapsed_s=64.184

tools/cap.sh --timeout 300 4G -- bash tests/bridge_cmul_cert_selftest.sh
cap.sh: preflight memory available_gb=70 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=68 failures=0)
cap.sh: group=3373702 rc=0 sampled_group_peak_rss_kb=260332 max_process_vmhwm_kb=226544 elapsed_s=63.229
```

The driver adds positive exact-row checks at widths 16/32/64 for join splits
(including `k=9` at width 64 and `k=55` at width 64), reduction of the general
lemma to the old half-width lemma at widths 16/32/64, high-ones masks in both
orientations at widths 16/32/64 (including `k=9` at 64), complement-form
`word_not` masks, exact split-row connectivity and tight split bounds. Negative
controls check wrong-shift exponents are not emitted, out-of-width high-mask
exponents are rejected, and non-join subwords, non-mask `word_or` operands and
non-high-mask integer constants produce no rows or bounds. The previously
counted 59 checks are preserved; 37 checks were added.

Private fixture hashes:

```text
1400f419d35abddb3405fa4cd3e871d185c4ecbec416075adcb2f6b361aa2cff  shld_sbb_mask.S
7b356836141e0770fd6c80a97c080c17d482225a980c88c9b30c9500aca3f2d5  shld_sbb_mask.o
8da76cf63028ee11f7251c7001c8f8c29adce76ff8736fe4764c72185a8ff5bd  shld_sbb_mask.dis
466ae6bc3f441af5b94d2c837d028551f59437a19327ff5c6ac12d8b6092d74a  shld_reg_count.S
943750fa9b535ab6c46ccc744b9b9e331e39af12ce407eef9ca0565452fe9532  shld_reg_count.o
f2e885160142f6af4f00718ea3c0e122c477cfd71e6a84f5357009ca61dbe0b3  shld_reg_count.dis
```

## 4. Certified `shld`/`shrd` semantics in Rust

`src/tools/arith_derive/state_transition.rs`:

- `DoubleShiftDirection` (`Left`/`Right`) and `DoubleShiftEffect` record the
  canonical destination/source, direction, exact width (`16`, `32` or `64`) and
  immediate count.
- `decode_double_shift_step` accepts only Intel-order
  `shld/shrd dst, src, imm` with matching 16/32/64-bit general registers and an
  immediate count in `1..width`. It refuses fail-closed:
  - wrong operand count or unparseable operand → `AmbiguousOperand`;
  - memory operands → `UnsupportedSemantics`;
  - reg-reg width mismatch or 8-bit/other width → `UnsupportedSemantics`;
  - register shift count (`cl` or any general register spelling) →
    `UnsupportedSemantics` with a register-count detail;
  - zero or `>= width` count → `UnsupportedSemantics`.
- `TransitionRelation::DoubleShift` preserves exact width/count/direction,
  frames every other atom, records carry/flag writes and both
  `RegisterReadWrite` and `FlagOrCarry` obligations; `SymbolicTerm::DoubleShift`
  keeps the old destination and source terms with direction/width/count, and
  the carry state is a transition-indexed `CarryOut` of kind `shld`/`shrd`.
  The single-step and composed decoders both route through this relation.
- The previous `sbb r,r; not r` complement-mask relationship is untouched and
  still refuses live-carry ambiguity and non-self `sbb`/standalone `not`.

`src/tools/arith_derive/lift.rs`, `sequential.rs`, `mod.rs`:

- `StateEffectKind::DoubleShift` records direction/width/count plus SSA
  target/source/destination symbols; `lift_body_events` uses the shared
  `decode_double_shift_step` and refuses malformed double shifts as
  `LiftRefusal::UnsupportedShape`. `classify_unmodelled` and
  `writes_first_operand` also recognise `shld`/`shrd`, and sequential boundary
  export includes a double-shift destination.

`src/tools/derive.rs` and `src/tools/arith_derive/flags.rs`:

- `instruction_effects` models `shld`/`shrd` as writing the destination and
  flags with no memory/control-flow effect (width suffix stripping included).
- `x86_flag_model` models `shld`/`shrd` with `SHIFT_WRITES` (CF defined written,
  OF undefined, SF/ZF/PF written, AF undefined, no carry-in).

Tests added/updated:

- `tests/state_transition.rs`: two new tests
  (`shld_shrd_immediate_double_shifts_compose_with_exact_width_and_flags`,
  `double_shift_refuses_bad_forms_and_sbb_mask_stays_fail_closed`), covering
  64-bit count 9/55, 16/32-bit forms, symbolic state, obligations, decoded
  flag model, zero/out-of-width counts, width mismatch, 8-bit width, register
  count, memory/immediate source, unknown source token, malformed operand
  counts, and preservation of the live-carry `sbb r,r; not r` refusal.
- `tests/t11_139_shld_sbb_fixtures.rs`: the positive fixture composes two
  `shld` shifts and the `sbb r,r; not r` mask with exact effects; the
  incorrect-control fixture asserts the `cl` register count is refused in the
  transition calculus and lifter.

## 5. Kernel validation and transfer

All emissions used `target/release/emit_x86 --mode answer --out ...` under
`tools/cap.sh --timeout 60 2G` (exit `rc=0`, about 0.21 s each). Captures used
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh`
with the recorded public objects/queries, one at a time; free-memory receipts
are saved alongside the outputs.

### 5.1 `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`

- Object `.bench/s2n-bignum/x86/p521/bignum_cmul_p521_alt.o` SHA-256
  `84d733c964a4d078eec5bca3810db11a930b5e721a3fc9de89eb6065269ede51`;
  query `research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p521_alt.txt`
  SHA-256 `906fddf0f542107e0c030734d03d8388b0f751dfde70818cd0c23ddd81de007d`.
- Re-emitted tactic `cmul_p521_alt_emitted.tactic`, 518,945 bytes, SHA-256
  `5f68628bd3b0e69aa4140ee70bd6b010d47e7007da0633bf58f50a8688bf45d9`
  (`emit_p521_alt.out`, `emitted_p521_alt_sha256.txt`).
- Capture under 2 GiB. Inner cap line:
  `cap.sh: group=3342929 rc=0 sampled_group_peak_rss_kb=406672 max_process_vmhwm_kb=425856 elapsed_s=60.522`.
  Outer cap line:
  `cap.sh: group=3340852 rc=0 sampled_group_peak_rss_kb=505748 max_process_vmhwm_kb=467336 elapsed_s=76.323`.
- Outcome: tactic refusal, not closed. Baseline was 9 residual atoms / 39 rows;
  the updated bridge leaves **4 residual atoms / 43 rows**. Exact
  `refusal_p521_alt.txt` line:

```text
ANSWER_EXCEPTION: Failure("CMR_REAL: cannot force residual quotient atoms count=4 bad=[&(bitval carry_s60) coeff=-1; &(val (word_ushr sum_s45 9)) coeff=18446744073709551616; &(val (word_ushr sum_s77 9)) coeff=6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057152; &(bitval carry_s77) coeff=247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136] free=[&(val a_0), &(val a_1), &(val a_2), &(val a_3), &(val a_4), &(val a_5), &(val a_6), &(val a_7), &(val a_8)] rows=43")
```

Full console: `capture_p521_alt_console.out` (792,524 bytes). Eliminated from
the baseline residual: `mulhi_s37`, `mulhi_s42`, `mullo_s42`, the
`word_subword (word_join …)` atom, `carry_s38`, and the high-ones
`word_or` atom; one new `word_ushr sum_s45 9` split atom appears. The remaining
four atoms are carry bitvals and right shifts outside these relationships.

### 5.2 `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` (control)

- Object SHA-256
  `8f1d9588dcec57d4fdffb628ad33ac0aa9058401fdd4e0eb69f8ef0797226b7e`;
  query SHA-256
  `91d0130bf3c69edfc87ca070a13e4526c0dadb217f8d1645b280094dd3827888`.
- Re-emitted tactic 518,939 bytes, SHA-256
  `c7b1455edbb250e9cdf9831e985e801f36676437dc45731d22d09af50351c44d`.
- Capture under 2 GiB: inner `cap.sh: group=3352158 rc=0
  sampled_group_peak_rss_kb=397528 max_process_vmhwm_kb=397528 elapsed_s=61.569`;
  outer `cap.sh: group=3350767 rc=0 sampled_group_peak_rss_kb=490816
  max_process_vmhwm_kb=467376 elapsed_s=77.387`.
- Outcome: unchanged refusal `count=4`, `rows=42`; `cmp
  refusal_p384_alt.txt research/receipts/t11_139_sbb_not_mask_measurements/refusal_p384_alt.txt`
  succeeds (byte-identical). Full console: `capture_p384_alt_console.out`
  (791,583 bytes).

### 5.3 `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt`

- `x86.bignum_cmul_p256`: object SHA-256
  `b316e5eb453989728fe801bd267f38dc9bd46b1fb332173d83407bdb6a729ca3`;
  query SHA-256
  `2b1ca318fcf73c51972312b35083a96a4c0a6ce8b8ef0eae02b3d52632764cb9`;
  emitted tactic 518,901 bytes, SHA-256
  `9f1bc5eb5531e1c239d504be3a8993b5e61cf5e89ddc941aa14fb1cf2fb8a282`.
  Capture under 4 GiB: inner `cap.sh: group=3360058 rc=0
  sampled_group_peak_rss_kb=392708 max_process_vmhwm_kb=392708 elapsed_s=61.940`;
  outer `cap.sh: group=3358671 rc=0 sampled_group_peak_rss_kb=490684
  max_process_vmhwm_kb=467336 elapsed_s=77.817`; `===CLOSED===` emitted.
- `x86.bignum_cmul_p256_alt`: object SHA-256
  `b8ea891ec88908362f7b25a552a4ee75c7e592dd4c7768fd37c460d8b934a86d`;
  query SHA-256
  `b1da8ca1cbd48791f0c1c766f79793e031f4b93f1dd47a1d7264c053a317bb9b`;
  emitted tactic 518,921 bytes, SHA-256
  `a2d4b7ac9dde002aa1c769de8ffedaa8f9565ad1e1ddd6ff45213734691c3cfb`.
  Capture under 4 GiB: inner `cap.sh: group=3367706 rc=0
  sampled_group_peak_rss_kb=411196 max_process_vmhwm_kb=411196 elapsed_s=70.068`;
  outer `cap.sh: group=3365580 rc=0 sampled_group_peak_rss_kb=531892
  max_process_vmhwm_kb=467404 elapsed_s=85.779`; `===CLOSED===` emitted.

## 6. Native refreeze and digest ripple

### 6.1 Refreeze

```text
tools/cap.sh --timeout 120 2G -- target/debug/freeze_sealed_engine --out research/sealed/frozen.json
cap.sh: preflight memory available_gb=69 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3384418 rc=0 sampled_group_peak_rss_kb=5976 max_process_vmhwm_kb=17780 elapsed_s=0.109

target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
```

- Frozen document SHA-256:
  `09eed65668b2eb2ee5a6d8098e97ce3adf5faadcb025878234f94813632f9899`
  → `ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6`
  (`verify=ok`).
- Release `emit` `d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f`
  and `emit_x86` `2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163`
  are unchanged.
- Constructor closure: `3a9874b1af8ca69a130f62e1adff2a53b40ad107d54549bcc63c88f3333dbbc2`
  → `13b4102152a1857f41dfb47654358892d0eb57e1178bfee41411847c55b6c575`;
  count 19 unchanged; `tools/bridge_cmul.ml`
  `355788bd120cb61fa74cc44cfd5d01b775bb2e8e349e4e267ca0d55c2dab6998`
  (158,466 bytes) → `57655a1d87a42a763f8e5b8ad905338f7856c4bbd23cb9b279f8d4af10e0ca59`
  (169,521 bytes).

### 6.2 Ripple

1. Native
   `target/debug/template_provenance --root . --refresh-evidence research/sealed/frozen.json`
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
   changed in each record. Native
   `target/debug/template_provenance --root . --write` reported
   `records updated=0` and left the generated template-provenance files
   unchanged.
2. Fixture digest pins updated: `tests/fixtures/t11_131_7h/xcii703.json`
   (`frozen_json_sha256`) and `tests/fixtures/t11_131_7h/cli_refusals.json`
   (the live-digest prefix of the three expected refusal stderr strings).
3. `research/receipts/t11_118_18-entrypoint-rehearsal.json`: native
   `reserve_entrypoint_reachability rehearse --root .` was rerun for both
   private development witnesses (`research/dev-corpus/tomont-real/` p384 and
   p521, both `returncode=0`); only the two `frozen_sha256` fields changed.
   Native `reserve_entrypoint_reachability audit --root .` exits 0 with
   `eligible=1`, `protected_targets_probed=false`, `reserve_spend_applied=false`.
4. `tests/fixtures/t11_131_2b/generation_ed.csv` was regenerated from native
   `target/debug/evidence_dimensions --historical-audit` after the frozen and
   source-identity ripple. Its keys CSV is byte-identical to
   `tests/fixtures/t11_131_2b/generation_keys.csv`; the CSV still has header +
   286 data rows (287 lines), and 240 data rows changed (measured emitter-source
   identity and refreshed construction-record evidence digests). Refreshed
   through native
   `target/debug/fixture_refresh --root . --manifest research/fixture-refresh-manifest.json --apply`
   with the written reason in `research/fixture-refresh-manifest.json`.
5. `research/experiments/xcii708/report.{json,md}` was regenerated natively by
   `target/debug/experiment_xcii708_report` after the Rust source changes; the
   corresponding fixture `tests/fixtures/t11_131_7h/xcii708_report.json` and
   its source snapshot were refreshed through `fixture_refresh` with a written
   reason.
6. Because the extended `tests/bridge_cmul_quot_selftest.sh` moved the
   checked Python-runtime-gate line count `12925 -> 12932`, the native
   `target/debug/port_acceptance --root . --write` and
   `target/debug/port_parity --root . --write` regenerated
   `research/rust-port-acceptance-matrix.json` and
   `research/receipts/t11_131_9-parity-matrix.json`; both `--check` commands
   then print `PORT_ACCEPTANCE_CHECK_OK` and `PORT_PARITY_CHECK_OK`.
7. `fixture_refresh --check` after the apply prints
   `fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json`.

## 7. Targeted validation results

All Rust commands used `tools/cap_cargo.sh --timeout 1800 16G -- cargo test
--offline ...` with `free -g` saved before each run:

- `--test state_transition --test t11_139_shld_sbb_fixtures`:
  `6 passed; 0 failed` and `2 passed; 0 failed`.
- Targeted freeze/code/fixture batch
  `--test state_transition --test t11_139_shld_sbb_fixtures --test t11_139_private_x86_fixtures --test t11_139_25_freeze_completeness --test xcii228_sealed_freeze --test t11_131_7h_experiments_batch3 --test t11_131_2b_evidence_dimensions --test t11_118_18_entrypoint_reachability --test evidence_lifecycle --test t11_136_7_fixture_refresh --test tools_derive --test tools_arith_derive`:
  every target reported `0 failed` (`26/26`, `6/6`, `4/4`, `12/12`, `11/11`,
  `4/4`, `9/9`, `2/2`, `2/2`, `186/186`, `34/34`, `5/5`).
- `--test t11_131_8g_python_test_batch template_provenance`:
  `8 passed; 0 failed` (125 filtered out).
- `--test t11_131_8a_python_test_batch xcii708`: `6 passed; 0 failed`
  (98 filtered out).
- Additional affected-tool batch (`t11_120_dev_row_freeze_census`,
  `t11_131_6f_template_provenance_sealed_reports`,
  `t11_131_7a_arithmetic_experiment_tools`,
  `t11_131_7b_report_benchmark_tools`, `t11_131_9_port_parity`): all `0 failed`
  after the native port-matrix regeneration (`3/3`, `5/5`, `9/9`, `5/5`, `2/2`).

Final native check lines:

```text
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162800 markdown_bytes=56278
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1026034 markdown_bytes=70569
```

## 8. Files changed in the working tree (no git write)

- `tools/bridge_cmul.ml` — general join-subword and high-ones mask lemmas,
  shape-only recognition.
- `tests/bridge_cmul_quot_selftest.sh`,
  `tests/bridge_cmul_quot_selftest_driver.ml` — extended kernel checks.
- `src/tools/arith_derive/{state_transition.rs,lift.rs,sequential.rs,mod.rs,flags.rs}`,
  `src/tools/derive.rs`, `tests/state_transition.rs`,
  `tests/t11_139_shld_sbb_fixtures.rs`,
  `research/dev-corpus/private-x86-t11_139_shld/` — certified double-shift
  semantics, tests and private fixtures.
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
- `research/rust-port-acceptance-matrix.json`,
  `research/receipts/t11_131_9-parity-matrix.json` — native generated matrix
  refresh after the checked shell selftest line count moved.
- `research/receipts/t11_139_shld_sbb_mask.md` and
  `research/receipts/t11_139_shld_sbb_mask_measurements/` — this receipt and
  measurements.

No decision, README, TODO, CHANGELOG or historical prose receipt was edited.

## 9. Honest limits and non-claims

- `x86.bignum_cmul_p521_alt` is **not closed**: the join-subword and high-ones
  mask atoms are eliminated, leaving 4 carry/right-shift atoms. No closure,
  coverage, admission or ledger change is claimed.
- `x86.bignum_cmul_p384_alt` remains unchanged at 4 atoms / 42 rows; only the
  two p256 rows are closed.
- The shld/shrd relation is scoped to immediate counts in `1..width` on
  matching 16/32/64-bit general registers; register counts, memory operands and
  out-of-range counts are refused rather than modelled.
- The pre-existing quotient selftest driver phrase for `le_pred_lt` still
  raises the same top-level HOL exception as at HEAD (it is not an `Error:`
  line and not a new failure); the 59 previously counted checks are preserved
  and the extended total is 96 checks with 0 failures.
- Full-suite and documentation/queue refresh remain for the orchestrator; only
  the targeted tests and native generated artifacts listed above were rerun.
- No protected query, sealed proof, held-out target or reserve budget was
  accessed, read, printed or spent. No Python was invoked for any command or
  edit.
- All new measurement and fixture files are below 8 MiB; largest new file is
  `capture_p521_alt_console.out` at 792,524 bytes.

## 10. Orchestrator finalisation

- Orchestrator verified the tree before documentation: `research/sealed/frozen.json`
  SHA-256 `ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6`,
  `target/debug/freeze_sealed_engine --verify` → `verify=ok`,
  `tools/bridge_cmul.ml` SHA-256 `57655a1d…` (169,521 bytes), no protected
  query, sealed outcome evidence or coverage/admission ledger touched.
- Recorded decision
  `research/decisions/0048-shld-high-mask-and-refreeze.md`; moved T11.139.20
  from `TODO.md` to `research/todo-archive/T11.139.md`; updated `README.md`
  and `CHANGELOG.md` with the T11.139.20 milestone.
- Ran the native derived-output regeneration chain and fixture refresh for the
  documentation/queue movement, then the full no-fail-fast Rust suite; outputs
  are under `research/receipts/t11_139_shld_sbb_mask_measurements/finalize/`
  with `summary.txt` (verbatim command results recorded there).
- Final measured results: `free -g` 67 GiB available before the chain and the
  suite; `marginal_cost` wrote `research/axis-a/marginal-cost.json`
  (528,972 B, sha256 `7fda0a68…`); `lifecycle_perf_receipt` runs=3 stages=10
  (sha256 `6b906aed…`); `performance_ambitions_report` json 98,738 B sha256
  `d8474b26…`, md 45,402 B sha256 `5178f409…`; `memory_ledger` ledger sha256
  `6a7a3467…` (7,932,725 B, 5 workloads); `fixture_refresh --apply`
  `applied entries=12 updated=0 unchanged=12`, `--check` `OK entries=12`.
  All 26 targeted test targets passed with 0 failed (new
  `t11_139_shld_sbb_fixtures` 2/2, `state_transition` 6/6). The full suite
  `tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline --no-fail-fast`
  returned rc=0 with 572 `test result:` lines, 4,733 passed, 0 failed,
  9 ignored, 0 measured (output 560,884 B; cap stderr
  `group=3647773 rc=0 sampled_group_peak_rss_kb=8060488
  max_process_vmhwm_kb=8057752 elapsed_s=1294.663`).
- Post-suite checks: `research/sealed/frozen.json` still `ae112db0…`,
  `freeze_sealed_engine --verify` `verify=ok`, `receipt_lint` 0 offenders,
  `todo_lint` OK (`TODO.md=98610 bytes`). No file written or modified by the
  finalisation exceeds 8,388,608 bytes (largest modified tracked file
  `research/axis-a/mathematical-memory-ledger.json` 7,932,725 B).
- No mathematical engine, freeze artifact, resource cap, registered stopping
  rule or protected evaluation boundary was modified by the finalisation.
