# XCII.45 — Carried comparison induction and unequal-length padding tails

## 1. Revision, rules and resource check

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `be9567e`.
- `git --no-pager log --oneline -1` at start: `be9567e (HEAD -> staging, origin/staging) XCII.44: replay every accepted answer; independently re-verify the copy acceptances`; tree clean.
- `free -g` before the work: total 125, available **83 GB** (≥ 3× the 12 G cap).
- Every build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one evaluation at a time; one task per working directory under `.bench/xcii45/`.

## 2. Result

**No task in this block is accepted.** All 14 targets were retrieved, emitted and evaluated
one at a time under the official evaluator; every one returns `FAIL`. The Windows object/entry
obstruction is resolved (the Windows targets now reach runtime instead of
`expected one x86 object ... found []`), but the comparison close itself is not discharged:
the first unfinished obligation raises `Failure("remove")` from a hypothesis lookup
(`EXPAND_TAC` / `UNDISCH`-family) in the carried/borrow body. This receipt records the
structural work, the actual verdicts and the obstruction; nothing is claimed as proved.

## 3. Plan extensions (`src/tools/shape.rs`)

| field / helper | meaning |
|---|---|
| `LoopPhase.source_loads: usize` | distinct base registers the phase body loads from |
| `LoopPhase::is_pad_tail()` | true when the body reads exactly one source region: an unequal-length padding tail that consumes the remaining limbs of the longer operand after the shorter is exhausted |
| `distinct_load_bases(...)` | recovers `source_loads` from the decoded body |
| `detect_carried(...)` (rewritten) | the accumulator is carried when the exit block reads it; this now covers the x86 `neg`/`sbb` fold as well as the ARM `cmp acc,xzr` test, so `carried = Some(RAX)` for `x86.bignum_eq` as well as `Some(X5)` for ARM |

Observed plan classification (verbatim `ROUTE_REASON`):

```
reason=compare-close relation=Eq arch=arm phases=3 pad=[true, true, false] exits=[92]  windows=false entry=0x0
reason=compare-close relation=Eq arch=x86 phases=3 pad=[true, true, false] exits=[66]  windows=false entry=0x0
reason=compare-close relation=Lt arch=arm phases=4 pad=[false, true, false, true] exits=[68, 132] windows=false entry=0x0
reason=compare-close relation=Lt arch=x86 phases=4 pad=[false, true, false, true] exits=[56, 107] windows=false entry=0x0
reason=compare-close relation=Lt arch=x86 phases=4 pad=[false, true, false, true] exits=[70, 123] windows=true  entry=0xe
```

The equality plan has two padding/reduction tails and one carried common walk; the ordered
plan has two common borrow walks and two padding tails, exactly as the `is_pad_tail`
classification reports.

## 4. Emitter extensions (`src/tools/emit.rs`)

- `word_object`: a base ending in `_windows` resolves to `<stem>.obj` (the Windows ABI
  object), not `<base>.o`.  The entry offset is read from the declared precondition and the
  slice is entered with `disasm::enter_at(entry)`.
- `short_entry_offset` / `short_pc_offsets`: parse `read PC/RIP s = word(pc + n)` from the
  pre-state and every exit from the post-state.  Entry selection is gated to `_windows`
  because several non-Windows statements spell the post-state `s` (not `s'`), and an
  ungated parse took the exit for an entry and truncated the loop.
- `eq_tactic`: three-phase equality close (two reduction tails, one carried downward walk),
  invariants generated from the plan, no id/routine/family branching.
- `order_tactic`: four-phase ordered close (two common borrow walks, two padding tails),
  with the minuend/subtrahend orientation fixed by the parsed relation and the padding
  phases selected by `is_pad_tail`.

`Conclusion::BignumCompare` is dispatched by relation only; the classifier source names no
routine, theorem prefix, family token or field constant, and the structure guard is green
(§8).

## 5. Verdicts

All evaluations used `.bench/xcii45/wd_<TASK>/` and the standard
retrieve → `--mode answer` → `combine-answer-and-setup.py <WD> 1` → `run-answers.sh <EVALDIR> 1`
protocol, one task at a time under `tools/cap.sh`.

| target | `PROFILE` | obstruction |
|---|---|---|
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | `0.628 FAIL` | `ANSWER_EXCEPTION: Failure("remove")` |
| `x86.bignum_eq.BIGNUM_EQ_CORRECT` | `0.860 FAIL` | `Failure("remove")` |
| `arm.bignum_lt.BIGNUM_LT_CORRECT` | `0.663 FAIL` | `Failure("remove")` |
| `arm.bignum_le.BIGNUM_LE_CORRECT` | `0.666 FAIL` | `Failure("remove")` |
| `arm.bignum_gt.BIGNUM_GT_CORRECT` | `0.666 FAIL` | `Failure("remove")` |
| `arm.bignum_ge.BIGNUM_GE_CORRECT` | `0.680 FAIL` | `Failure("remove")` |
| `x86.bignum_lt.BIGNUM_LT_CORRECT` | `0.896 FAIL` | `Failure("remove")` |
| `x86.bignum_le.BIGNUM_LE_CORRECT` | `0.902 FAIL` | `Failure("remove")` |
| `x86.bignum_gt.BIGNUM_GT_CORRECT` | `0.890 FAIL` | `Failure("remove")` |
| `x86.bignum_ge.BIGNUM_GE_CORRECT` | `0.907 FAIL` | `Failure("remove")` |
| `x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT` | `0.908 FAIL` | `Failure("remove")` |
| `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | `0.898 FAIL` | `Failure("remove")` |
| `x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT` | `0.904 FAIL` | `Failure("remove")` |
| `x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT` | `0.897 FAIL` | `Failure("remove")` |

There is **no answer SHA to report as accepted**; none is claimed.  `0.88` provenance
bounds do not apply because no emitted answer closed.

## 6. The concrete obstruction

- **Windows object/entry is fixed.** `x86.bignum_{lt,le,gt,ge}_WINDOWS_CORRECT` no longer
  fail with `expected one x86 object for bignum_*_windows, found []`.  The `.obj` object is
  selected, the entry is read as `pc + 0xe`, and the two exits as `pc + 0x46` / `pc + 0x7b`
  (for `lt`).  The evaluator therefore reaches the tactic.
- **The close does not discharge.** The emitted tactic passes the official syntactic
  type-check and reaches the first body obligation, then raises `Failure("remove")` from a
  hypothesis lookup in the carried/borrow body (the `EXPAND_TAC`/`UNDISCH` family).  This is
  a proof-side failure, not a kernel disagreement and not a resource cap.  It is the single
  remaining obstruction for all 14 targets: the padding/reduction-tail induction and the
  `CF` borrow chain are structurally emitted from the plan, but the body arithmetic that
  expands the operand values and closes the first word goal is not yet accepted.
- Per the orchestrator's rule 9 this is reported as a stop, not dressed up as a win.

## 7. Non-regression

Re-emitting every accepted row with the current tree and comparing with
`research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=201
missing_from_audit=0 []
emitted_and_compared=201
MATCH=197
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each emitted
SHA-256 is its `answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`
(`990ef100…`, `e1ecefb5…`, `b23b04b5…`, `0fd589a5…`).  No other answer moved.  (The first
non-regression run after entering the slice exposed the ungated entry parse — 12
`EMIT_FAILED` — which was fixed by gating entry selection to the Windows ABI; the counts
above are the final run.)

## 8. Gates and guards

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline           # rc=0
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings  # rc=0
```

- No `CHEAT_TAC` in any applied body (none was evaluated as accepted); no
  `*_CORE_CORRECT` premise, no `new_axiom`, no `ASSUME`; statements unchanged; no
  benchmark/setup/evaluator/object edits; nothing under `.bench/` committed; no `.o`.
- `research/axis-a/` was not edited; the ledger is left for the orchestrator.

## 9. Reproduction

```
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii45/eval_one.sh arm.bignum_lt.BIGNUM_LT_CORRECT arm
bash .bench/xcii45/eval_one.sh x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT x86
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
```

## 10. Best next step

The obstruction is now narrow: the plan supplies the correct phases, pad classification and
carried register for all 14, and the Windows object/entry resolution works.  The next cycle
should isolate the first body obligation (open the emitted answer at the `EXPAND_TAC`/`
UNDISCH` step that raises `remove`) and repair the operand-value expansion for the two
tail shapes; once one ARM ordering closes, the remaining thirteen are the same template with
the relation's minuend/subtrahend orientation.
