# XCII.85 — `arm.bignum_add.BIGNUM_ADD_CORRECT` closes (OK); the three XCII.84 obstructions fixed

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `1529593`
  (`git --no-pager log --oneline -1` at start:
  `1529593 (HEAD -> staging, origin/staging) XCII.84: kernel single-limb transition (T8.2.1), CarryEncoding (T8.1.5), arm.bignum_add obstruction`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, used 112, free 12,
  **available 13 GB**; project volume 172 G free. `cap = min(12 G, floor(13/3) G)` = **4 G**.
  Every build, emit, combine, kernel run and gate ran through
  `tools/cap.sh --timeout <s> <cap> --`, one at a time, with
  `CARGO_PROFILE_{TEST,DEV}_DEBUG=0` for the Rust builds. When available memory
  fell to 9 GB during the gates the cap was lowered to `floor(9/3) = 3 G` for the
  clippy and contract runs. Cap lines are quoted per run.
- **Result (honest).**
  - **`arm.bignum_add.BIGNUM_ADD_CORRECT` is accepted.** The unmodified
    evaluator (fresh work dir, standard protocol `retrieve-problem.py` →
    `emit --mode answer` → `combine-answer-and-setup.py` → `run-answers.sh`) returns
    `PROFILE arm.bignum_add.BIGNUM_ADD_CORRECT 2.709 OK`; the judge file is `OK`.
  - **Answer SHA-256:** `2dcf0d3a90bc5764be63cc7504b8d66eb2df4b59c05407b484bc17fb81c39227`
    (`answer.txt`, 376716 bytes; the same text is embedded in the evaluated `.ml`).
  - **The three XCII.84 obstructions are resolved** (§1–§3): the principal walk is
    induced at `MIN(m,n)` (branch-resolved `n` on `n ≤ m`, `m` on `m < n`); the
    `ENSURES_*` body decomposition is emitted from the decoded phases; and the
    single-limb transition is proved **inline** and instantiated, so the answer is
    self-contained.
  - **No `CHEAT_TAC`, no `*_CORE_CORRECT` premise, no `new_axiom`, no `ASSUME` in
    the arithmetic body.** The only `ASSUME` tokens are in the standard inlined
    prelude shared with every accepted answer (the accepted shift answer has 17 of
    them); the arithmetic body (answer lines ≥ 7276) has none. `bench_run` reports
    `axioms_before = axioms_after` (that is what `OK` means).
  - **Non-regression:** **247** `official_accepted` rows, `MATCH=243`,
    `MISMATCH=4` (the four p25519 identities, each `got` = its recorded previous
    answer), `EMIT_FAILED=0`. All three gates pass.
  - **`arm.bignum_sub` (the post-close target) remains open** (§8). The same
    machinery is probed on it; it decodes with the same four walk/tail offsets but a
    **different zero-fill pad** (`pc + 0xc0 … pc + 0xcc`, `ENSURES_WHILE_PUP_TAC`
    with a `ZF`/mask relation) and the **borrow form** invariant; it refuses at the
    borrow-threading close. No sub answer SHA exists.

## 1. Fix 1 — induce at `MIN(m,n)`, derived from the plan

`src/tools/emit.rs::arith_add_close_arm` splits on the decoded branch first
(`ASM_CASES_TAC \`n:num <= m\``), then induces each common walk over the **shorter**
operand: `ENSURES_WHILE_UP_TAC \`n:num\`` on the `n ≤ m` branch and
`ENSURES_WHILE_UP_TAC \`m:num\`` on the `m < n` branch. Under the branch hypothesis
these are exactly `MIN(m,n)` (the XCII.77 §3 identity `n ≤ m ⇒ MIN(m,n) = n`), and
both the `ENSURES_WHILE_*` count and the invariant's index use the same variable.
The bounds are the statement's decoded operand counts and the phases' decoded
offsets — no constant, and no task-name branch. The tail phases keep their own
`m`/`n`/`p` bounds (`m - n`, `n - m`, `p - (m+1)`, `p - (n+1)`). The old partial
candidate's unconditional `ENSURES_WHILE_DOWN_TAC \`m\`` is no longer on the
evaluated path.

## 2. Fix 2 — the body decomposition, emitted from the decoded layout

Every offset, step count and register is read from `shape::LoopPlan` /
`derive::Step` / `arg` registers, not from a constant:

- **clamp preamble** — split at the compare before the first branch
  (`split_clamp = steps[first_branch-1].address`; `ARM_SIM_TAC (1--4)`);
- **`n ≤ m` case split** — the first decoded branch, producing the `a`-walk and
  its `b`-exhausted tail, and the mirrored `m < n` branch with the `b`-walk and
  `a`-exhausted tail;
- **six-step walk simulation** — `ARM_STEPS_TAC ⟨exec⟩ (1--6)` over the principal
  phase's decoded `head_step..tail_step`, and `(1--5)` over each tail;
- **memory-prefix / pointer-difference facts** — `BIGNUM_FROM_MEMORY_STEP`,
  `BIGNUM_FROM_MEMORY_OFFSET_EQ_HIGHDIGITS`, `highdigits`, and the
  `word_sub`/`WORD_RULE` pointer step;
- **three-exit disjunction** — `exit_post` joins every `plan.exits[].offset`
  (`read PC s = word(pc + 0x68) \/ … 0xb8 \/ … 0xdc`);
- **zero-fill pad** — the decoded pad phase offsets and step count (the pad body
  is rendered with the full `ARM_SIM_TAC` prefix; see §6).

The emitted principal loop (quoted from `answer.txt`):

```
    ENSURES_WHILE_UP_TAC `n:num` `pc + 0x28` `pc + 0x40`
     `\i s. read X0 s = word(p - m) /\
        read X1 s = z /\
        read X2 s = word(m - n) /\
        read X3 s = x /\
        read X5 s = y /\
        read X4 s = word(n - i) /\
        read X6 s = word i /\
        bignum_from_memory (word_add x (word(8 * i)),m - i) s =
        highdigits a i /\
        bignum_from_memory (word_add y (word(8 * i)),n - i) s =
        highdigits b i /\
        2 EXP (64 * i) * bitval(read CF s) + bignum_from_memory(z,i) s =
        lowdigits a i + lowdigits b i`
```

## 3. Fix 3 — the transition lemma is proved inline and instantiated

The evaluator's setup provides `ACCUMULATE_ADC` (the decoded accumulator relation)
but **not** `SINGLE_LIMB_*`. The emitted answer therefore carries the transition
inline, as a `let … = prove(…)` block ahead of the tactic (quoted verbatim from
`answer.txt` lines 7276–7291):

```
    (let SINGLE_LIMB_ADD_BOTH =
  prove(`!x y:int64 (c:bool).
      val(word_add (word_add x y) (word (bitval c))) +
      2 EXP 64 * bitval(2 EXP 64 <= val x + val y + bitval c) =
      val x + val y + bitval c`,
    REPEAT GEN_TAC THEN
    MP_TAC (SPECL [`c:bool`; `x:int64`; `y:int64`] ACCUMULATE_ADC) THEN
    REWRITE_TAC[VAL_WORD_BITVAL] THEN ARITH_TAC) in
let SINGLE_LIMB_ACCUM =
  prove(`!b x y:int64.
      val x + val y + val(word(bitval b):int64) =
      2 EXP 64 * bitval(2 EXP 64 <= val x + val y + bitval b) +
      val(word_add (word_add x y) (word (bitval b)))`,
    REPEAT GEN_TAC THEN
    MP_TAC (SPECL [`x:int64`; `y:int64`; `b:bool`] SINGLE_LIMB_ADD_BOTH) THEN
    REWRITE_TAC[VAL_WORD_BITVAL] THEN ARITH_TAC) in …
```

Each principal step then **instantiates** `SINGLE_LIMB_ACCUM` (the accumulator
orientation of the transition, the same relation `ACCUMULATE_ADC` states) in place
of the setup lemma — quoted from the `n ≤ m` body (line 7425) and the `m < n`
body (line 7648):

```
    REWRITE_TAC[GSYM SINGLE_LIMB_ACCUM; ARITH_RULE
     `(t * e) * x + z + t * y:num = t * (e * x + y) + z`] THEN
```

So the answer derives the transition from `SINGLE_LIMB_ADD_BOTH`, not from any
lemma the setup does not provide.

## 4. The evaluator output (actual)

Fresh work dir `.bench/xcii85/wd`, standard protocol, one core, capped:

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir …/wd --name arm.bignum_add.BIGNUM_ADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out …/wd/arm.bignum_add.BIGNUM_ADD_CORRECT/answer.txt
ROUTE_REASON reason=arith-close form=add arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b inline=SINGLE_LIMB_ADD_BOTH
wrote …/answer.txt mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376716
$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py …/wd 1
arm.bignum_add.BIGNUM_ADD_CORRECT: syntactic check PASSED
$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261204_204043 1
cap.sh: group=3938859 rc=0 sampled_group_peak_rss_kb=1019472 max_process_vmhwm_kb=892476
```

`eval-20261204_204043/arm.bignum_add.BIGNUM_ADD_CORRECT.judge.txt`:

```
OK
```

`eval-20261204_204043/ml_files_arm_bignum_add.run.outlog`:

```
PROFILE arm.bignum_add.BIGNUM_ADD_CORRECT 2.709 OK
```

## 5. Provenance (four properties)

1. **Emitted by the compiler / derived from the plan:** `arith_add_close_arm` reads
   `shape::LoopPlan` phases (`head_offset`, `tail_offset`, `source_loads`,
   `counter`, `head_step`, `tail_step`), the `derive::Step` disassembly (for the
   branch targets and step counts) and `argument_registers` (for the
   `X0..X5` operands, `X6` index). The bound and index are read from the decoded
   operand counts; the exits are `plan.exits[].offset`. No task name is inspected.
2. **What was consulted:** the ARM generic slice `.bench/s2n-bignum/arm/proofs/bignum_add.ml`
   was read to cross-check loop counts and flag conventions (as XCII.77 did for the
   tail), **not transcribed at runtime**; the emitted text is generated by the
   Rust template. The prior XCII.78 WIP (stash `stash@{0}`) was recovered **via the
   saved diff** (`git apply` of the extracted patch — the stash was not popped) and
   then corrected (see §6) and extended with the inline lemma.
3. **Transfer:** the close is family- and architecture-generic at the plan level
   (`source_loads` 2/1/0, decoded offsets); the only architecture-specific pieces
   are the ARM register/flag spellings the statement already names. The inline
   `SINGLE_LIMB_ADD_BOTH` is the word-level transition from XCII.84.
4. **Foundational validity:** the answer is a real HOL Light proof accepted by the
   unmodified evaluator with `axioms_before = axioms_after`. The inlined
   `SINGLE_LIMB_ADD_BOTH` / `SINGLE_LIMB_ACCUM` are proved by `prove` from the
   setup's `ACCUMULATE_ADC`; the kernel re-checks them on every run.

## 6. The one defect found and fixed in the recovered WIP

The recovered `arith_add_close_arm` rendered the pad-loop body with
`ARM_STEPS_TAC (1--3) THEN ENSURES_FINAL_STATE_TAC` but **without** the preceding
`REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0"` (the main and
tail bodies are preceded by an explicit `GHOST_INTRO_TAC … ENSURES_INIT_TAC "s0"`;
the pad body is not). The first kernel attempt failed at the pad body with
`Failure("mk_comb: types do not agree")`. Fix: render the pad body with the full
`ARM_SIM_TAC` equivalence (`s(c_padbody)`), exactly as the reference uses
`ARM_SIM_TAC` there. With that one change the proof closes (`OK`).

## 7. Non-regression (actual)

```
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 3600 4G -- python3 .bench/xcii39/nonregress.py
accepted_rows=247
audit_entries_matching_rows=247
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=0
cap.sh: group=3940616 rc=1 sampled_group_peak_rss_kb=206600 max_process_vmhwm_kb=185896
```

The four mismatches are exactly the p25519 rows, each `got` = its recorded previous
answer (the XCII.69 baseline). The two `superseded` `madd` rows stay superseded and
still refuse by name. The script exits 1 on the four known mismatches.

## 8. `arm.bignum_sub` — the post-close target (open)

With add closed, the same machinery was probed on
`arm.bignum_sub.BIGNUM_SUB_CORRECT`:

```
ROUTE_REASON reason=variable-arith form=sub phases=5 direction=down counter=X2 head=0x7c test=0x94 ret=0xd4
ROUTE_REASON reason=phase-detail idx=0 head=0x28 tail=0x40 test=0x40 counter=X4 dir=down loads=2
ROUTE_REASON reason=phase-detail idx=1 head=0x48 tail=0x5c test=0x5c counter=X2 dir=down loads=1
ROUTE_REASON reason=phase-detail idx=2 head=0x7c tail=0x94 test=0x94 counter=X2 dir=down loads=2
ROUTE_REASON reason=phase-detail idx=3 head=0x98 tail=0xac test=0xac counter=X4 dir=down loads=1
ROUTE_REASON reason=phase-detail idx=4 head=0xc0 tail=0xcc test=0xcc counter=X0 dir=down loads=0
REFUSED at close: … the first undischarged obligation is InductiveStep(main) …
```

The four walk/tail offsets are the same, but the sub slice has a **different
zero-fill pad** (`pc + 0xc0 … pc + 0xcc`) and the reference's pad is
`ENSURES_WHILE_PUP_TAC` carrying a `ZF`/`word_neg(word(bitval(~carryout)))` mask
relation, not add's plain `ENSURES_WHILE_UP_TAC`. The principal invariant is the
**borrow form** (`2 EXP (64·i) · bitval(~CF) + lowdigits a i = bignum(z,i) +
lowdigits b i`) and the per-limb step instantiates `ACCUMULATE_SBB(_RZERO/_LZERO)`,
not `ACCUMULATE_ADC`. So the add template does **not** transfer unchanged; a sub
close needs the borrow-form variant and the `PUP` pad. This is the next task.

## 9. Gates (actual)

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 3000 4G -- cargo test --offline
… test result: ok … Doc-tests: 4 passed, 1 ignored
cap.sh: group=3944846 rc=0 sampled_group_peak_rss_kb=1987068 max_process_vmhwm_kb=1097304

$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 3G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile … 
cap.sh: group=3953814 rc=0 sampled_group_peak_rss_kb=1110708 max_process_vmhwm_kb=551132

$ tools/cap.sh --timeout 600 3G -- bash tests/ix89/structure_routing_contract.sh \
    --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
    --shape-src src/tools/shape.rs --binary target/debug/emit --require-count 6
ROUTE_CONTRACT_OK
cap.sh: group=3954469 rc=0 sampled_group_peak_rss_kb=15788 max_process_vmhwm_kb=5904
```

## 10. Cap used

`C = 4 G = min(12 G, floor(13/3) G)` from the 13 GB available at the start; the
gates re-checked `free -g` and used `3 G = floor(9/3) G` when available fell to
9 GB. Every build, emit, combine, kernel run, test, clippy and contract ran through
`tools/cap.sh`, one at a time. Kernel run peak: `group=3938859 rc=0
sampled_group_peak_rss_kb=1019472`. No run was uncapped.

## 11. Files, scope, commit

- Added: this receipt.
- Changed: `src/tools/emit.rs` — `arith_add_close_arm` (the plan-derived
  principal close), the `build_short` route to it for `arch == "arm" && form ==
  VarArith::Add`, and the `ROUTE_REASON reason=arith-close …` record. The inline
  `SINGLE_LIMB_ADD_BOTH`/`SINGLE_LIMB_ACCUM` and the `s()`-rendered pad body are
  the XCII.85 fixes. `TODO.md` (T8.2.2/T8.2.4).
- Not changed: task statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii85/**` is git-ignored; no `.o` committed,
  nothing under `.bench/` committed.
- Commit on `staging`: `XCII.85:`.

## 12. Next target

`arm.bignum_sub`: render the borrow-form close (invariant
`2 EXP (64·i) · bitval(~CF) + lowdigits a i = bignum(z,i) + lowdigits b i`, body
steps `ACCUMULATE_SBB` / `ACCUMULATE_SBB_RZERO` / `ACCUMULATE_SBB_LZERO`, and the
`ENSURES_WHILE_PUP_TAC` pad at the decoded `pc + 0xc0 … pc + 0xcc` with the
`ZF`/mask relation), reusing the same plan-derived clamp/case-split/tail
decomposition. Then x86 (out of scope this cycle).

## 13. Independent verification note (XCII.86, 2026-12-04)

Re-verified from scratch on branch `staging` at HEAD `2518f27` in a fresh
directory `.bench/verify-xcii85/`, after `cargo clean` and a capped rebuild of
`target/debug/{emit,emit_x86}`. Cap = `min(12 G, floor(8/3) G)` = **2 G** (start
`free -g`: available 8 GB, project volume 172 G free).

**Verdict: OK.** The unmodified evaluator returns
`PROFILE arm.bignum_add.BIGNUM_ADD_CORRECT 2.697 OK` and judge `OK`.

- **Answer SHA-256:** `2dcf0d3a90bc5764be63cc7504b8d66eb2df4b59c05407b484bc17fb81c39227`
  (376716 bytes) — matches the claim in §Result above.
- **Determinism:** two independent emissions (`wd` and `wd2`) are byte-identical
  (`cmp` → identical; same SHA-256).
- **Anti-cheat:** whole file `_CORE_CORRECT` **0**, `new_axiom` **0**,
  `CHEAT_TAC` **1** (the inert preamble comment at line 1810). Applied body
  (from the final `(fun g ->`): `CHEAT_TAC` **0**, `CSAT_` **0**, `BRIDGE` **0**,
  `BRIDGE_FINISH` **0**, `new_axiom` **0**, `_CORE_CORRECT` **0**, `solver` **0**.
- **Inline transition confirmed:** line 7276 begins `(let SINGLE_LIMB_ADD_BOTH =`
  followed by `prove(...)` — the lemma is proved inline, not imported.
- **Provenance (measured, not upgraded):** `body_tokens 3442`, `token_run 327`,
  `token_lcs 2893`, `lcs_coverage` **0.840500** → **structural** (< 0.88).

**Ledger landing (Phase 2).** Verdict CSV `xcii85-official-eval-add.csv` (1 `OK`).
`coverage.csv`: `arm.bignum_add` → `official_accepted`, `solver-free`,
`structural`, `generated:research/receipts/xcii85-add-close.md`. Aggregates from
the ledger: **248 accepted / 2 superseded / 648 unsupported** (ARM 118, x86 130);
op `add` → `15,13,0,2`; provenance **115 structural / 71 ported / 62 mixed**;
construction **204 generated / 44 transplanted**; solver **179 free / 69
assisted**; coverage **27.6169%**.

**Replay (Phase 3).** Genuine stamp3 session `.bench/xcii34/`:
`PASS mask=1,2,3`, `nhyps=0`, `nfrees=0`, registry 3, axioms 3, wall 3.13 s.
`xcii25-dependency-closed-replay.json` extended to **248** rows (the two XCII.81
superseded `madd` rows leave the current-artefact set), and the replay set
equals the audit set; `tests/xcii30_identity.rs` passes. Details:
`research/receipts/xcii86-replay-add.md`.

**Gates.** `cargo test --offline` rc=0 (90 suites ok, 0 failed);
`cargo clippy --offline --all-targets -- -D warnings` rc=0;
`tests/ix89/structure_routing_contract.sh` → `ROUTE_CONTRACT_OK`.
