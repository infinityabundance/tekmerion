# T11.118.13 — review tidy: general-base `weighted_wordlist`, real 2+4->6 composition, hand-supplied provenance, discovery experiment

- **Task:** `T11.118.13` (P1), 2026-12-23 review tidy asks.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `d8c1a561`.
- **Scope:** the four review tidy asks for the width-parametric Montgomery
  helper lemmas: (1) general-base `WEIGHTED_WORDLIST_WIDTH` and explicit
  applicability/32-bit-half handling; (2) real width-2 + width-4 -> width-6
  composition in HOL; (3) hand-supplied statement provenance under decision
  0038; (4) a concrete discovery experiment that hides the hand-supplied
  lemmas and reports the honest result of generalising the engine's own
  certificates. **Not on the verdict path.** No Python, no protected/sealed
  path, no OCaml bridge file (`tools/bridge*.ml`), no Cargo manifest, no new
  dependency, no commit or push. This task did not edit any `.py` file.

## 1. What changed

| path | change |
|---|---|
| `research/dev-corpus/shared/mont_width_lemmas.ml` | provenance header and per-statement `HAND-SUPPLIED STATEMENT (decision 0038; proof new)` labels on all ten; `WEIGHTED_WORDLIST_WIDTH` is now the general-base fold `weighted_sum B ws = bignum_of_wordlist_at B ws`; new `WEIGHTED_WORDLIST_64_SPECIALIZATION` and `WEIGHTED_WORDLIST_32_HALVES` (`word_subword` 32-bit halves); new `EXP_6_EQ_2_4`, `NSUM_LT_SPLIT`, `NSUM_SPLIT_2_4`, `ADD_COMPOSITION_ALGEBRA`; new real cases `TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6`, `TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT`, `TELESCOPE_ADD_REAL_2_4_6` |
| `research/dev-corpus/mont/mont_width_lemmas_check.ml` | prints `origin=hand-supplied-decision-0038` for the ten and `origin=new-tidy-proof` for the five tidy theorems; checks all have `hyps=0` and mask `[1,2,3]`; emits `===MONT_WIDTH_LEMMAS_OK (count=10)===` and `===MONT_WIDTH_TIDY_OK (count=5)===` |
| `research/dev-corpus/mont/run_mont_width_lemmas_check.sh` | fails closed unless both markers are present |
| `src/tools/width_parametric.rs` | corrected `WeightedWordlist` generic statement to `bignum_of_wordlist_at(B, xs)`; added `LEMMA_PROVENANCE`, `WEIGHTED_WORDLIST_GENERALITY_NOTE`, `run_discovery_experiment`, `discovery_experiment_json`; report carries provenance/generality/discovery fields |
| `src/bin/width_parametric.rs` | new `--discovery` flag |
| `tests/t11_118_13_width_parametric.rs` | updated static guard for the five tidy bindings/provenance/general fold; new `discovery_experiment_hides_hand_lemmas_and_reports_honest_negative`; 8 integration tests |
| `research/decisions/0038-construction-boundary-and-discovered-level.md` | section 6 now labels the ten HOL statements as hand-supplied statements under decision 0038, records the general-base/32-bit-half applicability, real composition cases and honest negative discovery result |
| `research/receipts/t11_118_13_hol_width_lemmas.md`, `research/receipts/t11_118_13_width_parametric.md` | tidy pointers/corrections |
| `TODO.md`, `research/todo-index.*` | T11.118.13 progress updated and index regenerated; TODO.md shortened from 99,999 to 99,745 bytes |
| `research/receipts/t11_118_13_measurements/` | raw tidy HOL report/cap log, test logs, discovery JSON and CLI log |

No `.py`, `tools/bridge*.ml`, `Cargo.toml`, `Cargo.lock` or protected/sealed
path was changed. No new axiom, no HOL Light rebuild, no trusted-base change.

## 2. Tidy ask 1 — `WEIGHTED_WORDLIST_WIDTH` generality and the exact difference

`WEIGHTED_WORDLIST_WIDTH` is now proved in HOL for an arbitrary base `B`:

```text
forall B ws. weighted_sum B ws = bignum_of_wordlist_at B ws
```

with `bignum_of_wordlist_at` defined by the same two list-fold equations as
the prelude's `bignum_of_wordlist` but with the base as a parameter.

The exact applicability/mismatch is recorded rather than hidden: the prelude
constant `bignum_of_wordlist` is **definitionally** base `2 EXP 64`
(`bignum_of_wordlist (CONS h t) = val h + 2 EXP 64 * bignum_of_wordlist t`),
so the literal equality `weighted_sum B xs = bignum_of_wordlist xs` is false
for `B =/= 2 EXP 64` (for example `xs = [word 1]`, `B = 2` gives `2` versus
`2 EXP 64`). The general-base theorem therefore uses the generalized fold;
at `B = 2 EXP 64` it specializes exactly to the old statement
(`WEIGHTED_WORDLIST_64_SPECIALIZATION`):

```text
forall ws. weighted_sum (2 EXP 64) ws = bignum_of_wordlist ws
```

32-bit halves: words are 64-bit; halves come from `word_subword`. The new
HOL theorem `WEIGHTED_WORDLIST_32_HALVES` proves the base-`2 EXP 32` instance
for the low and high 32-bit subwords of an `int64` word:

```text
forall w.
    weighted_sum (2 EXP 32) [word_subword w (0,32); word_subword w (32,32)] =
    val w
```

This establishes exactly the 32-bit-half applicability claimed; it does not
claim the false literal equality to `bignum_of_wordlist` at other bases.

## 3. Tidy ask 2 — real composition case joining widths 2 and 4 into 6

The new real HOL cases are:

- `TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6`: the abstract add-composition lemma
  instantiated with actual powers `P1 = B EXP 2`, `P2 = B EXP 4`,
  `Ptot = B EXP 6`, using `B EXP 6 = (B EXP 2) * (B EXP 4)`.
- `TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT`: the product-composition lemma
  instantiated with the actual width-2 block shift `P = B EXP 2`.
- `TELESCOPE_ADD_REAL_2_4_6`: real width-2 and width-4 `telescope_add` local
  blocks (the second on shifted functions) derived from `TELESCOPE_ADD_WIDTH`
  at `n = 2` and `n = 4`, multiplied/combined by exact natural-number algebra
  and the `NSUM_SPLIT_2_4` split, yielding the actual width-6 boundary:

```text
forall B v u c.
    (forall i. i < 2 ==> v i + B * c (i + 1) = u i + c i) /\
    (forall j. j < 4 ==> v (j + 2) + B * c (j + 3) = u (j + 2) + c (j + 2))
    ==> nsum {i | i < 6} (\i. B EXP i * v i) + B EXP 6 * c 6 =
        nsum {i | i < 6} (\i. B EXP i * u i) + c 0
```

All three are new proofs (`origin=new-tidy-proof`), not changes to the ten
hand-supplied statements.

## 4. Tidy ask 3 — hand-supplied statement provenance

Each of the ten statements now carries `HAND-SUPPLIED STATEMENT (decision
0038; proof new)` in `mont_width_lemmas.ml`, the file header labels all ten,
`mont_width_lemmas_check.ml` prints `origin=hand-supplied-decision-0038` on
each of the ten report rows, and decision 0038 section 6 records that the
proofs are new but the statements were not engine-discovered. The Rust
report exposes `LEMMA_PROVENANCE`.

## 5. Tidy ask 4 — discovery experiment (honest negative result)

`run_discovery_experiment()` in `src/tools/width_parametric.rs` is invoked by
`width_parametric --discovery` and included in the operation report. It never
calls `build_generic_lemmas` or `build_generic_composition_lemmas`; it uses
only the engine's own verified certificates from
`theory_exploration::collect_certificates` (widths 2..9, ADD-carry and
weighted-scalar families), then `anti_unify_certificates`,
`derive_conjecture` and `build_telescope_lemma`.

Verbatim key fields from `research/receipts/t11_118_13_measurements/discovery_experiment.json`:

```json
{
  "engine_anti_unified_instances": 16,
  "engine_certificates_collected": 16,
  "engine_certificates_verified": true,
  "engine_checker": "src/tools/theory_exploration.rs::check_generic_induction_conjecture",
  "engine_conjecture_id": "conjecture-weighted-carry-telescope-v1",
  "engine_induction_base_verified": true,
  "engine_induction_step_verified": true,
  "engine_lemma_id": "weighted_carry_telescope",
  "engine_row_pattern": "eq(plus(mul(?v0,a_i),b_i,k_i),plus(r_i,mul(B=10,k_{i+1})))",
  "engine_target_pattern": "telescope(weighted_sum(?v0,A),D,R,k0,pow(B=10,?v1),kn)",
  "engine_widths": [2, 3, 4, 5, 6, 7, 8, 9],
  "exact_statement_matches": 0,
  "hand_supplied_lemmas_hidden": true,
  "hand_supplied_statement_count": 10,
  "matched_ids": [],
  "schema_adjacent_ids": ["telescope_add"],
  "honest_label": "native exact certificate anti-unification and generic induction in theory_exploration; not a HOL Light kernel proof; honest negative discovery result"
}
```

Per-statement result: **0/10 exact matches**. `telescope_add` is
schema-adjacent only (`exact_match: false`, `schema_adjacent: true`) because
the engine's weighted-carry row keeps the base literal `B=10` and uses the
opposite carry orientation; the other nine statements (wordlist fold, ordered
bound, branch select, product telescope, integer algebra, `T<t2P` inequality,
list reassociation, and both composition lemmas) are not generated by the
engine's certificate pipeline. Exact gap recorded verbatim in the JSON
(`exact_gap`): one weighted-carry telescope lemma from anti-unification of
widths 2..9; no generator for the other families; the engine conjecture is
prose rather than a typed AST; `instruction_corpus` generates instruction
programs, not arithmetic lemma certificates, so it was not used. No discovery
is faked and no HOL kernel discovery is claimed. The mod-p solve may make
these hand-supplied lemmas less necessary; this negative result is reported
next to the positive mathematical checks.

**Review note (2026-12-23).** The 0/10 result was obtained because the engine
learned from small base-10/constructed examples (widths 2..9 ADD-carry and
weighted-scalar certificates) rather than from real elimination certificates.
Follow-up ask recorded in `TODO.md` (T11.118.13): feed the engine the real
22-multiplier certificate from the saved `tomont_p384` dump and other real
certificates before judging lemma discovery. No discovery claim is made.

## 6. HOL check — commands, preflight and verbatim report

Preflight (`hol_tidy_free.txt`) immediately before the final run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          28          90           0           6          96
Swap:            125         101          23
```

Command (runner invokes each compile/link/run through `tools/cap.sh
--timeout 900 16G`):

```sh
research/dev-corpus/mont/run_mont_width_lemmas_check.sh .bench/t11_118_13/mont_width_lemmas_tidy
```

Cap wrapper lines verbatim (`hol_width_lemmas_tidy_cap.txt`):

```text
cap.sh: preflight memory available_gb=96 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2221011 rc=0 sampled_group_peak_rss_kb=13240 max_process_vmhwm_kb=13240 elapsed_s=0.425
cap.sh: preflight memory available_gb=96 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2221193 rc=0 sampled_group_peak_rss_kb=27632 max_process_vmhwm_kb=13320 elapsed_s=0.153
cap.sh: preflight memory available_gb=96 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2221314 rc=0 sampled_group_peak_rss_kb=28896 max_process_vmhwm_kb=22888 elapsed_s=0.239
cap.sh: preflight memory available_gb=96 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2221435 rc=0 sampled_group_peak_rss_kb=158516 max_process_vmhwm_kb=158516 elapsed_s=30.764
```

Verbatim report block (`hol_width_lemmas_tidy_report.txt`; check.log sha256
`e8b1f5659bbaae47180a8a0f4baec68b5d8987635bc53e7fe9a70deee10e4851`,
proof file sha256
`faccadf07330af1ff0ca891a8e16ab2f88b4e53876a145bccad765e65a9e79ff`):

```text
WEIGHTED_WORDLIST_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall B ws. weighted_sum B ws = bignum_of_wordlist_at B ws
SUM_WORD_LT_R_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall B ws.
    1 < B /\ (forall w. MEM w ws ==> val w < B)
    ==> weighted_sum B ws < B EXP LENGTH ws
SELECT_SUM_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall B sel branch n.
    (forall i. i < n ==> sel i = branch i)
    ==> nsum {i | i < n} (\i. B EXP i * sel i) =
        nsum {i | i < n} (\i. B EXP i * branch i)
TELESCOPE_ADD_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall B v u c n.
    (forall i. i < n ==> v i + B * c (i + 1) = u i + c i)
    ==> nsum {i | i < n} (\i. B EXP i * v i) + B EXP n * c n =
        nsum {i | i < n} (\i. B EXP i * u i) + c 0
TELESCOPE_PROD_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall B c h l q n.
    (forall i. i < n ==> B * h i + l i = c * q i)
    ==> B * nsum {i | i < n} (\i. B EXP i * h i) +
        nsum {i | i < n} (\i. B EXP i * l i) =
        c * nsum {i | i < n} (\i. B EXP i * q i)
EQ_TO_MONT_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall R C P B AB Q Tv H L.
    P = R - C /\ AB + R * Q = R * Tv + B * H + L /\ B * H + L = C * Q
    ==> AB + P * Q = R * Tv
T_LT_2P_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall R P Q AB Tv.
    0 < R /\ 0 < P /\ Q < R /\ AB <= R * P /\ AB + P * Q = R * Tv
    ==> Tv < 2 * P
TV_REASSOC_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall xs b. right_nested_sum xs b = left_sum xs + b
TELESCOPE_ADD_COMPOSITION_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall c A1 D1v k0 R1 P1 A2 D2v kmid R2 P2 kend Ptot.
    c * A1 + D1v + k0 = R1 + P1 * kmid /\
    c * A2 + D2v + kmid = R2 + P2 * kend /\
    Ptot = P1 * P2
    ==> c * (A1 + P1 * A2) + (D1v + P1 * D2v) + k0 =
        (R1 + P1 * R2) + Ptot * kend
TELESCOPE_PROD_COMPOSITION_WIDTH hyps=0 mask=[1,2,3] origin=hand-supplied-decision-0038 statement=forall B c P SH1 SL1 SQ1 SH2 SL2 SQ2 SHt SLt SQt.
    B * SH1 + SL1 = c * SQ1 /\
    B * SH2 + SL2 = c * SQ2 /\
    SHt = SH1 + P * SH2 /\
    SLt = SL1 + P * SL2 /\
    SQt = SQ1 + P * SQ2
    ==> B * SHt + SLt = c * SQt
WEIGHTED_WORDLIST_64_SPECIALIZATION hyps=0 mask=[1,2,3] origin=new-tidy-proof statement=forall ws. weighted_sum (2 EXP 64) ws = bignum_of_wordlist ws
WEIGHTED_WORDLIST_32_HALVES hyps=0 mask=[1,2,3] origin=new-tidy-proof statement=forall w.
    weighted_sum (2 EXP 32) [word_subword w (0,32); word_subword w (32,32)] =
    val w
TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6 hyps=0 mask=[1,2,3] origin=new-tidy-proof statement=forall B c A1 D1v k0 R1 kmid A2 D2v R2 kend.
    c * A1 + D1v + k0 = R1 + B EXP 2 * kmid /\
    c * A2 + D2v + kmid = R2 + B EXP 4 * kend
    ==> c * (A1 + B EXP 2 * A2) + (D1v + B EXP 2 * D2v) + k0 =
        (R1 + B EXP 2 * R2) + B EXP 6 * kend
TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT hyps=0 mask=[1,2,3] origin=new-tidy-proof statement=forall B c SH1 SL1 SQ1 SH2 SL2 SQ2.
    B * SH1 + SL1 = c * SQ1 /\ B * SH2 + SL2 = c * SQ2
    ==> B * (SH1 + B EXP 2 * SH2) + SL1 + B EXP 2 * SL2 =
        c * (SQ1 + B EXP 2 * SQ2)
TELESCOPE_ADD_REAL_2_4_6 hyps=0 mask=[1,2,3] origin=new-tidy-proof statement=forall B v u c.
    (forall i. i < 2 ==> v i + B * c (i + 1) = u i + c i) /\
    (forall j. j < 4 ==> v (j + 2) + B * c (j + 3) = u (j + 2) + c (j + 2))
    ==> nsum {i | i < 6} (\i. B EXP i * v i) + B EXP 6 * c 6 =
        nsum {i | i < 6} (\i. B EXP i * u i) + c 0
===MONT_WIDTH_LEMMAS_OK (count=10)===
===MONT_WIDTH_TIDY_OK (count=5)===
```

All ten hand-supplied statements and all five tidy theorems have `hyps=0` and
the standard mask `[1,2,3]`.

## 7. Rust tests — verbatim

Preflight before the integration test run (`free -g`): `Mem: 125 total, 36
used, 84 free, 4 buff/cache, 88 available`; above `3 x 16G = 48G`.

```sh
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_13_width_parametric
```

Verbatim result summary (`tests_integration_tidy.txt`):

```text
running 8 tests
test cli_ops_only_is_deterministic_and_measured_report_is_well_formed ... ok
test committed_assets_supply_generic_lemmas_and_every_width_parameter ... ok
test compositional_telescopes_verify_for_several_block_sizes_and_large_widths ... ok
test conversion_verifies_widths_four_to_twelve_and_reduces_operation_scaling ... ok
test discovery_experiment_hides_hand_lemmas_and_reports_honest_negative ... ok
test generic_lemmas_are_width_parametric_and_verified_once ... ok
test hol_width_lemmas_file_and_runner_carry_the_ten_bindings ... ok
test instantiation_refuses_tampered_parameters_and_bad_requests ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

cap.sh: group=2189150 rc=0 sampled_group_peak_rss_kb=8443700 max_process_vmhwm_kb=8462600 elapsed_s=376.344
```

```sh
tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --lib width_parametric::tests
```

```text
running 2 tests
test tools::width_parametric::tests::before_and_after_verify_at_widths_four_to_twelve ... ok
test tools::width_parametric::tests::generic_lemmas_are_verified_once ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 1370 filtered out; finished in 0.01s

cap.sh: group=2226091 rc=0 sampled_group_peak_rss_kb=5243868 max_process_vmhwm_kb=5248184 elapsed_s=101.866
```

Discovery CLI command and cap line (`discovery_experiment_cli.txt`):

```sh
tools/cap_cargo.sh --timeout 600 16G -- cargo run --offline --quiet --bin width_parametric -- --discovery --out research/receipts/t11_118_13_measurements/discovery_experiment.json
```

```text
cap.sh: group=2222471 rc=0 sampled_group_peak_rss_kb=6946556 max_process_vmhwm_kb=7032544 elapsed_s=63.552
```

## 8. TODO / index check — verbatim

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2138976 B) and research/todo-index.md (1280382 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569

$ target/debug/todo_index --root . --check
todo_index: OK

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99745 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

## 9. Honest limits / blockers

- The ten HOL statements remain hand-supplied (decision 0038); the proofs are
  new but the statements are not engine-discovered. The discovery test is a
  concrete native negative result (0/10 exact matches), not a positive result.
- The literal Rust pre-tidy `weighted_wordlist` claim
  `weighted_sum(B, xs) = bignum_of_wordlist(xs)` was over-general; it is now
  corrected/qualified to `bignum_of_wordlist_at`, with the prelude's
  base-`2 EXP 64` definitional restriction and the 32-bit `word_subword`
  applicability made explicit.
- The real composition cases prove width-2 + width-4 -> width-6 for the add
  telescope (and the `B^2` shift instance for the product composition); the
  full production/kernel conversion, bridge connection and `dev_real_p384`
  before/after kernel time/memory remain blocked by active T11.135.1/T11.137.2
  OCaml WIP. No bridge file was edited and no kernel verdict beyond the
  standalone HOL theorems above is claimed.
- The mod-p linear solve may reduce the need for these lemmas; the negative
  discovery result is reported honestly alongside the successful mathematical
  checks.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
