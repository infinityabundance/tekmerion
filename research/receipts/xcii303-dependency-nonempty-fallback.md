# XCII.303 — reduce dependency assembly only when the kept set is empty

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `06c608e` (HEAD at start; orchestrator commits)
- **Flag:** `TEKMERION_DEPENDENCY_ASSEMBLY=1` — opt-in; the same rule now also
  governs the XCII.301 default allow-list.
- **Result in one line:** the 25 XCII.302 `half`/`triple` syntactic refusals were an
  under-approximation of the dependency selector, **not** a non-empty raw-tactic kept set.
  The selector now seeds its closure from the raw tactic **and** the route-support files it
  inlines; a non-empty closure falls back to the full bridge and records
  `dependency-assembly-nonempty-fallback`. The 25 answers are now byte-identical to the
  full-bridge default and **all 210 reduced answers pass the syntactic check (210 PASSED,
  0 FAILED)**. The seven XCII.301 defaults and every task's flagless default emission are
  byte-identical to before.

## 1. The defect (and the brief's premise, corrected)

XCII.302 (`research/receipts/xcii302-dependency-sweep.md`) ran the opt-in reduced answers
through the official evaluator. Every answer that reached the judge passed (109 OK, 0 fail),
but 25 `bignum_half_*` / `bignum_triple_*` answers were **syntactically refused**:

| family | count | error |
| --- | ---: | --- |
| `bignum_half_*` | 10 | `Error: Unbound value ELIM_DIGIT_EQS_TAC` |
| `bignum_triple_*` | 15 | `Error: Unbound value ADD_REF_VAL` |

The brief for this task stated that these were "selector-accepted tasks
(`bridge_dependency_census` returned a non-empty kept set)". **That premise does not
reproduce.** The live census and the archived XCII.295 measurement
(`research/axis-a/bridge-dependencies.json`) both report `kept_phrases == 0` for all 25:

```
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/release/emit \
    --task arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT --mode answer \
    --out /tmp/depfix/census_half.answer --bridge-census-out /tmp/depfix/census_half.json
{"arch":"arm","kept_bytes":0,"kept_names":[],"kept_phrases":0,
 "task":"arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT","total_bytes":311243,"total_phrases":346}
```

The real cause is the **seed** of the reachability closure. `inlined_answer_solver_free`
inlines `route_support_sources(tactic)` — for these routes `tools/bridge_half_ref.ml` and
`tools/bridge_triple_ref.ml` — but `solver_free_bridge_phrases` seeded reachability only from
the raw tactic. The support files reference `bridge.ml` bindings:

```
tools/bridge_half_ref.ml:   ELIM_DIGIT_EQS_TAC, ADD_REF_VAL, BRIDGE_ADD_REF_TAC, ...
tools/bridge_triple_ref.ml: ELIM_DIGIT_EQS_TAC, ADD_REF_VAL, ADD_REF_VAL_WORD, ref_add, ...
```

So the reduced answer kept *no* `bridge.ml` phrase while the inlined support files called
`ELIM_DIGIT_EQS_TAC` / `ADD_REF_VAL` that were therefore unbound. The under-approximation was
support-file blindness, not a partially-kept set. Implementing the brief literally
(`raw kept == 0 ⇒ reduce`) would have left all 25 refusals unfixed; this receipt records the
corrected rule instead.

## 2. The rule

`src/tools/emit.rs`:

- `assemble_judged_answer` keeps the algebraic / `solver_free_close_default` branch unchanged.
- For the dependency branch (env flag **or** the [`DEPENDENCY_ASSEMBLY_DEFAULT_TASKS`] allow-list)
  it now calls `dependency_selection(tactic, repo)`, which returns one of:

  | variant | meaning | emitted answer |
  | --- | --- | --- |
  | `Empty` | closure keeps no `bridge.ml` phrase | `inlined_answer_solver_free` (reduced) |
  | `NonEmpty { kept, total }` | closure keeps ≥1 phrase | full `inlined_answer`; prints `ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=<n> total=<n>` |
  | `Refused(detail)` | raw tactic itself reaches a SAT definition | full `inlined_answer`; prints the existing `ROUTE_REASON reason=dependency-assembly-fallback detail=…` |

- The closure is `bridge_reachability(seed, bridge_phrases)` where `seed` is the raw tactic
  concatenated with every `route_support_sources(tactic)` file. This is the set of bindings
  the emitted answer must actually satisfy.
- The SAT guard is applied only to the **raw tactic** (preserving the established 44
  solver-assisted fallbacks). The support-seeded closure is used for the emptiness test only;
  there the SAT check is deliberately not applied, because a support file can transitively
  reach the general failure-classification phrase (which mentions `cadical`) while needing
  only algebraic lemmas, and a non-empty result already selects the full bridge.
- `solver_free_bridge_phrases` itself is unchanged in behaviour: its reachability was split
  into `bridge_reachability` (no guard) plus the existing SAT guard, so the census and
  `inlined_answer_solver_free` are byte-for-byte as before.
- The allow-list doc comment now states the rule; all seven entries are `kept == 0` under this
  closure, so their default bytes do not change.

`TEKMERION_DEPENDENCY_ASSEMBLY=1` still selects the reduced path elsewhere, subject to the same
empty-closure rule.

Sizing of the fallback closure: for `half` the closure keeps **39 / 346** phrases and for
`triple` **47 / 346**. These are the support files' algebraic dependencies (not the SAT stack).

## 3. Seven XCII.301 defaults — byte-identical

Flagless release emission (`env -u TEKMERION_DEPENDENCY_ASSEMBLY target/release/{emit,emit_x86}`)
compared with the XCII.299 / XCII.300 reference answers:

| # | task | ref | bytes | sha256 | `cmp` |
| -: | --- | --- | ---: | --- | --- |
| 1 | `arm.bignum_add` | `xcii299/reduced_1` | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` | OK |
| 2 | `arm.bignum_bigendian_4` | `xcii299/reduced_2` | 667 | `ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76` | OK |
| 3 | `arm.bignum_bitsize` | `xcii299/reduced_3` | 7752 | `749770f5ff4ca1bd399d3eb7080ca6329d1c1c25a1af0b4a64336c8a80743183` | OK |
| 4 | `arm.bignum_eq` | `xcii299/reduced_4` | 9207 | `5eac60361314f4be57c3e1c82e7279a6b74f9259a578dbc4d0d22ad1b36c2f94` | OK |
| 5 | `x86.bignum_add` | `xcii299/reduced_5` | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` | OK |
| 6 | `x86.bignum_ctz` | `xcii299/reduced_6` | 5715 | `7d419f7ecf36d7d16cb6ab92acb1eb9954649370535e5af60f1067794af404f3` | OK |
| 7 | `arm.bignum_madd` | `xcii300` judge answer | 123653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` | OK |

No fallback line was printed for any of the seven (all `kept == 0`).

**Stronger default check.** Every one of the **210** tasks was re-emitted flagless and compared
with the `default_sha256` / `default_bytes` recorded in XCII.302: **210/210 byte-identical, 0
mismatches.** The change therefore affects only the opt-in / dependency branch, never a default.

## 4. The 25 `half`/`triple` refusals — now full bridge and syntactically valid

Emitted with `TEKMERION_DEPENDENCY_ASSEMBLY=1` (release binaries), each printed
`dependency-assembly-nonempty-fallback` and is byte-identical to its flagless full-bridge
default (`flag == default` below). Syntactic check stamp: **`eval-20261207_121825`**.

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/depfix/judge25r/judge 1)
Loaded per-problem timeouts for 2622 problems from timeout-map.json
```

| task | kept | bytes | sha256 (flag-on) | `flag == default` |
| --- | ---: | ---: | --- | --- |
| `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | 39 | 404895 | `de7ba1d1e51cabb180a114a97b86a60b06735b91acf7ad9a96f991cd9a768e52` | OK |
| `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | 39 | 404903 | `6df0e9abbae2c1e28992111616418e9bb18ec2f7e88b1abbc52219221e29fbc0` | OK |
| `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | 39 | 404902 | `c9423981ae6d09186ac8c015035f19cd84a16d29da613f416ea5722867bd7100` | OK |
| `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | 39 | 372788 | `106cc2c9f5307ba79438a0c1b1cc06627db5a0ee66bacd028b43ba1e7be4305a` | OK |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | 39 | 404894 | `a49d25106d6bf9f804afdf116e67f6824c3715049a468d1635442cdc06f2ac55` | OK |
| `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | 47 | 402629 | `6bd9979f9e895e672d7daf71b7adbfb37acf48201a0706fa1ff537af472403c1` | OK |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | 47 | 402623 | `89ade39de3d28dbf72eda6a2a6039fb02c55ad30a90d37bc4119c25fcac63f88` | OK |
| `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | 47 | 402644 | `469ed25815d8adacf3d6e251f0ca774095e963dd44294b1d9b5427ef2a914ab0` | OK |
| `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | 47 | 402656 | `728d8a4594e2a892e73b968a66269fa3d6b2a7b7a84a36a3bc874842ea9d8a5d` | OK |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | 47 | 402619 | `0352f1bd35d818458933ed6e44f71ab3254902b594f38e5e5f2a2469c4136edf` | OK |
| `x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | 39 | 372874 | `c7491d5f8fe5787906d883962f935c681e328868819767ea70b1450f7f8f4503` | OK |
| `x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | 39 | 372811 | `94fc5268e664a42531e9dc452deb16e4a1818f42015453e2dbaab226c952c7bd` | OK |
| `x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | 39 | 372881 | `c073c06990802340a90a214d7bfcad9e3ca8b6baf507bd25102f5d5e9378b445` | OK |
| `x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | 39 | 372788 | `2b66d14827ab3e05f050348acaf94beab7fb8f4b808fa69f1dd19387e13281c7` | OK |
| `x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | 39 | 372871 | `5eb9d1dfde34aea943d60ce2b45c31b05b40e0527f45921650891e33c1779fe0` | OK |
| `x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | 47 | 370553 | `0d69e93e6d9d93ebf9bd7848eb29a3f7ffe6cd07daadb2c58f3e8709ec7bc314` | OK |
| `x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT` | 47 | 370545 | `5bd8eec08e70bede528499aee8dc742bb3fca507c78134961dfb10aee349d89c` | OK |
| `x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | 47 | 370545 | `6c56d6ade259121bbcfb41d5e601bc7b43f0dfd5a8d228348825827fbe6ca30a` | OK |
| `x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT` | 47 | 370540 | `f25d1f62d7ca68215653e69aa25d4005b1375200c7879f269d6800580626acaf` | OK |
| `x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | 47 | 370641 | `825a02c087ceb602ebe6c8c16ee345598e1bf7fcd985fac84722f58403c850e9` | OK |
| `x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT` | 47 | 370636 | `b0bdf9ed8ca5c723faa21698ceca5a270e89d8c49d228cee61d5a45c5db2374f` | OK |
| `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | 47 | 370602 | `4aac84532b1bd76fd503214d555ca34bde02a36275837c9d17607129a7666404` | OK |
| `x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT` | 47 | 370602 | `7908ea3475c195bfa9878ae61f7ce0f95c73e125cdaf6393b41eb9a62ff46906` | OK |
| `x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | 47 | 370543 | `ce0646d1ffca05a551342495971a18c876d62cf2b52d24769b5fbb958f02c61c` | OK |
| `x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT` | 47 | 370538 | `5ceb42c628ce69c36798091d079b75b428f84a5e1e8e5f1675160d4a1ac40510` | OK |

Every `syntactic check` line (verbatim, 25/25):

```
arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT: syntactic check PASSED
arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT: syntactic check PASSED
arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT: syntactic check PASSED
arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT: syntactic check PASSED
arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT: syntactic check PASSED
arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT: syntactic check PASSED
arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT: syntactic check PASSED
arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT: syntactic check PASSED
arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT: syntactic check PASSED
arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT: syntactic check PASSED
x86.bignum_half_p256.BIGNUM_HALF_P256_CORRECT: syntactic check PASSED
x86.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT: syntactic check PASSED
x86.bignum_half_p384.BIGNUM_HALF_P384_CORRECT: syntactic check PASSED
x86.bignum_half_p521.BIGNUM_HALF_P521_CORRECT: syntactic check PASSED
x86.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT: syntactic check PASSED
x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT: syntactic check PASSED
x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT: syntactic check PASSED
x86.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT: syntactic check PASSED
x86.bignum_triple_p256k1_alt.BIGNUM_TRIPLE_P256K1_ALT_CORRECT: syntactic check PASSED
x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT: syntactic check PASSED
x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT: syntactic check PASSED
x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT: syntactic check PASSED
x86.bignum_triple_p521_alt.BIGNUM_TRIPLE_P521_ALT_CORRECT: syntactic check PASSED
x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT: syntactic check PASSED
x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT: syntactic check PASSED
eval-20261207_121825
cap.sh: group=3626944 rc=0 sampled_group_peak_rss_kb=388928 max_process_vmhwm_kb=228076
```

## 5. All 210 reduced answers — syntactic check

Same emit recipe as XCII.302 (arch binary, `--spent --spent-manifest` for the 34 held-out
rows), flag on, every answer copied to `/tmp/depfix/sweep210/judge/<task>/answer.txt`.
Syntactic check stamp: **`eval-20261207_122118`**. Memory before the run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          60           0           7          66
Swap:            125          59          65
```

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/depfix/sweep210/judge 1)
Loaded per-problem timeouts for 2622 problems from timeout-map.json
… 210 × "syntactic check PASSED" …
eval-20261207_122118
cap.sh: group=3630949 rc=0 sampled_group_peak_rss_kb=437492 max_process_vmhwm_kb=251160
```

**210 passed, 0 failed, 0 refusals.** (XCII.302 was 185 passed / 25 failed.) Every one of the
210 emissions returned rc=0.

Determinism spot-check (re-emit and sha256): reduced `arm.bignum_add` `8daa5155…`,
nonempty-fallback `arm.bignum_half_p256` `de7ba1d1…`, solver-assisted `arm.bignum_add_p256`
`c1f2a4bc…`, signed reduced `arm.bignum_sqr_4_8` `9519526e…` — all `SAME`.

## 6. Path counts and bytes

Route chosen by each of the 210 flag-on emissions (from the `ROUTE_REASON` lines):

| path | n | bytes | note |
| --- | ---: | ---: | --- |
| reduced (`Empty` closure) | 141 | 1,873,814 | includes the seven XCII.301 defaults |
| nonempty fallback (`NonEmpty`) | 25 | 9,575,523 | byte-identical to flagless full bridge |
| solver-assisted fallback (`Refused`) | 44 | 15,903,959 | byte-identical to flagless full bridge |
| **all emitted** | **210** | **27,353,296** | 210 rc=0 |

Reduced set vs the **full-bridge default** (for the seven XCII.301 rows the full bridge is the
pre-XCII.301 size recorded in XCII.301 §3; for the other 134 rows the flagless emission, which
is the full bridge):

| baseline | full-bridge B | reduced B | saved B | % saved |
| --- | ---: | ---: | ---: | ---: |
| flagless default (seven already reduced) | 46,939,094 | 1,873,814 | 45,065,280 | 96.01% |
| true full bridge (seven restored) | 49,365,686 | 1,873,814 | 47,491,872 | 96.20% |

Per-task mean `reduced / true-full-bridge` is **0.0504** (5.04%). The `signed`-route tasks
`arm.bignum_sqr_4_8` and `arm.bignum_sqr_6_12` remain on the reduced path because
`tools/bridge_signed.ml` references no `bridge.ml` top-level binding; the seeded closure is
still empty for them. There are no `seeded`-route tasks in the 210.

## 7. Re-freeze

Appended in full to `research/receipts/xcii293-refreeze.md`. The XCII.301 pin was preserved as
`research/sealed/frozen-superseded-06c608e.json`, then the release binaries were re-frozen twice:

```
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen_xcii303.json && cmp … && echo CMP_IDENTICAL
CMP_IDENTICAL
```

| | superseded (XCII.301) | new (XCII.303) |
|---|---|---|
| `emit` | `0399124c5aa8…` | `3a72abc2fbea…` |
| `emit_x86` | `2914a0881422…` | `5738b28a8be4…` |

Full new digests: `emit`
`3a72abc2fbeadea6c777069fa02965572e1f2eb04166db05adcc308a39d03d7a` (5,364,560 B),
`emit_x86`
`5738b28a8be447ef17956a89cf73ca379a2dc8d4cf23cc8c4eca7ef80825d7f6` (5,217,096 B).
`manifest_sha256` `4437f90f…` (unchanged); `egress: unverified`. No sealed target has run.

## 8. Validation (actual)

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.93s
cap.sh: group=3652316 rc=0 sampled_group_peak_rss_kb=902884 max_process_vmhwm_kb=824748

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
rc=0
  183 `test result:` blocks; 1723 passed, 0 failed, 9 ignored
cap.sh: group=3652636 rc=0 sampled_group_peak_rss_kb=3117240 max_process_vmhwm_kb=1391852

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed
cap.sh: group=3650069 rc=0 sampled_group_peak_rss_kb=2445748 max_process_vmhwm_kb=1585820

$ tools/check_claims.sh tests/xcii228_sealed_freeze.rs 4
check_claims: OK tests/xcii228_sealed_freeze.rs: cited 4, actual 4
```

(The first `cargo test` before the re-freeze stopped at `xcii228_sealed_freeze` because the
XCII.301 pin was stale — expected; after re-freezing the same suite is green.)

## 9. Scope — what this is and is not

- **No coverage change.** Coverage remains **254/898**. `research/axis-a/coverage.csv`, the
  sealed manifest/targets and every historical receipt are untouched.
- **No default change.** All 210 flagless default emissions are byte-identical to XCII.302,
  and the seven XCII.301 defaults reproduce their judged hashes exactly.
- **Syntactic check only.** No HOL evaluator / judge run was performed. This receipt does not
  claim the 25 answers pass the official judge; it shows they are now the full-bridge default,
  are byte-identical to it, and parse. XCII.302 already showed that every reduced answer that
  reached the judge passed (109 OK, 0 fail), and the full bridge is the historical default.
- **The brief's premise was corrected, not silently worked around.** The raw-tactic census is
  0 for the 25; the under-approximation was the missing support-file seed. The receipt records
  the measurement and the refined rule.
- **No new test file.** The change is exercised by the existing suite (183 blocks) and the
  end-to-end emission/syntactic checks above.

## 10. Reproduce

```
$ tools/cap.sh 12G -- cargo build --release --offline
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/release/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/t1.answer
$ TEKMERION_DEPENDENCY_ASSEMBLY=1 target/release/emit          --task arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT --mode answer --out /tmp/h.answer
#   → ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=39 total=346
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/depfix/sweep210/judge 1)
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
```

## 11. Artefacts

- `research/receipts/xcii303-dependency-nonempty-fallback.md` — this receipt.
- `research/sealed/frozen.json` — new freeze; `research/sealed/frozen-superseded-06c608e.json`
  — the superseded XCII.301 pin.
- `/tmp/depfix/{sweep210,judge25r}/…`, `/tmp/depfix/combine{25,210}.log` — scratch, not
  committed. `.bench/eval-20261207_120{129,446}/` is git-ignored, not committed.
