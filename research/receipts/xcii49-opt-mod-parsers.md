# XCII.49 — Opt/mod families: independent re-verification, ledger 217, and the variable-length parser fixes

## 1. Revision, rules and resources

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `019fd42`
  (`git --no-pager log --oneline -1` at start:
  `019fd42 XCII.48: …`). Tree clean.
- `free -g` before the work: total 125, **available 77 GB** (≥ 3× the 12 G cap);
  `/mnt/1tb_kingston` 195 G free.
- Every build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one
  evaluation at a time, one task per directory under `.bench/verify-xcii48/` and
  `.bench/xcii49/wd_<TASK>/`.
- No statement, benchmark, setup, evaluator or object file was changed. Nothing
  under `.bench/` was committed; no `.o`.

## 2. Phase 1 — independent, fresh re-verification of the two optadd closes

`arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` and `x86.bignum_optadd.BIGNUM_OPTADD_CORRECT`
were accepted by the implementing agent. Re-run from scratch: `cargo clean`
(12.0 GiB removed), then `tools/cap.sh 12G -- cargo build --offline --bin emit
--bin emit_x86`; a fresh outputdir per task under `.bench/verify-xcii48/`; the
standard retrieve → `--mode answer` → `combine-answer-and-setup.py <WD> 1` →
`run-answers.sh <EVALDIR> 1` protocol.

| task | `PROFILE` | judge | answer SHA-256 | matches XCII.48 |
|---|---|---|---|---|
| `arm.bignum_optadd.BIGNUM_OPTADD_CORRECT` | `PROFILE arm.bignum_optadd.BIGNUM_OPTADD_CORRECT 0.720 OK` | `OK` | `de11c4456c966751e493abd0e69ac217f8622f05b229573af994804b08313b0f` | yes |
| `x86.bignum_optadd.BIGNUM_OPTADD_CORRECT` | `PROFILE x86.bignum_optadd.BIGNUM_OPTADD_CORRECT 1.002 OK` | `OK` | `0ee083c4feb85a8a458820d9694ca5592c4b8619b49732d16a09d233e12f9c9c` | yes |

Verbatim `cap.sh` summary lines (combine then run):

```
arm combine: cap.sh: group=2703861 rc=0 sampled_group_peak_rss_kb=240272 max_process_vmhwm_kb=182908
arm run:     cap.sh: group=2704008 rc=0 sampled_group_peak_rss_kb=938884 max_process_vmhwm_kb=815512
x86 combine: cap.sh: group=2705431 rc=0 sampled_group_peak_rss_kb=313384 max_process_vmhwm_kb=182920
x86 run:     cap.sh: group=2705587 rc=0 sampled_group_peak_rss_kb=1007012 max_process_vmhwm_kb=867888
```

**Anti-cheat** (both answers). Whole file: `_CORE_CORRECT` 0, `new_axiom` 0,
`CHEAT_TAC` exactly 1 (the inert preamble comment at line 1810). Applied body
(from the final `(fun g ->`): `CHEAT_TAC` 0, `CSAT_` 0, `new_axiom` 0, bare
`ASSUME` 0. No solver invocation.

**Token provenance** recomputed with the `src/tools/provenance.rs` algorithm
(`.bench/xcii42/prov.py`): **range 0.858491–0.876866**, both `< 0.88`.

| task | body | token_lcs | `lcs_coverage` |
|---|---:|---:|---:|
| `arm.bignum_optadd` | 530 | 455 | **0.858491** |
| `x86.bignum_optadd` | 536 | 470 | **0.876866** |

The x86 answer is **close to the 0.88 structural bound** (0.003134 margin). It is
below it, so it is not a defect, but it is the tightest accepted margin in this
family.

## 3. Phase 2 — ledger to 217 and dependency-closed replay

- New verdict CSV `research/receipts/xcii48-official-eval-optadd.csv` (2 `OK`).
- `research/axis-a/coverage.csv` rows for the two optadd tasks:
  `official_accepted` / `solver-free` / `structural`.
- `research/receipts/xcii22-provenance-audit.json`: two entries with the measured
  token fields (`token_run` 50/58, `token_coverage` 0.094340/0.108209,
  `token_lcs` 455/470, `lcs_coverage` 0.858491/0.876866, `own_run` 0/0,
  `nontrivial_lines` 4/4). Counts: **structural 111 / ported 55 / mixed 51**.
  The `inference_profiles` block was regenerated with `tools/provenance_profiles.sh
  --write` (29 measured, 188 unmeasured, 217 accepted).
- `coverage-summary.json`, `coverage-by-op.csv`, `coverage-by-family.csv`
  regenerated from `coverage.csv` by `.bench/ledger-gen48/gen_aggregates48.py`
  (accepted 217, unsupported 681; arm 102, x86 115).
- `research/axis-a/REPORT.md`: **217/898 = 24.16%**. `tests/axis_a_ledger.rs`
  updated (217 accepted, 217 OK rows, structural 111, solver-free set gains both
  optadd tasks, `xcii48-official-eval-optadd.csv` added to the verdict list).

Replay in the genuine `stamp3` session (`.bench/xcii34/` harness, serialised,
one chunk per arch): both answers PASS with mask `[1,2,3]`, 0 hypotheses, 0 free
variables, session registry 3, session axiom count 3.

```
x48arm: X48_TASK arm.bignum_optadd.BIGNUM_OPTADD_CORRECT PASS 1,2,3
x48x86: X48_TASK x86.bignum_optadd.BIGNUM_OPTADD_CORRECT PASS 1,2,3
```

`research/receipts/xcii25-dependency-closed-replay.json` extended to **217 rows**,
`foundational_closure` closed/total **217/217**. `tests/xcii30_identity.rs` (2
tests) passes: the replay set **equals** the audit set, no drift.

## 4. Phase 3 — the parser/classification defects and fixes

Every failure listed by XCII.48 was reproduced, traced to the emitter, and fixed
by **shape**, never by task id. The relevant code is `src/tools/emit.rs`.

### 4.1 `cannot find nonoverlapping shape in query`

`parse_nonoverlapping_at`, `_result_first_at` and `_list_at` accepted only a
numeric count after `8 *`. The variable-length statements write `(z,8 * val k)`.
Fix: `span_extent()` accepts a numeral, `val <ident>`, or `<ident>`; a variable
extent is recorded as `0` (the extent is carried by the parsed conclusion, not by
the `nonoverlapping` decoration).

### 4.2 `not an x86 … task id`

The variable-length families now parse through `parse_short_spec` → `build_short`,
which resolves the object from the **precondition's execution constant**
(`word_object_basename`/`word_object`), not from `x86_family(op, task)`. The
id-keyed gate is bypassed for every family in this block.

### 4.3 `fixed-width family but its postcondition did not parse` (optneg)

The generic `bignum_optneg` is variable-length
(`if p = word 0 \/ a = 0 then a else 2 EXP (64 * val k) - a`), not the fixed-width
`bignum_optneg_pNNN`. It now parses as `VarArith::VarOptNeg` before the
fixed-width refusal.

### 4.4 `not a recognised single-word arithmetic idiom (word-code-after-return)` (sub)

`bignum_sub` mentions `val(C_RETURN s)` inside its carry relation, so the
permissive word parser was claiming it. It now parses as `VarArith::Sub` (whole
postcondition shape) before the word path.

### 4.5 `the copy phases do not both advance upward` (add)

The permissive copy parser read the `lowdigits a (val p) + lowdigits b (val p)`
right-hand side of the carry relation as a copy destination. Fix:
`copy_rhs_is_complete()` requires the `lowdigits … (val <count>)` to stand alone
(closed by `)` followed by `MAYCHANGE`/end); an operand of a larger equation is
rejected. `bignum_add` now parses as `VarArith::Add`.

### 4.6 `returns at offset 0x76 but the postcondition names pc + 0x18` (x86 `_WINDOWS` add)

`short_exit_offset` read the first `pc + n` in the whole statement, which is the
`_WINDOWS` entry offset. Fix: scan only the text after `C_ARGUMENTS [...]`, so
the first offset is the post-state exit. The `_WINDOWS` entry is still read from
the precondition by `short_entry_offset`.

### 4.7 Typed conclusion

`Conclusion::VariableArith { form, result, count, operands }` with a
`VarArith` form (`OptSub`, `OptSubAdd`, `VarOptNeg`, `ModAdd`, `ModSub`,
`ModDouble`, `ModOptNeg`, `Modifier`, `Add`, `Sub`). The destination span must be
`(ptr,val <ident>)`, which excludes every fixed-width arithmetic task (numeric
count), so the 213 previously accepted answers are untouched. `build_short`
analyses the decoded loop and records the close it would need.

## 5. Phase 4 — evaluation of the targets

All 24 targets now **parse into the typed conclusion and reach the close
selection**; the decoder recovers a loop plan for each. No target closes: each
genuinely needs a different mathematical argument (the brief's explicit
"record that instead of forcing a parse"). Nothing was handed to the official
evaluator because a refusal produces no answer.

Per-task verbatim evidence (`.bench/xcii49/wd_<TASK>/emit.log`):

| task | form | decoded plan | remaining obstruction (verbatim tail) |
|---|---|---|---|
| `arm.bignum_add` | add | phases=5 down X0 head=0xc8 test=0xd4 ret=0xdc | carry close across unequal-length tails + 3 exits |
| `x86.bignum_add` | add | phases=5 down RDI head=0xa8 test=0xb2 ret=0xb4 | same |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | add | phases=5 down RDI head=0xc4 test=0xce ret=0xd2 | same (entry 0x18 decoded) |
| `arm.bignum_sub` | sub | phases=5 down X0 head=0xc0 test=0xcc ret=0xd4 | borrow close across tails + 3 exits |
| `x86.bignum_sub` | sub | phases=6 down R8 head=0x56 test=0x9d ret=0xa5 | same |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | sub | phases=6 down R8 head=0x6e test=0xb7 ret=0xc1 | same |
| `arm.bignum_optsub` | optsub | phases=1 down X0 head=0x10 test=0x2c ret=0x34 | real-valued borrow invariant + post-loop conditional |
| `x86.bignum_optsub` | optsub | phases=1 up R9 head=0x11 test=0x2c ret=0x34 | same |
| `arm.bignum_optsubadd` | optsubadd | phases=1 down X0 head=0x18 test=0x38 ret=0x48 | signed add/sub combine over `int_sgn` |
| `x86.bignum_optsubadd` | optsubadd | phases=1 up R9 head=0x1b test=0x36 ret=0x41 | same |
| `arm.bignum_optneg` | optneg | phases=1 down X0 head=0x14 test=0x2c ret=0x3c | conditional two's-complement negation |
| `x86.bignum_optneg` | optneg | phases=1 up R9 head=0x14 test=0x2e ret=0x3a | same |
| `arm.bignum_modadd` | modadd | phases=3 down X6 head=0x5c test=0x78 ret=0x7c | per-limb modular correction (`n`) |
| `x86.bignum_modadd` | modadd | phases=3 up R9 head=0x46 test=0x5a ret=0x5f | same |
| `arm.bignum_modsub` | modsub | phases=2 down X6 head=0x34 test=0x50 ret=0x54 | per-limb modular correction (`n`) |
| `x86.bignum_modsub` | modsub | phases=2 up R9 head=0x28 test=0x3c ret=0x41 | same |
| `arm.bignum_moddouble` | moddouble | phases=2 down X5 head=0x44 test=0x60 ret=0x64 | per-limb modular correction (`n`) |
| `x86.bignum_moddouble` | moddouble | phases=2 up R8 head=0x3d test=0x55 ret=0x5a | same |
| `arm.bignum_modoptneg` | modoptneg | phases=2 up X5 head=0x38 test=0x58 ret=0x5c | modular conditional negation over `n` |
| `x86.bignum_modoptneg` | modoptneg | phases=2 up R11 head=0x2b test=0x49 ret=0x4e | same |
| `arm.bignum_modifier` | modifier | phases=20 up X5 head=0x3a8 test=0x3c4 ret=0x3c8 | full long division mod odd `n` |
| `x86.bignum_modifier` | modifier | phases=20 up RBP head=0x39e test=0x3b2 ret=0x3bd | same |

Close reading (honest): **group 1 (optsub) has the same loop skeleton as the
landed optadd close (ARM head 0x10 / test 0x2c; x86 head 0x11 / test 0x2c)**, so
the parse/dispatch half is done. The proof half is a real-valued borrow invariant
with a post-loop conditional (`if p=0 then m else if n<=m then m-n else
2^(64k)+m-n`) and a `m<n` return — a different algebra from optadd's nat carry.
Reproducing it structurally (the `lcs_coverage < 0.88` rule forbids porting the
upstream proof) was not completed within the bounded attempt. Groups 2–4 and the
stretches need the arguments named above; `modifier` is full long division
(`phases=20`, `0x3cc` bytes) and remains out of scope for a single loop close.

### Token coverage

No Phase-4 target produced an answer, so there is no new-answer `lcs_coverage` to
report for them. The only new answers this cycle are the two optadd closes:
**0.858491 / 0.876866**, both `< 0.88` (x86 near the bound, stated above).

## 6. Non-regression (217 accepted rows)

Re-emitting every accepted row with the final tree
(`.bench/xcii39/nonregress.py`) against the audit:

```
accepted_rows=217
audit_entries_matching_rows=217
missing_from_audit=0 []
emitted_and_compared=217
MATCH=213
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted SHA-256 equals its `answer_sha256_previous` in
`xcii25-dependency-closed-replay.json` (`990ef100…`, `e1ecefb5…`, `b23b04b5…`,
`0fd589a5…`). The two optadd answers still hash to `de11c445…` / `0ee083c4…`.

## 7. Gates

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  rc=0 (all suites ok; provenance_span 9 passed; structure_dispatch 33 passed)

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

`tools/provenance_profiles.sh --check` reports the audit block fresh (29
measured, 188 unmeasured, 217 accepted).

## 8. Commits

- `a98f937` — verify the 2 optadd closes, land the ledger at 217, replay in the
  genuine session (Phase 1–2).
- this commit — the variable-length parser/classification fixes
  (`src/tools/emit.rs`), the regenerated audit profile block, and this receipt.

## 9. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/verify-xcii48/eval_one.sh arm.bignum_optadd.BIGNUM_OPTADD_CORRECT arm
bash .bench/verify-xcii48/eval_one.sh x86.bignum_optadd.BIGNUM_OPTADD_CORRECT x86
python3 .bench/xcii34/gen_x48.py && bash .bench/xcii34/run_chunk.sh x48arm arm 1800 X48_t_000
bash .bench/xcii34/run_chunk.sh x48x86 x86 1800 X48_t_001
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
for t in $(cat .bench/xcii48/targets.txt); do
  arch=${t%%.*}; exe=./target/debug/emit; [ "$arch" = x86 ] && exe=./target/debug/emit_x86
  "$exe" --task "$t" --mode answer --out /tmp/a.txt
done
```
