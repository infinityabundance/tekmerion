# XCII.32 — x86 fixed-width modular reduction (mask-restore close)

- **Date:** 2026-12-03
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `47082c2`.
- **Question:** the XCII.31 cycle closed the four ARM `bignum_mod_{p256,n256,p384,n384}_{4,6}`
  tasks and named the x86 siblings as the next family (`§9`), with the obstruction
  `reason=mod-x86-mask-restore-unregistered`. Can the same mathematics be closed on the
  four x86 objects by extending the conditional-subtract mechanism to the x86 mask-restore
  idiom?
- **Answer:** yes. Four tasks are `OK` under the unmodified evaluator, with the job's original
  statements; 121/125 previously accepted answers are byte-identical to the XCII.22 audit and
  the remaining four are the documented solver-free identities (XCII.30 §1). Span check: the
  longest run of significant lines shared with any upstream proof is **8** (threshold 15).
  Gates: `cargo test` 924 passed / 0 failed / 6 ignored; `cargo clippy -D warnings` clean.
  Solver invocations: **0**.

## 1. Inventory (derived from `research/axis-a/coverage.csv`, read only)

`coverage.csv` has 898 data rows; 125 are `official_accepted`. The `mod` operation has 65
rows: 4 `official_accepted` (the XCII.31 ARM answers) and 61 `unsupported`. Of the 61, 27
carry a held-out marker (`25519`, `p256k1`, `sm2`, `secp256k1`) and 34 are guard-safe. The
ledger has not been updated, so the four rows closed here are still `unsupported` and are
counted inside the 34.

| group | rows | disposition |
|---|---:|---|
| x86 fixed-width conditional subtract, guard-safe | 4 | **closed here**; ledger update is the orchestrator's |
| fixed-width `n256k1_4` (`arm` and `x86`) | 2 | guard-safe by substring but held out by intent (secp256k1 order); not read, not emitted |
| 521 fold (`p521_9`, `n521_9`, `n521_9_alt`; `arm` and `x86`) | 5 | fold, not a conditional subtract; not matched |
| variable-length (plain, `_alt` and `_WINDOWS` forms, `arm`/`x86`) | 23 | loop invariant; upstream proofs 413–602 lines (`wc -l`) |
| **total guard-safe unsupported** | **34** | |

The x86 fixed-width family has five objects. Four are closed here; the fifth (`n256k1_4`) is
held out by intent. Before this cycle `build_x86` printed
`reason=mod-x86-mask-restore-unregistered` and returned an error before disassembly, so none
of the four had ever been emitted by any route.

## 2. Chosen family and why

The x86 `_4`/`_6` reduction objects carry statements identical to the four ARM answers
(`bignum_from_memory (z,L) s = n MOD <modulus>`, no guard) and the same mathematical fact:
the input is below `2^(64L)`, the routine subtracts (or adds the complement of) the modulus
and restores it when the borrow/carry says so. Only the restore idiom differs: x86 has no
`csel`, it materialises a mask with `sbb r,r` and combines it with `and` / `not` / `neg` and
a second carry chain. The gap is one recogniser plus one close, not a new mathematical
argument. That is smaller than the 521 fold (a different reduction) and larger in count than
any other single guard-safe target.

## 3. Mechanism

### 3.1 Recogniser (`src/tools/shape.rs`)

`classify_mod_condsub_x86(steps, limbs, last) -> Result<ModCondSubX86, &'static str>` reads
only decoded relations, the parsed result limb count, and the query's last-store index:

1. The first chain is the first `limbs` carry-arithmetic steps (`sub/sbb/add/adc`); the head
   is `sub` or `add` and the rest are the matching carry form (`sbb`/`adc`). This is the
   decoded distinction that picks the flag relation: `sub/sbb` tail is the borrow (`Lt`,
   `FLAG_FROM_CARRY_LT`), `add/adc` tail is the carry out (`Le`, `FLAG_FROM_CARRY_LE`).
2. Between the prologue and the chain limbs only operand construction may occur
   (`mov`, `movabs`, `movzx`, `not`).
3. A restore mask must follow: an `sbb r,r` on a 64-bit GPR.
4. The result registers are exactly the registers stored through memory. The restore chain is
   the carry arithmetic after the mask that writes such a register, excluding self-subtracts
   (`sbb r,r` / borrow regeneration) and intermediates written to registers that are never
   stored. Its count must equal `limbs`, it must be a well-formed borrow/carry chain, and
   every restored word must be stored after it computes and at or before `last`.
5. If the mask register is still live when a restore word reads it (the mask itself is an
   addend), the mask step joins the second simulation half's accumulate set. This is decoded
   from writes between the mask and the first restore word; it is not a per-object switch.

Refusals: `mod-condsub-x86-zero-limbs`, `-no-borrow-chain`, `-chain-form`,
`-operand-construction`, `-no-restore-mask`, `-restore-mismatch`, `-restore-form`,
`-store-order`.

Observed plans (route records, from the emitter):

```
relation=lt limbs=4 flag=10 mask=11 chain=[2,5,7,10]  restore=[14,16,18,20]                          last=21
relation=le limbs=4 flag=11 mask=12 chain=[5,7,9,11]  restore=[17,19,21,23]                          last=24
relation=lt limbs=6 flag=14 mask=16 chain=[3,6,8,10,12,14] restore=[20,22,27,29,31,33]               last=34
relation=le limbs=6 flag=13 mask=14 chain=[3,5,7,9,11,13]  restore=[17,23,29,31,33,35]               last=36
```

(Printed on one line each by the emitter; wrapped here for width.)

### 3.2 Statement and route (`src/tools/emit.rs`)

The existing `Conclusion::NatRemainder` parse, `mod_condsub_preamble`, and the ARM
`mod_condsub_close` remain untouched. The x86 path adds:

- `x86_simulation_range(exec, accumulate, from, to)` — the existing `x86_simulation` is now
  `1..last` through it (byte-identical for every existing x86 route).
- `mod_condsub_x86_flag` — `SUBGOAL_THEN \`carry_sF <=> n < MOD\`` (Lt) or
  `\`carry_sF <=> MOD <= n\`` (Le) with `DECARRY_RULE` over the first half's accumulator
  relations.
- `mod_condsub_x86_close` — `MOD_CASES`, relation-dependent conditional normalisation
  (`COND_RAND` for Lt; `GSYM NOT_LE`/`COND_SWAP` for Le), `EQUAL_FROM_CONGRUENT_REAL`, then
  the x86 mask reduction (`WORD_BITVAL_EQ_0`, `WORD_NEG_EQ_0`, `WORD_AND_MASK`, then
  `VAL_WORD_BITVAL`/`BITVAL_CLAUSES` after the case split) before `DESUM_RULE` and
  `REAL_INTEGER_TAC`.
- Dispatch: block 1 simulates `1..flag` accumulating the chain, the flag subgoal, block 2
  simulates `flag+1..last` accumulating the restore words (plus the mask when it is live), then
  the close. Every token is the plan's (`flag`, `last`, `limbs`, step numbers) or the parsed
  statement's (`n`, `MOD`, `bits`). No object path, task id, routine name or modulus constant
  selects or parameterises the route.

### 3.3 Files changed

| file | change |
|---|---|
| `src/tools/shape.rs` | `ModCondSubX86`, `classify_mod_condsub_x86`, 4 decode helpers, 7 unit tests (four recognised variants + three refusals) |
| `src/tools/emit.rs` | `x86_simulation_range`, `mod_condsub_x86_flag`, `mod_condsub_x86_close`, x86 dispatch replacing the blanket refusal |

No provenance/axiom machinery, evaluator, setup, object, retrieved problem or benchmark file
was touched. No `.o` file is committed; `.bench/` is not committed.

## 4. Official evaluation (unmodified evaluator, one task per run)

Each task: fresh single-task work dir, `retrieve-problem.py`, emitter `--mode answer`,
`combine-answer-and-setup.py <dir> 1`, `tools/cap.sh --timeout 2400 12G -- bash
run-answers.sh <evaldir> 1`. `free -g` before the suite: **80 GB available**; disk
**170 G** free. One proof at a time, `-j1`. No memory cap fired; peak group RSS was ~0.96 GB,
far below the 12 G per-process cap.

Verbatim `PROFILE` lines (`*.run.outlog`) and judge bytes:

```
eval-20261203_163226  PROFILE x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT 1.066 OK   judge=4f4b ("OK")
eval-20261203_163340  PROFILE x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT 1.465 OK   judge=4f4b ("OK")
eval-20261203_163454  PROFILE x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT 1.035 OK   judge=4f4b ("OK")
eval-20261203_163607  PROFILE x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT 1.457 OK   judge=4f4b ("OK")
```

`cap.sh` summary line of each evaluation run (stderr of the wrapper):

```
cap.sh: group=993642  rc=0 sampled_group_peak_rss_kb=912284  max_process_vmhwm_kb=864496
cap.sh: group=995853  rc=0 sampled_group_peak_rss_kb=922904  max_process_vmhwm_kb=863664
cap.sh: group=998051  rc=0 sampled_group_peak_rss_kb=1002864 max_process_vmhwm_kb=871408
cap.sh: group=1000387 rc=0 sampled_group_peak_rss_kb=945068  max_process_vmhwm_kb=864512
```

Verdict rows (for the orchestrator to append; this receipt does not edit the ledger):

```
x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT,x86,mod,p256_4,official_accepted
x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT,x86,mod,n256_4,official_accepted
x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT,x86,mod,p384_6,official_accepted
x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT,x86,mod,n384_6,official_accepted
```

Emitted answer SHA-256 (the judged artefacts; re-emitted with the final binary, `cmp`
identical to the evaluated files):

```
4ad1ae04cd15efc5c7d01438c46562c3fb342f3f96295cbf6653ed4796fb66ea  x86.bignum_mod_p256_4...answer.txt
39fb3c8bd9884dea03e0a79ca028770ebe25169e25d8e28c156bb010c1dcc401  x86.bignum_mod_n256_4...answer.txt
999cc6fb23c13c4a831b63089968b3bf26113de08a52b1731ca68eaf6427d67a  x86.bignum_mod_p384_6...answer.txt
6634bb55fe1150c85ff0ca33fc9ae7311302f0434ac03d8dede228c5679468b5  x86.bignum_mod_n384_6...answer.txt
```

Emitter binary SHA-256 after the final build:
`emit_x86 d0176d13f398213b5d99a63d482722363b37a5cfe508714f3bd39a91793293e4`,
`emit 77ab09e769385d1509543da91b3c6634265ec7c4cc660e6ad09122b93f5f7e54`.

## 5. Solver by invocation

None. The applied proof bodies of all four answers contain zero occurrences of
`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`csat_refute`. The inlined preamble still contains
`tools/csat_lib.ml`/`tools/bridge.ml` (every `--mode answer` does), but this route invokes
neither. External/SAT solver invocations: **0**.

## 6. No regression

All 125 `official_accepted` rows were re-emitted with the final binary under the same
disclosed-spent union permit the XCII.22 audit uses (union of the `spent` maps under
`research/**/*.json`; 60 ids, covering all 36 held-out accepted rows). Comparison is against
`answer_sha256` in `research/receipts/xcii22-provenance-audit.json`.

```
accepted_rows=125  audit_entries_matching_rows=125  missing_from_audit=0
emitted_and_compared=125  MATCH=121  MISMATCH=4  EMIT_FAILED=0
```

The 121 exact matches include the four XCII.31 ARM answers, whose re-emitted hashes equal
§10 of `xcii31-coverage-cycle.md`:

```
6457dcb3c10ca858c35b2239c8ff5229b3651aa5496a699752967e78d43e82f9  arm.bignum_mod_p256_4...
16ad8304ff4fdcb4b044174c326aaefdc444219767a8d2527f8c11b39264f84f  arm.bignum_mod_n256_4...
9b5dceaabc53dca3b5fdc1937b2c9ce7a925db371dd45b590cf10cc38b183710  arm.bignum_mod_p384_6...
d35a2336115fe3f2fd672ab579197a0fd76d9a9539041b107dcc1013df7a3c81  arm.bignum_mod_n384_6...
```

The four mismatches are the **documented solver-free identity split** (XCII.30 §1: "XCII.21's
evaluated bytes were the solver-free answer, while the audit hashes the full
`inlined_answer`"). For each, the SHA-256 the CLI emits equals
`answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`:

| task | audit `answer_sha256` (want) | emitted (got = XCII.25 previous) |
|---|---|---|
| `arm.bignum_add_p25519` | `6a111aeca4bd365d87da6e24ae904732f0ae1cb87f762ad0e64b77a3372f93f6` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519` | `3523564a9b84717cbf943dbe17e6ef58e46c8bfccf4dd10015f6d62a96339ff0` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519` | `c726f93a51aa49f073557b56a81dedf351c2918eaccf94d61a84a40feb4b9eb8` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519` | `04025ca8e3600a7a7deb42efa388b391af687cf2b42171a5ca8bf8980ed92926` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

These four are ARM `add`/`double`/`neg`/`sub` objects whose ARM code path this cycle did not
touch (`git diff` is confined to the x86 dispatch and the x86 recogniser). The drift is
pre-existing and recorded; it is not a regression from this change.

## 7. Tests and clippy

- `tools/cap.sh 12G -- cargo test --offline`: **924 passed, 0 failed, 6 ignored** across 87
  test-result groups, `rc=0`. Includes 7 new `shape::tests` cases (four recognised variants,
  three refusals) and the unchanged classifier-source guard
  (`the_classifier_source_names_no_routine_and_no_field_constant`).
- `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`: `rc=0`,
  `Finished dev profile`.
- Peak RSS during tests/clippy was under 2 GB; no cap fired.

## 8. Provenance span

Computed with the detector of `tests/provenance_span.rs` (normalise whitespace, drop trivial
lines, longest common contiguous run; threshold 15) against every upstream proof under
`.bench/s2n-bignum/{arm,x86}/proofs/`. Script: `.bench/xcii32/provenance_span.py` (scratch,
git-ignored; it duplicates the committed detector's algorithm).

```
x86.bignum_mod_n256_4  body_lines=48  own=5  other=0
x86.bignum_mod_n384_6  body_lines=48  own=5  other=0
x86.bignum_mod_p256_4  body_lines=47  own=6  other=0
x86.bignum_mod_p384_6  body_lines=47  own=8  other=0
MAX_OVER_ALL=8
```

`other=0` means no foreign upstream proof shares an 8-line window with the answer; the
detector's foreign search is index-based at 8 lines, far below the 15-line threshold. The
upstream x86 proofs were read as inputs and were not edited.

## 9. Remaining obstruction

- **`n256k1_4`** is the fifth x86 fixed-width conditional-subtract object. It is not matched
  by the substring `p256k1`, but it is the secp256k1 *order* and is held out by intent. It was
  not read or emitted; the recogniser would classify it if the policy allowed it, which is
  exactly why the policy does not.
- **521 fold** (`x86.bignum_mod_p521_9`, `n521_9`, `n521_9_alt`; ARM `p521_9`/`n521_9`): not a
  conditional subtract. `p_521 = 2^521 - 1` folds as `(h + l) mod p`; `n_521` needs a quotient
  approximation and a multiply. No recogniser; upstream proofs are 487–550 lines (x86,
  `wc -l`) and 258–299 lines (ARM).
- **Variable-length** (`bignum_mod_p256`, `n256`, `p384`, `n384`, and the `_alt` forms): these
  iterate over a length argument with a loop invariant; upstream proofs are 488–602 lines. The
  fixed-width `_4`/`_6` objects are their special cases, not a route to the loop.
- **Held-out** `25519`/`p256k1`/`sm2` rows: refused by the guard; not attempted.

## 10. Next highest-leverage family (evidence)

**x86 521 fold — `x86.bignum_mod_p521_9` first.** Same statement shape as the four closed here
(`bignum_from_memory (v,9) s = n MOD p_521`), one guard-safe coverage row (family `p521_9`,
`coverage.csv`), and an upstream proof whose reduction region is a single fold rather than a
borrow chain (487 lines, `wc -l`, versus 204–231 for the four just closed). The ARM sibling
(`arm.bignum_mod_p521_9`, 258 lines) has a complete argument to recover, and the x86
`n521_9`/`n521_9_alt` objects extend the same recogniser. It is one recogniser and one close,
like this cycle, rather than a length-indexed loop invariant.

## 11. Reproduction

```
# emitter build
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86

# per task (one task per eval dir, capped, sequential)
cd .bench/s2n-bignum-bench
python3 retrieve-problem.py retrieve --outputdir <WD> --name <TASK>
<mnt>/target/debug/emit_x86 --task <TASK> --mode answer --out <WD>/<TASK>/answer.txt
tools/cap.sh --timeout 600  12G -- python3 combine-answer-and-setup.py <WD> 1
tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <EVALDIR> 1
cat <EVALDIR>/<TASK>.judge.txt

# gates
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
```

Scratch helpers (git-ignored, not committed): `.bench/xcii32/run_one.sh` (single-task
official run), `.bench/xcii32/nonregress.py` (125-row re-emit comparison),
`.bench/xcii32/provenance_span.py` (span numbers), `.bench/xcii32/spent-union.json`
(disclosed-spent emission permit). Answers and logs remain under `.bench/xcii32/`.

## 12. Limits

- The 4 closed tasks are not yet in `coverage.csv`; the ledger is the orchestrator's to
  update after independent verification. No aggregate under `research/axis-a/` was touched.
- The `PROFILE` times are proof-replay times for the compiled answers; they are not a
  throughput claim.
- The non-regression comparison depends on the disclosed-spent permit; without it the default
  develop guard refuses the 36 held-out accepted rows, as designed.

## 13. Independent verification and ledger update

(The brief labels this section "9"; the document already used 9–12, so it is numbered 13.)
Independent re-verification from a fresh state at HEAD `8e7a10b` (branch `staging`), working in
`.bench/verify-xcii32/`; no prior `wd_*` or eval dir was reused. `free -g` before the suite: 81 GB
available; disk 170 G free.

Fresh build (`tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86`, binaries
removed first): `rc=0`, group peak RSS 526204 KB. Fresh binary SHA-256
`emit_x86 7b6f45383f2b42cf74691fd4ba6dd1e75360dd25c1febd77cade586b3c650f87`,
`emit e076f739280383344e68afafaf7d034a603e34a035b4fecf9aff68f7ad1404b0`.

One fresh work dir per task, one eval dir per task, sequential. Emitter route lines:

```
reason=mod-condsub-x86 relation=lt limbs=4 flag=10 mask=11 chain=[2, 5, 7, 10] restore=[14, 16, 18, 20] last=21
reason=mod-condsub-x86 relation=le limbs=4 flag=11 mask=12 chain=[5, 7, 9, 11] restore=[17, 19, 21, 23] last=24
reason=mod-condsub-x86 relation=lt limbs=6 flag=14 mask=16 chain=[3, 6, 8, 10, 12, 14] restore=[20, 22, 27, 29, 31, 33] last=34
reason=mod-condsub-x86 relation=le limbs=6 flag=13 mask=14 chain=[3, 5, 7, 9, 11, 13] restore=[17, 23, 29, 31, 33, 35] last=36
```

`PROFILE` lines, `cap.sh` summary lines, and judge bytes (each judge file is exactly `4f4b` = `OK`,
no trailing newline):

```
eval-20261203_170043  PROFILE x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT 1.042 OK
cap.sh: group=1030103 rc=0 sampled_group_peak_rss_kb=982248 max_process_vmhwm_kb=872464
 eval-20261203_170153  PROFILE x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT 1.059 OK
cap.sh: group=1032209 rc=0 sampled_group_peak_rss_kb=919708 max_process_vmhwm_kb=864940
eval-20261203_170304  PROFILE x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT 1.420 OK
cap.sh: group=1034344 rc=0 sampled_group_peak_rss_kb=1017356 max_process_vmhwm_kb=863724
eval-20261203_170415  PROFILE x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT 1.465 OK
cap.sh: group=1036495 rc=0 sampled_group_peak_rss_kb=880508 max_process_vmhwm_kb=864100
```

Answer SHA-256 (re-emitted from this tree; identical to §4):

```
4ad1ae04cd15efc5c7d01438c46562c3fb342f3f96295cbf6653ed4796fb66ea  x86.bignum_mod_p256_4
39fb3c8bd9884dea03e0a79ca028770ebe25169e25d8e28c156bb010c1dcc401  x86.bignum_mod_n256_4
999cc6fb23c13c4a831b63089968b3bf26113de08a52b1731ca68eaf6427d67a  x86.bignum_mod_p384_6
6634bb55fe1150c85ff0ca33fc9ae7311302f0434ac03d8dede228c5679468b5  x86.bignum_mod_n384_6
```

Anti-cheat audit (`CHEAT_TAC`, `_CORE_CORRECT`, `new_axiom`, `CSAT_TAC`, `CSAT_PROVE`,
`CSAT_REFUTE`): every hit is in the inlined library preamble (applied body starts at line 7274).
Body counts for all six patterns are **0** in all four answers; `_CORE_CORRECT` and `new_axiom` occur
**0** times in the whole file. Preamble hits: `CHEAT_TAC` 1810 (a comment), `CSAT_TAC`
779/793/1745/1770/1791/1800/1819/6557, `CSAT_PROVE` 485/737/777/779/1702, `CSAT_REFUTE`
683/703/727/731/733/749/751/773/836/1703.

Benchmark tree unmodified: `git -C .bench/s2n-bignum-bench status --porcelain=v1
--untracked-files=no` is empty (0 tracked changes; HEAD `e1c88a2`). Only untracked build/log
artefacts are present, as before.

Span (independent detector validated first: it reproduces the audit's `arm.bignum_add_p25519`
`nontrivial=15 own=3 other=0`):

```
x86.bignum_mod_p256_4  nontrivial=47  own=6  other=0  other_file=None
x86.bignum_mod_n256_4  nontrivial=48  own=5  other=0  other_file=None
x86.bignum_mod_p384_6  nontrivial=47  own=8  other=0  other_file=None
x86.bignum_mod_n384_6  nontrivial=48  own=5  other=0  other_file=None
MAX_OVER_ALL=8
```

Regression (125 currently accepted re-emitted with the disclosed-spent permit, compared to the
XCII.22 audit): `accepted_rows=125 MISSING=0 MATCH=121 MISMATCH=4 EMIT_FAILED=0`. The four
mismatches are exactly the documented solver-free identity split, with the emitted hashes equal to
`answer_sha256_previous` (XCII.25): `arm.bignum_add_p25519`, `arm.bignum_double_p25519`,
`arm.bignum_neg_p25519`, `arm.bignum_sub_p25519`. Nothing else moved.

Ledger update written from the fresh artefacts:

- `research/receipts/xcii32-official-eval-mod-condsub.csv`: `Problem,Verdict`, four `OK` rows.
- `research/axis-a/coverage.csv`: the four `x86.bignum_mod_{{p,n}}{{256_4,384_6}}` rows are now
  `official_accepted`, `solver-free`, `structural`; nothing else edited.
- `research/receipts/xcii22-provenance-audit.json`: four entries appended with the emitted
  `answer_sha256`, measured `own_run`/`other_run`/`other_file`/`nontrivial_lines`/`own_upstream`,
  `provenance`/`ledger` `structural`, `arch` `x86`; `counts` = structural 101, ported 27, mixed 1
  (129 tasks). `inference_profiles` regenerated with `tools/provenance_profiles.sh --write` after
  `--check` was clean; `--check` is clean again (29 measured, 100 unmeasured, 129 accepted).
- Aggregates regenerated by `.bench/ledger-gen32/gen_aggregates.py` from `coverage.csv`:
  accepted 129, unsupported 769, ARM 60, x86 69, `mod` `65,8,57`, family `p256_4`/`n256_4`/
  `p384_6`/`n384_6` each `2,2,0`.
- `research/axis-a/REPORT.md`: 129/898 = 14.37%; accepted `mod` 8.
- `tests/axis_a_ledger.rs`: `xcii32-official-eval-mod-condsub.csv` added to the receipt list;
  125 → 129 in the three accepted-total assertions; the four task ids added to the solver-free
  set; structural 97 → 101.

Gates (`tools/cap.sh 12G --`): `cargo test --offline` **924 passed, 0 failed, 6 ignored** across
87 groups, `rc=0`, peak group RSS 222144 KB; `cargo clippy --offline --all-targets -- -D warnings`
`rc=0` (`Finished dev profile`).

Discrepancies from the original cycle: none in the judged artefacts. The freshly built `emit_x86`
SHA-256 (`7b6f4538…`) differs from §4's `d0176d13…` because Rust debug binaries are not
bit-reproducible across builds; the four answer files are byte-identical to the hashes §4 records,
and those are what the evaluator judges. The generated `inference_profiles.coverage.note` still
prints the hard-coded phrase "the other 92 accepted structural tasks" while the numeric
`not_measured` is 100; that prose was already stale before this change (92 against 96) and the
block is generated data, so it was not hand-edited — the numeric fields are authoritative.
