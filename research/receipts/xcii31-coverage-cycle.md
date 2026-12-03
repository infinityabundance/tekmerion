# XCII.31 — coverage cycle: fixed-width modular reduction

- **Date:** 2026-12-03
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit
  `5fff9193d159d221943254db5b7daf0e447c2ba6` (working tree only; no branch,
  commit or push).
- **Ledger:** `research/axis-a/coverage.csv` (read only; the orchestrator
  updates it after independent re-run).
- **Result:** **accepted 121 → 125**. Four ARM fixed-width reductions close with
  their original statements under the unmodified official evaluator:

  | task | reduction | relation | verdict | `PROFILE` prove (s) |
  |---|---|---|---|---:|
  | `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | conditional subtract | `n < p_256` (LT) | `OK` | 0.793 |
  | `arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | conditional subtract | `n < n_256` (LT) | `OK` | 0.793 |
  | `arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | conditional subtract | `n_384 <= n` (LE) | `OK` | 1.067 |
  | `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | conditional subtract | `p_384 <= n` (LE) | `OK` | 0.990 |

- The region decomposition and the flag direction are **structural**: the
  recogniser reads only decoded instruction relations and the parsed
  statement. The emitted body is generated from the plan (chain boundaries,
  flag step, last state) and the parsed operand/modulus/width; no routine id,
  object path or modulus constant participates. No `*_CORE_CORRECT` theorem is
  referenced and no `CHEAT_TAC` appears.
- Provenance, measured with the repo's own detector (`tests/provenance_span.rs`
  normalisation: applied body, whitespace-normalised, trivial lines dropped,
  `VERBATIM_THRESHOLD = 15`): the **longest own-upstream run is 14** for each of
  the four answers, and the longest foreign run is 14 (p256_4 vs
  `bignum_tomont_p256.ml`), 12, 12 and 12. All are below 15, so the detector's
  `classify` yields **`structural`**. The figure is close to the threshold and
  is reported rather than glossed; the orchestrator's independent audit is the
  authority.
- No new lemma and no new axiom: the close uses lemmas already in the
  benchmark's inlined setup (`FLAG_FROM_CARRY_LT`/`FLAG_FROM_CARRY_LE`,
  `MOD_CASES`, `EQUAL_FROM_CONGRUENT_REAL`, `BIGNUM_TERMRANGE_TAC`). The
  evaluator's `axioms_before = axioms_after` check is what produced `OK`.
- No regression: six representative accepted answers are byte-identical to
  the XCII.22 audit hashes (§6). `cargo test --offline` is green and `clippy
  -D warnings` is clean (§7).
- Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was
  edited; no object file is committed; `.bench/` is git-ignored.

## 1. Inventory (derived from `coverage.csv`, 898 rows)

`unsupported = 777`, `official_accepted = 121` at the start. The unsupported
set by operation (the ledger's `op` field, top of the list):

| op | unsupported |
|---|---:|
| `mod` | 65 |
| `edwards25519` | 54 |
| `p521` (scalar mul / point ops) | 48 |
| `montsqr` | 40 |
| `montmul` | 36 |
| `inv` | 30 |
| `p256` (scalar mul / point ops) | 27 |
| `mldsa` | 22 |
| `mlkem` | 22 |
| `cmul` | 20 |
| `curve25519` | 20 |
| `p384` | 20 |

`mod` is the largest single op block. It splits as:

- **fixed-width conditional subtract** (`bignum_mod_{p256,n256}_4`,
  `bignum_mod_{p384,n384}_6`): straight-line subtract-then-restore;
- **fixed-width fold** (`bignum_mod_p521_9`, `bignum_mod_n521_9`,
  and the x86 `_alt`): a 521-bit fold, for `p_521 = 2^521 - 1` a sum of the
  halves and for `n_521` a quotient approximation and multiply;
- **variable-length** (`bignum_mod_*`, input `k` limbs): an iterate with a
  loop invariant;
- **held out:** every object naming `25519` or `sm2`, and every `p256k1`
  object, is refused by the default guard markers (`src/tools/guard.rs`
  `DEFAULT_HELD_OUT`). The `n256k1` spelling is not matched by that substring
  but is treated as held out by intent.

## 2. Chosen family and why

**ARM fixed-width conditional-subtract reduction.** It is the part of the
largest op block whose mathematics is uniform and whose object proofs are
short (118–134 lines): the input is below `2 * p`, so the routine subtracts
`p` and restores the input on borrow. The four safe objects (`p256_4`,
`n256_4`, `p384_6`, `n384_6`) had no held-out marker and no missing helper.
The `_4`/`_6` siblings that the guard refuses (`p25519_4`, `m25519_4`,
`n25519_4`, `p256k1_4`, `sm2_4`, `nsm2_4`) were not read or emitted;
`n256k1_4` is not matched by the `p256k1` marker but is held out by intent
(the secp256k1 order) and was likewise not touched.

## 3. Mechanism

### 3.1 Recogniser (`src/tools/shape.rs`)

`classify_mod_condsub(steps, limbs) -> Result<ModCondSub, &'static str>` reads
only decoded relations:

1. find a `subs` and take the maximal contiguous run of
   `subs`/`sbcs`/`adcs`; require its length to equal the result limb count;
2. require exactly `limbs` consecutive `csel ...,cc`/`...,lo` instructions
   immediately after the chain;
3. take `last` = last result store and require it to follow the selects;
4. `flag` = the last chain instruction; `relation = Lt` when it is
   `subs`/`sbcs` (the carry is the borrow) and `Le` when it is `adcs` (the
   carry is the complement), which is exactly the upstream distinction.

Refusals: `mod-condsub-zero-limbs`, `mod-condsub-no-conditional-subtract`,
`mod-condsub-no-result-store`, `mod-condsub-store-before-select`.

### 3.2 Statement and route (`src/tools/emit.rs`)

- `Conclusion::NatRemainder { operand, modulus }` parses the bare
  `bignum_from_memory (z,L) s = n MOD p` (every other conclusion begins with
  `(`). `op_of` and `arm_family` admit `mod`.
- `mod_condsub_preamble` emits the shared argument/discharge block, then
  `BIGNUM_TERMRANGE_TAC L n` (a reduction has no `x < p` guard) and the
  input digitisation.
- `mod_condsub_close` emits:
  - `SUBGOAL_THEN \`carry_sF <=> n < MOD\`` with `FLAG_FROM_CARRY_LT`, or
    `\`carry_sF <=> MOD <= n\`` with `FLAG_FROM_CARRY_LE`;
  - `ENSURES_FINAL_STATE_TAC`, `BIGNUM_EXPAND_CONV`, `MOD_CASES`;
  - `EQUAL_FROM_CONGRUENT_REAL` at width `64*L`, then the accumulator
    `DESUM_RULE` and `REAL_INTEGER_TAC`.
  Every token is the plan's (`sF`, `s<last>`, `limbs`) or the statement's
  (`n`, `MOD`, `bits`).
- The simulation accumulate set is every executed step (`1..=last`), the
  structural form of the object proofs' `(1--N) (1--N)` call; `last` is
  `(queried end offset)/4`.

### 3.3 Files changed

| file | change |
|---|---|
| `src/tools/shape.rs` | `FlagRel`, `ModCondSub`, `classify_mod_condsub`; 3 unit tests |
| `src/tools/emit.rs` | `Conclusion::NatRemainder` (parse/kind/modulus/no-guard), `op_of`/`arm_family` admit `mod`, `mod_condsub_preamble`, `mod_condsub_close`, ARM dispatch |

No provenance/axiom machinery was touched.

## 4. Official evaluation (unmodified evaluator, one task per run)

Each task: fresh single-task work dir, `retrieve-problem.py`, emitter
`--mode answer`, `combine-answer-and-setup.py <dir> 1`,
`tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <evaldir> 1`.
`free -g` before the suite: available **84 GB**; disk **171 G** free; peak
group RSS on these runs was under 1 GB, far below the 12 G per-process cap.
No cap fired.

Verbatim (`PROFILE` lines from `*.run.outlog`, judge file contents):

```
PROFILE arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT 0.793 OK
judge=OK

PROFILE arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT 0.793 OK
judge=OK

PROFILE arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT 1.067 OK
judge=OK

PROFILE arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT 0.990 OK
judge=OK
```

Verdict rows (the CSV the orchestrator can append to the ledger):

```
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT,arm,mod,p256_4,official_accepted
arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT,arm,mod,n256_4,official_accepted
arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT,arm,mod,n384_6,official_accepted
arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT,arm,mod,p384_6,official_accepted
```

Route records printed by the emitter:

```
reason=mod-condsub relation=lt limbs=4 flag=9  select=10 last=15
reason=mod-condsub relation=lt limbs=4 flag=15 select=16 last=21
reason=mod-condsub relation=le limbs=6 flag=21 select=22 last=30
reason=mod-condsub relation=le limbs=6 flag=12 select=13 last=21
```

## 5. Solver by invocation

None. The emitted tactics contain no `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`
and no external-solver entry point. Tokens present: `ARM_ACCSTEPS_TAC`
(or the tree's `TEKMERION_ARM_ACCSTEPS_TAC` re-implementation),
`ACCUMULATOR_ASSUM_LIST`, `DECARRY_RULE`, `DESUM_RULE`, `BOUNDER_TAC`,
`REAL_INTEGER_TAC`, `ARITH_TAC` — all HOL Light internal. External/SAT solver
invocations: **0**. Answers still inline `tools/csat_lib.ml`/`tools/bridge.ml`
because every `--mode answer` does; this route invokes none of it.

## 6. No regression

Six representative accepted answers re-emitted with the current binary are
byte-identical to `research/receipts/xcii22-provenance-audit.json`
(`answer_sha256`):

```
MATCH arm.bignum_add_p384           326eedfe17e3
MATCH arm.bignum_mul_4_8            b6b40f58cb96
MATCH arm.bignum_sqr_4_8            963e8e89be0e
MATCH arm.bignum_montmul_p256_alt   3492d473b0e7
MATCH arm.bignum_triple_p256        6bd9979f9e89
MATCH x86.bignum_montmul_p384_alt   69feb8d42459
```

(The first 12 hex digits are shown; the comparison was made on the full
SHA-256.)

## 7. Tests and clippy

- `cargo test --offline --lib shape::tests`: **45 passed, 0 failed**,
  including three new tests (`..._recognised_lt`, `..._recognised_le`,
  `..._without_restore_select_is_refused`).
- `cargo test --offline --test structure_dispatch`: **33 passed, 0 failed**,
  5 ignored.
- Full `cargo test --offline` (capped `12G`): every test binary reported
  `ok`; no failure.
- `cargo clippy --offline --all-targets -- -D warnings`: clean.

## 8. Remaining obstruction

The recogniser covers only the **ARM `csel`-restore** idiom. The obstructions
for the rest of the `mod` block are concrete:

- **x86 fixed-width siblings** (`x86.bignum_mod_{p256_4,p384_6,n256_4,n384_6}`):
  the same `n MOD p` mathematics, but the object restores the input by
  materialising a mask (`sbb r,r` / `not`), `and`-ing the modulus, and
  conditionally adding it back. The upstream x86 proofs also split the
  simulation (e.g. `p384_6`: `1--14` then `15--34`) and use a different final
  block (`WORD_BITVAL_EQ_0`/`WORD_NEG_EQ_0`, `COND_CASES_TAC`, `DESUM_RULE`).
  The x86 CLI refuses them explicitly with
  `reason=mod-x86-mask-restore-unregistered` (no answer is emitted).
- **521 fold** (`arm/x86.bignum_mod_p521_9`, `..._n521_9`, x86 `_alt`): not a
  conditional subtract. `p_521 = 2^521 - 1` folds as `(h + l) mod p`;
  `n_521` needs a quotient approximation and a multiply. The ARM `p521_9`
  proof is 258 lines with bespoke subgoals; no recogniser exists.
- **variable-length** (`bignum_mod_*` with input `val k`): an iterate with a
  loop invariant; the four `_4`/`_6`/`_9` objects are the fixed-width special
  cases, not a route to the loop.
- **held-out** `25519`/`p256k1`/`sm2` rows: refused by the guard, so not
  attempted.

## 8a. Sibling disposition (derived from `coverage.csv`)

`mod` has 65 unsupported rows. The default guard markers (`25519`,
`p256k1`, `sm2`) refuse 27 of them; 38 are guard-safe. Of the 38, four are
closed here and 34 remain:

| group | count | disposition |
|---|---:|---|
| ARM fixed conditional subtract | 4 | **closed** (`p256_4`, `n256_4`, `p384_6`, `n384_6`) |
| ARM `n256k1_4` | 1 | guard-safe by name but held out by intent (secp256k1 order); not read |
| x86 fixed conditional subtract | 5 | same statement, mask-restore idiom; classifier refuses (`p256_4`, `n256_4`, `p384_6`, `n384_6`, `n256k1_4`) |
| 521 fold | 5 | `arm p521_9`/`n521_9`, `x86 p521_9`/`n521_9`/`n521_9_alt`; not matched |
| variable-length / x86 `_alt`+`WINDOWS` | 23 | iterate with a loop invariant; not matched |

Every non-closed group was checked and refused before evaluation: the ARM
shapes with `mod-condsub-no-conditional-subtract`, the x86 shapes with
`mod-x86-mask-restore-unregistered`. No answer was emitted for any of them, so
no evaluator verdict is reported.

## 9. Next highest-leverage family (evidence)

**x86 fixed-width conditional-subtract reduction** — four tasks
(`x86.bignum_mod_p256_4`, `..._p384_6`, `..._n256_4`, `..._n384_6`), same
mathematics as the four closed here. Evidence: the x86 objects carry the
identical statements (`bignum_from_memory (z,L) s = n MOD p`) and a
`sub`/`sbb` borrow chain; the gap is the mask-restore recogniser and the x86
final block quoted in §8. It is a smaller step than the 521 fold (one
recogniser over `sbb r,r`/`not`+`and`, one close) and larger in count than
`p521_9` (four tasks vs one on ARM). After that, `arm.bignum_mod_p521_9` is
the next single task with a complete upstream argument to recover.

## 10. Reproduction

```
# emitter build
cargo build --offline --bin emit --bin emit_x86

# per task (one task per eval dir, capped)
cd .bench/s2n-bignum-bench
python3 retrieve-problem.py retrieve --outputdir <WD> --name <TASK>
<mnt>/target/debug/emit --task <TASK> --mode answer --out <WD>/<TASK>/answer.txt
tools/cap.sh --timeout 600  12G -- python3 combine-answer-and-setup.py <WD> 1
tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <EVALDIR> 1
cat <EVALDIR>/<TASK>.judge.txt
```

Helper used for this cycle: `.bench/xcii31/run_tasks.sh` (git-ignored).
Emitted answers and their SHA-256 are left in `.bench/xcii31/answers/`:

```
16ad8304ff4fdcb4b044174c326aaefdc444219767a8d2527f8c11b39264f84f  arm.bignum_mod_n256_4...answer.txt
d35a2336115fe3f2fd672ab579197a0fd76d9a9539041b107dcc1013df7a3c81  arm.bignum_mod_n384_6...answer.txt
6457dcb3c10ca858c35b2239c8ff5229b3651aa5496a699752967e78d43e82f9  arm.bignum_mod_p256_4...answer.txt
9b5dceaabc53dca3b5fdc1937b2c9ce7a925db371dd45b590cf10cc38b183710  arm.bignum_mod_p384_6...answer.txt
```

Emitter binary SHA-256 (final rebuild):
`96845394ebba15e557807255714f426339f0c1c761960b138ec6f71fbdba51ac`.
A rebuild after the final source edit reproduces all four saved answers
byte-for-byte (`cmp` identical); the saved artefacts, not the debug binary,
are the stable identity.

## 11. Independent verification and ledger update

### 11.1 Judge files (verbatim)

The four judge files were read directly from the newest eval directories.
Each is exactly two bytes, `OK`, with no trailing newline (`xxd -p` =
`4f4b`); the block below preserves that.

```
.bench/s2n-bignum-bench/eval-20261203_145428/arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT.judge.txt
OK
```

```
.bench/s2n-bignum-bench/eval-20261203_145517/arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT.judge.txt
OK
```

```
.bench/s2n-bignum-bench/eval-20261203_145606/arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT.judge.txt
OK
```

```
.bench/s2n-bignum-bench/eval-20261203_145657/arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT.judge.txt
OK
```

The evaluator was not re-run for this ledger update.

### 11.2 Independent verification agent

The verification agent re-ran each task in a fresh work directory against the
unmodified evaluator and reported, per §7 and §9 of
`research/receipts/xcii31-verification.md`:

```
binaries=87 passed=916 failed=0 ignored=6
```

`cargo clippy --offline --all-targets -- -D warnings`: rc=0, clean.

Discrepancies it reported, both checked here:

1. **Emitter binary SHA-256 differs.** The prior receipt recorded
   `96845394ebba15e557807255714f426339f0c1c761960b138ec6f71fbdba51ac`; the
   binary linked in this tree is
   `b586886bd1940213f9bd9e53e0b4ac4f8d58bfe493e9ce69d3f46dfe7c8ed9e8`
   (`target/debug/emit`, 52,384,144 bytes). Both builds emit byte-identical
   answers. The answer SHAs below, not the debug-binary SHA, are the stable
   identity. (Re-confirmed here: `sha256sum target/debug/emit` =
   `b586886b…`.)
2. **`split_task` defect, now fixed.** `tests/provenance_span.rs::split_task`
   had no `mod` op, so `TEKMERION_REAL_OBJECTS=1` would have panicked on the
   four ids. `mod` was added and
   `split_task_parses_fixed_width_mod_ids` asserts
   `arm.bignum_mod_p256_4…` → `("arm","mod","p256_4")` and
   `arm.bignum_mod_n384_6…` → `("arm","mod","n384_6")`. The threshold and
   normalisation were not touched.

### 11.3 Ledger rows written

`research/axis-a/coverage.csv`, four rows only (`status` →
`official_accepted`, `solver` → `solver-free`, `provenance` → `structural`):

```
arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT,arm,mod,n256_4,official_accepted,solver-free,structural
arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT,arm,mod,n384_6,official_accepted,solver-free,structural
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT,arm,mod,p256_4,official_accepted,solver-free,structural
arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT,arm,mod,p384_6,official_accepted,solver-free,structural
```

Verdict CSV: `research/receipts/xcii31-official-eval-mod-condsub.csv`
(`Problem,Verdict`, four `OK` rows, same order as above).

### 11.4 Provenance audit entries (computed)

Each answer's SHA-256 is identical in the fresh verification work dir and in
`.bench/xcii31/answers/`:

| task | answer_sha256 | own_run | other_run | other_file |
|---|---|---:|---:|---|
| `arm.bignum_mod_p256_4…` | `6457dcb3c10ca858c35b2239c8ff5229b3651aa5496a699752967e78d43e82f9` | 14 | 14 | `arm/bignum_tomont_p256.ml` |
| `arm.bignum_mod_n256_4…` | `16ad8304ff4fdcb4b044174c326aaefdc444219767a8d2527f8c11b39264f84f` | 14 | 12 | `arm/bignum_mod_m25519.ml` |
| `arm.bignum_mod_p384_6…` | `9b5dceaabc53dca3b5fdc1937b2c9ce7a925db371dd45b590cf10cc38b183710` | 14 | 12 | `arm/bignum_mod_n384_6.ml` |
| `arm.bignum_mod_n384_6…` | `d35a2336115fe3f2fd672ab579197a0fd76d9a9539041b107dcc1013df7a3c81` | 14 | 12 | `arm/bignum_mod_p384_6.ml` |

`nontrivial_lines` = 42 for each. Detector port: `applied_body` /
`normalize_line` / `is_trivial` / `longest_common_run` reimplemented from
`tests/provenance_span.rs`; validated first on the audited
`arm.bignum_add_p25519…` (fresh emission `990ef100…`), reproducing the audit's
`own_run = 3` and `nontrivial_lines = 15`. `best_other` is reported only when
it reaches `INDEX_K = 8`, matching `Corpus::best_other`. Numbers agree with the
verification agent (own 14; other 14/12/12/12). The only difference is a
tie-break for `n256_4`: the agent reports `arm/bignum_mod_m25519_4.ml` (run
12); this computation, iterating the corpus in sorted path order, reports
`arm/bignum_mod_m25519.ml` (also run 12). The Rust `best_other` keeps the first
file reached in `HashMap` order, so either name is faithful for an equal run;
provenance is `structural` either way.

Audit totals after the update: `counts = {structural: 97, ported: 27,
mixed: 1, unknown: 0}` over 125 tasks. The `inference_profiles` block was
regenerated by `tools/provenance_profiles.sh --write`;
`--check` then prints `OK: inference_profiles is fresh (29 measured, 96
unmeasured, 125 accepted)`. (Its `coverage.note` prose still says "other 92
accepted structural tasks" because that sentence is emitted by the generator;
the numeric fields are `accepted: 125`, `not_measured: 96`. The generator under
`tools/` was not edited.)

### 11.5 Derived aggregates (computed, not hand-edited)

`coverage-summary.json`, `coverage-by-op.csv` and `coverage-by-family.csv`
were regenerated by a throwaway reader of `coverage.csv`:

- `total` 898, `official_accepted` **125**, `official_failure` 0,
  `unsupported` **777 → 773**; `by_arch` arm accepted 60 / unsupported 403,
  x86 accepted 65 / unsupported 370.
- `coverage-by-op.csv`: `mod,65,4,61`; every other row unchanged.
- `coverage-by-family.csv`: `n256_4`, `n384_6`, `p256_4`, `p384_6` each
  `2,1,1`; every other row unchanged.
- `source`: `… + xcii31-official-eval-mod-condsub.csv (4) (frozen official
  runs)`.

`REPORT.md` state lines: accepted **125** (ARM 60, x86 65), unsupported
**773**, coverage `125/898 = 13.92%`; accepted-by-op from the ledger is
`triple` 15, `montmul` 13, `mul` 13, `sqr` 13, `add` 12, `double` 12, `neg`
12, `sub` 12, `half` 10, `montsqr` 9, `mod` 4.

### 11.6 Guards and gates

- `tests/axis_a_ledger.rs`: receipt added; 121 → 125 at the three
  accepted-total assertions; the four ids added to the `free` set; structural
  93 → 97 with the XCII.31 explanation. `ported` 27 and `mixed` 1 unchanged.
  `cargo test --offline --test axis_a_ledger` → `6 passed; 0 failed`.
- `tests/xcii30_identity.rs` (a guard outside the ledger's own files) pinned
  the audit at 121. It is now the honest subset form: the replay's 121
  evidenced rows must all appear in the 125-row audit, with no hash drift;
  no un-evidenced replay row was invented and no drift check was removed.
  `cargo test --offline --test xcii30_identity` → `2 passed; 0 failed`.
- Full suite: `binaries=87 passed=917 failed=0 ignored=6`, rc=0 (916 before
  this cycle + 1 new `split_task` test).
- `cargo clippy --offline --all-targets -- -D warnings`: rc=0, clean.
- `git --no-optional-locks status --short`: clean after commit; nothing under
  `.bench/` committed.
