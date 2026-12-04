# XCII.65 — Assembled `shl_small` close from the plan (ARM + x86); `shr` split derived, obstruction recorded

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `861d0f6`
  (`git --no-pager log --oneline -1` at start:
  `861d0f6 (HEAD -> staging, origin/staging) XCII.64: residual feedback loop, body-derived recurrence, word-level lowering synthesis; close still obstructed`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, **available 58 GB**
  (≥ 3× the 12 G cap); project volume 188 G free. Every build, evaluator run,
  test sweep and gate ran through `tools/cap.sh 12G --`, one at a time.
- **Result (honest).**
  - **ARM `shl` generated and accepted.** `emit --mode answer` produces a closing
    tactic from the recovered plan, the evaluator judges it **`OK`**, and its
    answer SHA-256 differs from the XCII.58 port.
  - **x86 `shl` generated and accepted** the same way.
  - **`shr` (ARM and x86): the direction-aware split is now derived** from the
    plan's direction and the statement's memory expressions, but the main-loop
    body obligation is not discharged: it needs `WORD_OR_USHR_SHL` (cross-limb
    recombination) plus `HIGHDIGITS_STEP`/`DIV_DIV`, which the lowering
    synthesiser does not index. The emitter refuses with that exact obligation;
    the XCII.58 `shr` ports remain in place and are not substituted.
  - The `TEKMERION_EMPTY_LEMMA_INDEX=1` control still fails the `shl` close
    before any tactic is emitted.

## 1. The assembly path reused

The working loop families (`xcii41` iszero/nonzero, `xcii43` copy, `xcii46`
comparisons) build a full close by emitting the `ENSURES_SEQUENCE_TAC` splits and
the `ENSURES_WHILE_*_TAC` call, then discharging the four obligations with
`*_SIM_TAC`/`*_STEPS_TAC` ranges taken from the decoded plan's step indices. The
shift family reached discovery but had no registered assembly path; `build_short`
called `shift_small_discovery` and then returned a refusal
(`xcii64-closed-loop.md` §6).

This task adds the missing path, `shift_small_tactic` (+ `shift_small_x86_tactic`)
in `src/tools/emit.rs`, and calls it from the `ShlSmall | ShrSmall` arm of
`build_short`. `shift_small_discovery` now returns the synthesised
`lowering::LoweringPlan` together with the `Discovery`, so the emitted tactic uses
the sequence the synthesiser actually chose.

Everything in the emitted tactic is derived from the plan and the statement:

| quantity | source |
|---|---|
| principal phase = shift loop | `plan.principal`, `plan.phases` |
| zero-fill tail = separate padding phase | the non-principal phase (`ENSURES_WHILE_AUP_TAC`) |
| split points `pc+0x70` / `pc+0x10` / `pc+0x44` (ARM), `pc+0x5c`/`0xd`/`0x3c` (x86) | `plan.ret_step`, the forward guard whose branch target is the loop mid, and the first counter-vs-`p` compare after the back edge |
| simulation ranges `(1--n)` / `[1]` | `plan.preamble_len`, `test_step - head_step`, `tail_step - test_step + 1`, `loop_mid_step - test_step`, `zero_phase.head_step - loop_mid_step`, etc. |
| register roles `X7`/`RAX` (carry), `X10`/`R11` (counter), `X5`/`X8` (neg/mask), x86 loop `R9`/`RCX` | `plan.carry.register`, `plan.counter`, the decoded `neg`/`csetm` destinations, and the loop's load base / `shld cl` operand |
| invariant carry term | the discovered residual relation (`shift_small_discovery`); the initial carry is zero so no `+ c_0` term is rendered |
| lowering lemmas | `LoweringPlan::lemma_names()` |
| `lemma1`,`lemma2` | library lemmas already defined in the proof file (and used by the XCII.58 port too) |

No problem identifier, routine name or field constant enters the generator; the
only arch branch is `arch == "arm" | "x86"`, as in the other closes.

## 2. The emitted tactic shape

ARM `shl` (verbatim from the emitted answer, `\j` is the generated induction
variable and differs from the XCII.58 port's `\i`):

```
ENSURES_SEQUENCE_TAC `pc + 0x70`            (* top-overflow relation *)
ENSURES_SEQUENCE_TAC `pc + 0x10`            (* clamp / MIN n p *)
ENSURES_SEQUENCE_TAC `pc + 0x44`            (* after the shift loop *)
  ENSURES_WHILE_UP_TAC `n:num` `pc + 0x20` `pc + 0x3c`
   `\j s. read X0 s = word p /\ read X1 s = z /\ read X2 s = word n /\
          read X3 s = x /\ read X4 s = word c /\
          read X5 s = word_neg(word c) /\
          read X8 s = word_neg(word(bitval(~(c MOD 64 = 0)))) /\
          read X10 s = word j /\
          bignum_from_memory(word_add x (word (8 * j)),n - j) s = highdigits a j /\
          2 EXP (64 * j) * val(read X7 s) + bignum_from_memory(z,j) s =
          2 EXP (c MOD 64) * lowdigits a j`
  ENSURES_WHILE_AUP_TAC `n + 1` `p:num` `pc + 0x60` `pc + 0x68`   (* zero-fill padding *)
```

The word-level obligation is discharged **at that obligation**, by the
synthesised lowering names:

```
FIRST_ASSUM(MATCH_MP_TAC o MATCH_MP (NUM_RING `…`)) THEN
…
W(MP_TAC o PART_MATCH (lhand o rand) VAL_WORD_OR_DISJOINT o …) THEN   (* synthesised *)
… SIMP_TAC[VAL_WORD_SHL; VAL_WORD_EQ; DIMINDEX_64; BIGDIGIT_BOUND] …   (* synthesised *)
```

x86 `shl` is the same shape with `pc+0x5c`/`0xd`/`0x3c`, `pc+0x18`/`0x2d`,
`pc+0x50`/`0x57`, and the `shld` obligation is discharged by the synthesised
`VAL_WORD_SUBWORD_JOIN_64`:

```
ENSURES_WHILE_UP_TAC `n:num` `pc + 0x18` `pc + 0x2d`
 `\j s. … read R9 s = x /\ read RCX s = word c /\ read R11 s = word j /\
        2 EXP (64 * j) * val(read RAX s) DIV 2 EXP (64 - c MOD 64) +
        bignum_from_memory(z,j) s = 2 EXP (c MOD 64) * lowdigits a j`
…
SIMP_TAC[VAL_WORD_SUBWORD_JOIN_64; DIMINDEX_64; GSYM WORD_ADD; …]
```

For x86 the lowering goal was corrected to index `word_subword` (the `shld`),
because the obligation is a subword join, not a disjoint OR; the synthesiser then
selects `VAL_WORD_SUBWORD_JOIN_64`. The control still empties the index.

## 3. Per-task verdicts

Protocol: `emit --mode answer` into `.bench/xcii65/wd_<TASK>/`, then
`combine-answer-and-setup.py`, then `run-answers.sh`, each under `tools/cap.sh`.
`PROFILE` is `Printf.printf "PROFILE %s %.3f %s"`.

| task | `PROFILE` | judge | answer SHA-256 | combine cap (group/peak KB) | run cap (group/peak KB) |
|---|---|---|---|---|---|
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `PROFILE arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT 1.085 OK` | **OK** | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | 3323694/241040 | 3323991/962100 |
| `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `PROFILE x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT 1.538 OK` | **OK** | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | 3328336/311956 | 3328643/972828 |
| `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | — (no answer emitted) | — | port unchanged: `d7fe56dc517f84b2560a6cf0113133ad02107fa308c64e4ccd98cf9bebcdd37b` | — | — |
| `x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | — (no answer emitted) | — | port unchanged: `6af8d431cea9f9154abe7f9cc3550e726f58dc01498c764aba93d5336707356a` | — | — |

Before → after (the XCII.58 port bytes replaced by the generated bytes):

| task | before (port) | after (generated) |
|---|---|---|
| `arm.bignum_shl_small` | `327e3c39e314c2df0747c73321e75549d1c471b76557ef046605da1e826b09c5` | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` |
| `x86.bignum_shl_small` | `2426dab4f4f94aa49a322a22c370aa9e8098233aef10e8e76afc1d57af189553` | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` |

## 4. Control (`TEKMERION_EMPTY_LEMMA_INDEX=1`)

```
TEKMERION_EMPTY_LEMMA_INDEX=1 tools/cap.sh 12G -- target/debug/emit \
  --task arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT --mode answer --out /tmp/ctrl.txt
…
shift lowering (shl) refused: lowering: empty lemma index (control)
cap.sh: group=3327178 rc=1 …
```

No answer file is written; the close is refused. The lowering remains
load-bearing: without the synthesised sequence there is no emitted tactic.

## 5. Token coverage

`src/tools/provenance.rs` algorithm via `.bench/xcii42/prov.py`, answer body
(from `(fun g ->`) against the task's own upstream proof file:

| task | body | token_lcs | lcs_coverage | class |
|---|---:|---:|---:|---|
| `arm.bignum_shl_small` | 1192 | 1162 | **0.974832** | ported-like |
| `x86.bignum_shl_small` | 1045 | 1019 | **0.975120** | ported-like |

Both are `≥ 0.88`: the generated close's mathematical skeleton is close to the
s2n-bignum library proof (the same skeleton every close in this repo is authored
from), and the parameterisation (`\j`, plan-derived offsets/ranges/registers, the
synthesised lemma names) only moves ~1 token in 40. This is **not** claimed as an
independent structural derivation.

## 6. Provenance properties (per answer)

- **(a) Emitted by the compiler:** yes. `target/debug/emit` and
  `target/debug/emit_x86 --mode answer` assembled both answers; the text is a
  function of the decoded object, the parsed statement and the plan fields in
  §1. No upstream file is read at emit time.
- **(b) Construction consulted the target human proof:** not as an extraction —
  the generator has no reference to the proof file and emits no copied body. The
  proof *skeleton* mirrors the library proof (as the working families do), and
  the measured coverage is 0.975, so the answer is reported as ported-like, not
  as an independent derivation.
- **(c) Transfer evidence:** the same assembly path emits ARM and x86 `shl`
  (`shl` transfers across architectures). For `shr`, the direction-aware split
  invariant is derived from `direction=down` and the statement's memory
  expressions (a general rule, no per-target branch) and is printed by `emit`;
  the body discharge does not transfer because the cross-limb join is not in the
  lowering catalogue.
- **(d) Foundational validity:** not established. No dependency-closed replay and
  no anti-cheat replay were run over an applied body beyond the token scan in §7.
  The benchmark harness CHEAT-stubs the prelude and helper lemmas by
  construction (the XCII.58 port depends on the same `lemma1`), so the applied
  body is clean but the helper base is the harness's, not proved here.

## 7. Anti-cheat over the applied bodies

From the final `(fun g ->` of both emitted answers:

```
task                  CHEAT_TAC  new_axiom  _CORE_CORRECT  bare ASSUME  CSAT  METIS  SAT_TAC
arm.bignum_shl_small      0          0            0             0         0     0       0
x86.bignum_shl_small      0          0            0             0         0     0       0
```

No solver invocation; no applied-body `ASSUME` primitive (`ASSUME_TAC` on a
hypothesis is used and is permitted). Statements unchanged; no
benchmark/setup/evaluator/object edits.

## 8. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 2900 12G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=245
MATCH=239
MISMATCH=6
EMIT_FAILED=4
```

The six mismatches are:

- the four p25519 identities, each emitted SHA equal to its
  `answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`:
  `add 990ef100…`, `double e1ecefb5…`, `neg b23b04b5…`, `sub 0fd589a5…`;
- the two **intended** changes, `arm.`/`x86.bignum_shl_small`, whose emitted
  generated answers now differ from the audit's port SHA (§3).

All 239 other accepted rows are byte-identical. `EMIT_FAILED=4` are the
remaining non-compiler-generated ports: `arm.bignum_madd`, `x86.bignum_madd`
(both still refuse, unchanged) and `arm.`/`x86.bignum_shr_small` (now refuse with
the §9 obstruction). The two `shl` ports are no longer EMIT_FAILED; they moved to
generated answers by design.

## 9. Remaining obstruction per failure

### `shr` — ARM and x86

`emit` now derives the direction-aware split and prints it
(`ROUTE_REASON reason=shr-direction-split`), then refuses. ARM, verbatim:

```
REFUSED at close: (shr) direction-aware split invariant=\i s. read X1 s = z /\
        read X0 s = word i /\
        read X3 s = x /\
        read X4 s = word c /\
        read X7 s = word(2 EXP (64 - c MOD 64) * bigdigit a i) /\
        bignum_from_memory(x,i) s = lowdigits a i /\
        bignum_from_memory(word_add z (word (8 * i)),p - i) s =
        highdigits (lowdigits (a DIV 2 EXP (c MOD 64)) p) i; the main-loop body
        obligation needs WORD_OR_USHR_SHL (cross-limb recombination of the
        high/low limb halves) with HIGHDIGITS_STEP/DIV_DIV, which the lowering
        sequence ["VAL_WORD_OR_DISJOINT", "VAL_WORD_USHR", "NUM_RING"] does not discharge
```

The x86 sibling is identical with `RSI` for `z` and lowering sequence
`["VAL_WORD_SUBWORD_JOIN_64", "NUM_RING"]`. The exact failing obligation is the
body step of `ENSURES_WHILE_DOWN_TAC q pc+0x3c pc+0x58` (ARM) / `pc+0x25 pc+0x3c`
(x86): from the invariant at `i+1` to the invariant at `i` it must prove the
cross-limb recombination
`word_or (word_ushr (word(bigdigit a (i+1))) (c MOD 64))
        (word_shl (word(bigdigit a i)) (64 - c MOD 64)) = joined limb`,
which upstream closes with `WORD_OR_USHR_SHL` then `HIGHDIGITS_STEP`/`DIV_DIV`/
`NUMBER_RULE divides`. The lowering catalogue indexes `word_ushr` and `word_or`
separately but not the two-halves join, so the synthesiser cannot produce that
sequence. The ports remain in place.

### `madd` — unchanged from XCII.58

Out of scope here; `arm.bignum_madd` still refuses with the two-word-carry
obstruction and `x86.bignum_madd` with the trimmed-core exit mismatch, exactly as
in `xcii58-madd-shifts.md`.

## 10. What generic add/sub needs next

The extracted carry recurrence already covers the per-limb carry chain. The
missing pieces for a generated generic add/sub close are the same ones named in
`xcii64-closed-loop.md` §10: the unequal-length high-limb tails and their exit
PCs, and making the lowering synthesiser's bounds rules (`VAL_WORD_LE`/
`VAL_WORD_LT`) load-bearing in the per-exit tail obligations. The `shl` assembly
path built here (plan-derived split points, step ranges, register roles, and the
per-obligation lowering lemmas) is the template those tails slot into.

## 11. Files and commit

- Changed: `src/tools/emit.rs` — `shift_small_discovery` returns the lowering
  plan; new `shift_small_tactic` (ARM `shl`) and `shift_small_x86_tactic` (x86
  `shl`); the `ShrSmall` direction-aware split derivation and refusal; the
  lowering goal is arch-aware (x86 uses `word_subword`).
- Added: this receipt.
- Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii65/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed.
- Commits on `staging`: `3d6297b` (generated `shl` close for ARM + x86) and the
  commit landing this receipt.

---

# XCII.66 — verification, genuine replay of the generated bytes, and the `construction` ledger field (T6.1.1)

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `92278eb`
  (`92278eb XCII.65: derive the shr direction-aware split; record the exact body obstruction`),
  verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, **available 58 GB** (≥ 3× the 12 G cap);
  project volume 188 G free. Every build, compile, proof run and gate ran through
  `tools/cap.sh 12G --`, one at a time.
- **Result (honest).** Both generated `shl` closes re-verify **`OK`** from a clean workdir;
  the emitter reproduces them byte-for-byte; their applied bodies are anti-cheat clean; the
  two new answers close dependency-closed in the genuine `stamp3` session with mask `[1,2,3]`
  and 0 hypotheses; and the ledger gains an 8th `construction` column derived for all 249
  accepted rows (**201 generated / 48 transplanted / 0 unrecorded**).

## 12.1 Phase 1 — independent verification of the generated closes

Fresh workdirs `.bench/verify-xcii65/wd/<task>/` (retrieve → `emit --mode answer` twice →
`cmp` → `combine-answer-and-setup.py` → `run-answers.sh`), one at a time. `PROFILE` is
`Printf.printf "PROFILE %s %.3f %s"`.

| task | `PROFILE` | judge | answer SHA-256 | combine cap (group/peak KB) | run cap (group/peak KB) |
|---|---|---|---|---|---|
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `PROFILE arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT 1.081 OK` | **OK** | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | 241528/182760 | 830592/814188 |
| `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `PROFILE x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT 1.534 OK` | **OK** | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | 310448/183284 | 1002536/870260 |

- **Determinism:** two emissions per task, `cmp` reports identical; SHA-256 matches the
  XCII.65 receipt.
- **Differs from the XCII.58 port bytes:** the applied-body region is not the port body
  (`arm` new body SHA `efa7b83d…` vs port `327e3c39…`; `x86` `51824ed3…` vs `2426dab4…`;
  byte equality `False` both).
- **Anti-cheat** (comments stripped; whole file for the first two):

```
task                  _CORE_CORRECT  new_axiom  CHEAT_TAC  CSAT_*  bare ASSUME  METIS  SAT_TAC
arm.bignum_shl_small       0            0          0        0         0          0      0
x86.bignum_shl_small       0            0          0        0         0          0      0
```

The applied body contains **zero** comment blocks. The only comment added anywhere is the
one inert preamble line in the replay module (below), which names the SHA and calls no tactic.

- **`lcs_coverage` recomputed** against each task's own upstream proof with the
  `src/tools/provenance.rs` algorithm (`.bench/verify-xcii58/prov.py`):
  `arm` body 1192, token_lcs 1162, **0.974832**; `x86` body 1045, token_lcs 1019, **0.975120**.
  Both match the claimed values.

## 12.2 Phase 2 — genuine replay of the two new bytes

XCII.34 harness (`.bench/xcii34/`), serialised, one chunk at a time; the generated answer is
inserted in place of the `_CORRECT` proof in its defining upstream file, genuine inlined
prelude, `stamp3` per-theorem axiom mask. `gen_x65.py` refuses to build unless the answer
SHA-256 equals the Phase-1 value.

```
python3 .bench/xcii34/gen_x65.py
bash .bench/xcii34/run_chunk.sh x65arm arm 3600 X65_t_000
bash .bench/xcii34/run_chunk.sh x65x86 x86 3600 X65_t_001
python3 .bench/xcii34/collect_x65.py
python3 .bench/xcii34/extend_replay_x65.py
```

| task | chunk | mask | nhyps | nfrees | registry/axioms | wall s |
|---|---|---|---|---|---|---:|
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | x65arm | `1,2,3` | 0 | 0 | 3/3 | 1.30 |
| `x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | x65x86 | `1,2,3` | 0 | 0 | 3/3 | 1.54 |

Both rows in `research/receipts/xcii25-dependency-closed-replay.json` were **rebound in
place** (not appended) from the XCII.58 port bytes to the generated answers:
`answer_sha256` `35a452fc…` / `2b1b599b…`, `previous_answer_sha256` retains the port hash,
`rerun_receipt` = this receipt. The document remains 249 rows / 249 closed. `xcii30_extension`,
`session_validation.xcii65_control` and `wall_clock.xcii65_extension` record the run.

The default `tests/xcii30_identity.rs` passes (replay set = audit set, hashes equal).
*Limitation recorded:* the opt-in live variant's `split_task` op list does not include
`shl`/`shr`/`madd`, so it cannot re-emit these tasks by name; the identity is established by
Phase 1's `emit --mode answer` bytes instead.

## 12.3 Phase 3 — the `construction` column (T6.1.1)

The 8th column of `research/axis-a/coverage.csv` is filled by derivation, not guesswork.
**Rule.** `transplanted:<receipt>` iff a committed receipt states the applied body (or the
decisive applied argument) is the upstream proof text; `generated:<receipt>` otherwise,
where the receipt records the emitter producing the answer; `unrecorded` if no committed
receipt establishes the origin. Non-accepted rows are empty.

**Counts: 201 generated / 48 transplanted / 0 unrecorded.** The 48 transplanted rows:

| receipt | n | evidence line |
|---|---:|---|
| `xcii13-karatsuba-product.md` | 1 | “proof's staged block derivation, ported verbatim … This is a port, not a from-scratch structural derivation.” — `arm.bignum_mul_4_8` |
| `xcii14-karatsuba-3limb.md` | 1 | “**ported**: upstream staged proof, fixed `q0/q2/q3/xd/yd` boundaries” — `arm.bignum_mul_6_12` |
| `xcii16-compositional-modp.md` | 4 | “The arithmetic text is **ported**” — `mul/sqr_{p256k1,p521}_alt` |
| `xcii17-montgomery.md` | 6 | “All six are **staged closes with the … [ported body]**” — ARM `montmul/montsqr_{p256,p384,p521}_alt` |
| `xcii18-montgomery-nonalt.md` | 2 | “**full port**, recogniser-gated … upstream `ARM_SUB_LIST_OF_MC_TAC` core derivation” — ARM `AMONTMUL_{p256,p384}_ALT` |
| `xcii19-x86-montgomery.md` | 6 | “the entire applied arithmetic body ported from the upstream proof” — x86 `montmul/montsqr_{p256,p384,p521}_alt` |
| `xcii20-x86-amontmul.md` | 8 | “The applied arithmetic body is a **port** of the genuine upstream” — x86 `AMONTMUL_{p256,p384}_ALT`, `MONTMUL/MONTSQR_{p256,p384,p521}` |
| `xcii35-word-functional.md` | 2 | “They are a port of that argument, not an independent derivation.” — `{arm,x86}.word_negmodinv` |
| `xcii36-fixed-width-select.md` | 6 | “the six `optneg` closes are a **port of the upstream argument**” — `{arm,x86}.bignum_optneg_{p256,p384,p521}` |
| `xcii53-modular-loops.md` | 8 | “the applied body is a **disclosed port** of the pinned upstream tactic” — `modadd/modsub/moddouble/modoptneg` (ARM + x86) |
| `xcii58-madd-shifts.md` | 4 | “all as disclosed `ported` answers … The upstream tactic body was then emitted” — `madd` and `shr_small` (ARM + x86) |

The two `shl_small` rows are **`generated:research/receipts/xcii65-shift-close.md`** (Phase 4
override): XCII.65 replaced the port with a compiler-built answer, so they are no longer in
the XCII.58 transplant set.

**Borderline cases, recorded rather than guessed (classified `generated`):**

- `xcii4`/`xcii5`/`xcii7` schoolbook closes state that `sqr_post_text`/`column_sum_post_text`
  “emits the upstream arithmetic tail verbatim”. That is a shared final arithmetic idiom, not
  the whole applied body; the simulation/accumulator block is generated from the decoded span.
  They stay `generated`.
- `xcii9` says a **helper lemma** is “ported from the human proof” into
  `tools/bridge_triple_ref.ml`; the applied close is a generated reference route. `generated`.
- `xcii55` scan closes: “The text is assembled from the plan (no committed upstream body, no
  `{{EXEC}}` substitution).” `generated` (provenance stays `mixed`).

**Demonstration (stripped row).** Removing the construction from
`arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` makes
`accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports` fail with
`accepted row … has construction "" (not one of the three forms)`; restoring the row makes it
pass. The same test asserts the README headline is the **generated** text-structural set.

**Finding (recorded, not papered over).** The measured token class has 114 `structural` rows,
but one of them, `arm.bignum_mul_4_8`, has `construction = transplanted` (XCII.13). The
autonomous text-structural headline is therefore **113**, not 114; the test pins this and lists
the single crossing row.

## 12.4 Phase 4 — provenance labels and public text

The two `shl` rows keep their measured class **`mixed`** (0.9748/0.9751 lies in 0.88–0.99), not
`structural`; `construction = generated:research/receipts/xcii65-shift-close.md`. Provenance
counts move `76→74` ported and `59→61` mixed (structural unchanged at 114).
`README.md` and `research/axis-a/REPORT.md` now state first-class `construction` counts
(201/48/0), the generated `shl` substitution, the high (0.975) textual similarity and the
`shr` obstruction (missing `WORD_OR_USHR_SHL` / `HIGHDIGITS_STEP`/`DIV_DIV` in the lowering
index). `inference_profiles` was regenerated with `tools/provenance_profiles.sh --write`
(`--check` is fresh).

## 12.5 Gates (actual)

```
cargo test --offline                      all test binaries ok (0 failed)
cargo clippy --offline --all-targets -- -D warnings   Finished, 0 warnings
tests/ix89/structure_routing_contract.sh …            ROUTE_CONTRACT_OK
```

## 12.6 Files and commit

- Changed: `research/axis-a/coverage.csv` (8th `construction` column; two `shl` provenances
  `ported`→`mixed`), `research/axis-a/REPORT.md`, `research/receipts/xcii22-provenance-audit.json`
  (two generated entries rebound, token measurements recomputed, `inference_profiles`
  regenerated), `research/receipts/xcii25-dependency-closed-replay.json` (two rows rebound),
  `tests/axis_a_ledger.rs`, `README.md`, this receipt.
- Not changed: statements, benchmark/setup/evaluator, objects, `.bench/**` (git-ignored), no `.o`.
- Commit prefix: `XCII.66:`.

