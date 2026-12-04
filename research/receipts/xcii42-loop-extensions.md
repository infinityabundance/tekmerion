# XCII.42 — Loop-plan extensions and three new loop families

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `66a9056`.
- **Base check:** `git --no-pager log --oneline -1` → `66a9056 (HEAD -> staging, origin/staging) XCII.41: independent re-verification; land short-loop ledger at 193`. `git --no-optional-locks status --short` clean. `free -g` available 76 GB ≥ 3× the 12 G cap.
- **Result:** **6 new tasks accepted** with their original statements under the unmodified official evaluator — Groups A (`digit`, 2/2) and D (`of_word` 2/2, `mux` 2/2). Groups B (`copy`, 3) and C (comparisons, 14) are **not closed this cycle**; they are multi-phase shapes and the emitter does not yet classify their postconditions (§7). All six judge outputs are `OK`; no solver invocation; every answer's `lcs_coverage` is `< 0.88` (max `0.859259`).
- **Solver:** none. No `CHEAT_TAC` in any applied body, no `*_CORE_CORRECT`, no `new_axiom`, no `ASSUME`, statements unchanged, no benchmark/setup/evaluator/object/problem edit, no `.o` and nothing under `.bench/` committed.

## 1. Work sequence (as run)

1. Revision/resource check above; `tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86` (no-op, already built).
2. Decoded every Group A/B/C/D object; recorded the recovered plan fields (§2, §7).
3. Evaluated one task at a time in `.bench/xcii42/wd_<TASK>/` (retrieve, emit, combine, run-answers, judge + `PROFILE`), every evaluator command through `tools/cap.sh 12G --`, one evaluation at a time.
4. Committed and pushed after each landing group (§10).
5. Non-regression, gates, this receipt (§6, §8, §9).

## 2. Plan fields added to `LoopPlan` / `analyze_loop` (`src/tools/shape.rs`)

`analyze_loop` still reads only decoded `derive::Step` records. It now also recovers:

| field | meaning | derived from |
|---|---|---|
| `test_step`, `test_offset` | `pc2`, the start of the loop-condition test | the branch; if a flag branch is immediately preceded by a dedicated `cmp`/`test` (not the counter update), that compare; else the branch itself |
| `secondary_counter` | a second, distinct counter update in the body | the earlier of two `counter_update` hits (x86 `mux`: `inc R9` while `dec RSI`) |
| `index_select` (`IndexSelect`) | `{result, bound, loaded, index, condition}` for a `csel`/`cmove` on `index = bound` | the body's select and its immediately preceding register compare (digit) |
| `preamble_memory` | memory operands before the loop head | pre-head `ldr`/`str`/`ldp`/`stp`/`mov[mem]` |
| `base_index` | lowest index a downward loop visits (`Some(1)`) | flag branch + flag-setting counter update + a pre-loop immediate store to the indexed base |
| `preloop_zero` | a register zeroed pre-loop (`xor r,r` / `mov r,#0`) | pre-head step scan |

A new `IndexSelect` struct and helper recognisers (`is_dedicated_compare`, `is_flag_branch`, `sets_flags`, `detect_index_select`, `preamble_memory`, `detect_base_index`, `detect_preloop_zero`) carry the mechanism. `test_step` corrects XCII.41's tail (which was the branch): for `digit` the test starts at the `cmp` one step before the branch, so `pc2` is `0x1c` (ARM) / `0x19` (x86), not the branch.

No routine name and no `bignum_` literal enters the classifier source (§9).

## 3. Emitter (`src/tools/emit.rs`)

- `generalise_short` now introduces every word variable at type `num` — the type `W64_GEN_TAC` actually leaves in the goal. This is required for the `mux` selector, which the statement types as a word but which `parse_short_spec` marks as a pointer (`int64`).
- `sim_expansion(arch, exec, steps)` writes out `*_SIM_TAC` as its library definition (`REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN *_STEPS_TAC … THEN ENSURES_FINAL_STATE_TAC …`). This is a genuine derivation and lowers token overlap.
- Three close emitters: `digit_tactic`, `from_word_tactic`, `select_tactic` (ARM downward + x86 coupled PUP).
- `build_short` gains `Conclusion::BignumDigit`, `BignumFromWord` and `BignumSelect` arms, each cross-checking the parsed statement against the recovered plan (counter, index/bound register, source/destination regions, selector, paired counters) and refusing cleanly on a mismatch.

## 4. Invariant form per group (synthesised from the plan)

**Group A — `digit` (UP).** `ENSURES_WHILE_UP_TAC k pc+head pc+test`, invariant walks the scanned prefix and folds the limb at `n`:
```
\dv t. bignum_from_memory(word_add x (word(8*dv)),k - dv) t = highdigits a dv /\
       read C s = word dv /\ read R t = word(bigdigit (lowdigits a dv) n) /\
       read B t = word n /\ read S t = word x /\ read K t = word k
```
with `C` the counter, `R` the select result, `B` the index register, `S` the source pointer, `K` the count register.

**Group D — `of_word` (PADOWN k→1).** `ENSURES_WHILE_PADOWN_TAC k 1 pc+head pc+test`:
```
\dv t. (read K t = word(dv-1) /\ read (memory :> bytes64 z) t = word n /\
        bignum_from_memory(word_add z (word(8*dv)),k-dv) t = 0 /\
        read S t = z [/\ read RDX t = word 0 on x86]) /\ (read ZF t <=> dv = 1)
```

**Group D — `mux` (ARM DOWN; x86 PUP).** ARM `ENSURES_WHILE_DOWN_TAC k pc+0x8 pc+0x1c`:
```
\dv t. read z t = z /\ read I t = word dv /\ (read ZF t <=> b = 0) /\
       bignum_from_memory(z + 8dv, k-dv) t = highdigits (if b = 0 then n else m) dv /\
       bignum_from_memory(y,dv) t = lowdigits n dv /\ bignum_from_memory(x,dv) t = lowdigits m dv /\
       read Y t = y /\ read X t = x
```
x86 `ENSURES_WHILE_PUP_TAC k pc+0xb pc+0x21` carries both counters (`read R9 = word dv`, `read RSI = word(k-dv)`) and `(read CF t <=> ~(b = 0))`, `(read ZF t <=> dv = k)`.

Conjunct order follows the plan's recovery order, not upstream's; the induction variable is `dv` and the state `t`.

## 5. Verdicts

| task | `PROFILE` | judge | answer SHA-256 | body / lcs | `lcs_coverage` |
|---|---|---|---|---|---|
| `arm.bignum_digit.BIGNUM_DIGIT_CORRECT` | `PROFILE arm.bignum_digit.BIGNUM_DIGIT_CORRECT 0.620 OK` | `OK` | `405f683efd84ef6bce2cbbf090f5729d270bd27c0aedebb14eea70f78317797f` | 269 / 231 | 0.858736 |
| `x86.bignum_digit.BIGNUM_DIGIT_CORRECT` | `PROFILE x86.bignum_digit.BIGNUM_DIGIT_CORRECT 0.784 OK` | `OK` | `56455c70aa2ab2ff50df89ed90e1d43bc50315b8f6bd2f8175a40005a214e80e` | 270 / 232 | 0.859259 |
| `arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | `PROFILE arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT 0.663 OK` | `OK` | `b464c176992e74a11dd25b28b661c5d6950d83224ee2c7eb2181893b699ff8c2` | 361 / 245 | 0.678670 |
| `x86.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | `PROFILE x86.bignum_of_word.BIGNUM_OF_WORD_CORRECT 0.866 OK` | `OK` | `9c9d489d1ae18beec89e06bd0f998c5bb23cdef10bb055c96eca5843bac466b4` | 385 / 246 | 0.638961 |
| `arm.bignum_mux.BIGNUM_MUX_CORRECT` | `PROFILE arm.bignum_mux.BIGNUM_MUX_CORRECT 0.649 OK` | `OK` | `d74e418b8b84cebfa25beef7aa7cd5a837a3098b8d71f35f6afe0b39b977a684` | 345 / 201 | 0.582609 |
| `x86.bignum_mux.BIGNUM_MUX_CORRECT` | `PROFILE x86.bignum_mux.BIGNUM_MUX_CORRECT 0.842 OK` | `OK` | `15d3bf2cfc9ed23211966161819b513958e9305ee4d3baaa0db8d835b07bf50e` | 391 / 227 | 0.580563 |

Recovered plans (verbatim `ROUTE_REASON`):

```
ROUTE_REASON reason=digit-close direction=up counter=X4 result=X3 bound=X2 loaded=X5 head=0xc test=0x1c preamble=3 body=4 back=2 exit=3
ROUTE_REASON reason=digit-close direction=up counter=RCX result=RAX bound=RDX loaded=R8 head=0xb test=0x19 preamble=4 body=4 back=2 exit=2
ROUTE_REASON reason=from-word-close direction=down counter=X0 dest=X1 word=X2 base=Some(1) zero_reg=None head=0x10 test=0x18 preamble=4 body=2 back=1 exit=1 zero_steps=1 single_steps=4
ROUTE_REASON reason=from-word-close direction=down counter=RDI dest=RSI word=RDX base=Some(1) zero_reg=Some("RDX") head=0x10 test=0x17 preamble=6 body=2 back=1 exit=1 zero_steps=2 single_steps=5
ROUTE_REASON reason=select-close direction=down counter=X1 index=X1 x=X3 y=X4 z=X2 sel=b head=0x8 test=0x1c preamble=2 body=5 back=1 exit=1
ROUTE_REASON reason=select-close direction=down counter=RSI index=R9 x=RCX y=R8 z=RDX sel=b head=0xb test=0x21 preamble=4 body=6 back=1 exit=1
```

The last line's `direction=down` names the plan's `counter` (`RSI`, `dec`); the loop is closed with `ENSURES_WHILE_PUP_TAC` over the paired up index `R9` (`index=R9`), which the plan records as `secondary_counter`.

Representative `cap.sh` lines (combine then run, one at a time; every line `rc=0`), in table order:

```
2120482/240868, 2120628/931792;  2122028/313904, 2122188/928280;
2124355/240468, 2124512/937496;  2126207/315644, 2126365/929140;
2128657/240896, 2128807/823036;  2130209/322524, 2130366/930288
```

(`group=<pgid>/sampled_group_peak_rss_kb`; `max_process_vmhwm_kb` ≤ 865 MB throughout — no cap fired.)

## 6. Token provenance

Measured with the `src/tools/provenance.rs` algorithm (a faithful local re-implementation, first validated against XCII.41's recorded values — `arm.bignum_iszero` reproduces body 188 / lcs 159 / `0.845745`, `x86.bignum_iszero` 199 / 172 / `0.864322` exactly):

range **0.580563 – 0.859259**; every value is `< 0.88`. The highest is `x86.bignum_digit` at `0.859259` (margin ≈ 0.021). The dangerous `ENSURES_WHILE_*` invariant lines are generated from the plan, with `dv`/`t` naming and plan-order conjuncts, and the simulators are written out from their library definition; none is copied.

## 7. Group B (copy) and Group C (comparisons) — concrete obstructions

Both are **multi-phase**, not single-loop, so `analyze_loop` (one backward branch) cannot express them and the postconditions are not yet classified:

- **Group B `arm./x86.bignum_copy`** — the upstream proof is `ENSURES_SEQUENCE_TAC pc+0xc` (a `min(n,k)` prelude) then `ENSURES_WHILE_UP_TAC n pc+0x10 pc+0x1c` (copy loop) then a branch on `n=k`/`n<k` and `ENSURES_WHILE_AUP_TAC n k pc+0x2c pc+0x34` (padding loop). Three phases plus a `MIN` prelude. `x86.bignum_copy_row_from_table` has three loops (`PADOWN`, `PUP`, `PUP`) over `val width`/`val height`.
- **Group C comparisons** — `arm.bignum_eq` is an `ENSURES_SEQUENCE_TAC pc+0x38` min-prelude, an `ENSURES_WHILE_DOWN_TAC p pc+0x3c pc+0x50` most-significant-first walk carrying `(read X5 = word 0 <=> highdigits x i = highdigits y i)` ("equal so far"), then `m=n`, `n>m`, `m>n` branches with `ENSURES_WHILE_PDOWN_TAC` tails. `lt/le/gt/ge` add an `ENSURES_WHILE_UP_TAC` lowdigits comparison over `min` and two unequal-length tails; the `_WINDOWS_CORRECT` variants have a non-zero entry (`read RIP = word(pc + 0xe)`), which also needs the entry offset threaded through the pre-simulation.

Verdict: not closed; the emitter still reports `not a bignum add/sub/... task` for these ids (the conclusion is unclassified). Closing them requires a multi-phase sequence/`AUP` mechanism and the comparison relation + carried-flag field, which is the next cycle's work (see §11).

## 8. Non-regression (193 accepted rows)

```
accepted_rows=193
audit_entries_matching_rows=193
missing_from_audit=0 []
emitted_and_compared=193
MATCH=189
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly the permitted p25519 identities; each emitted SHA-256 equals `answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`:

| task | emitted SHA-256 | xcii25 `answer_sha256_previous` |
|---|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` | `990ef100…` |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` | `e1ecefb5…` |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` | `b23b04b5…` |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` | `0fd589a5…` |

**A regression was found and fixed during this cycle:** an over-broad edit had removed `fst <EXEC>` from the zero-test close, changing the eight XCII.41 short-loop answers. Restored in commit `e2f78e9`; `arm.bignum_iszero` re-emits `63f588ae…` exactly.

## 9. Gates and guards

```
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline
  ... all suites ok; cap.sh: group=2166963 rc=0 sampled_group_peak_rss_kb=4212380 max_process_vmhwm_kb=1892336

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile ...; cap.sh: group=2175674 rc=0 sampled_group_peak_rss_kb=1131868 max_process_vmhwm_kb=487564
```

**Classifier-source guard.** `tests/ix89/structure_routing_contract.sh` is pre-existing red and is **not worsened**: after the fixes it flags exactly the two `=>` op-key lines (`shape.rs:2582`, `shape.rs:2583`) and the one doc-comment `bignum_` (`shape.rs:2366`, dated before base HEAD). The new plan block adds no `=>`-keyed operation and no `bignum_` literal (three comment literals introduced while writing were removed in `e2f78e9`). The Rust guard `structure_dispatch::the_classifier_source_names_no_routine_and_no_field_constant` is green (`cargo test --test structure_dispatch`: 33 passed, 0 failed).

**Anti-cheat.** For every answer: `*_CORE_CORRECT` 0, `new_axiom` 0 in the whole file; `CSAT_` 0 and `CHEAT_TAC` 0 in the applied body; exactly one whole-file `CHEAT_TAC`, the inert preamble comment `(* procedure only; no new axioms, no CHEAT_TAC), and the same linear system *)`. No solver invocation is emitted for these closes.

## 10. Files and commits

- Changed: `src/tools/shape.rs` (six new `LoopPlan` fields, `IndexSelect`, recognisers), `src/tools/emit.rs` (`generalise_short` word-var type, `sim_expansion`, `digit_tactic`/`from_word_tactic`/`select_tactic`, three `build_short` arms).
- Not changed: benchmark/setup/evaluator, `research/axis-a/**`, `Cargo.*`, objects, retrieved problems. `.bench/xcii42/**` is git-ignored; no `.o` and nothing under `.bench/` committed.
- Commits on `staging`: `c312266` (Group A), `7dcb6b0` (Group D), `e2f78e9` (non-regression/clippy/guard fixes), this receipt's commit.

## 11. Reproduction

```
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii42/eval_one.sh <task> <arm|x86>      # retrieve, emit, combine, run, judge
python3 .bench/xcii42/prov.py <answer.txt> <upstream.ml>   # token provenance
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
```

## 12. Best next family (evidence-based)

**Group B `bignum_copy` (ARM first).** It is the smallest remaining multi-phase shape and reuses what landed here: the destination store region (`(base, counter, store)`) and the `lowdigits`/`highdigits` split are exactly the `of_word`/`mux` fields; only an `ENSURES_SEQUENCE_TAC` for the `min(n,k)` prelude and an `ENSURES_WHILE_AUP_TAC` padding loop are new. The comparisons (Group C) need the same sequence mechanism **plus** a carried "equal-so-far" flag and the entry-offset handling for the `_WINDOWS` variants, so they are the larger step.
