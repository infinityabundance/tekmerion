# XCII.169 — the pre-store decomposition survives the exit simulation (T11.34.1–T11.34.5)

**Status: the four `madd` inner obligations are still not discharged. The capture
is `Residual` at 4 subgoals (snapshot `2691eb48…`). This change does one real
thing and registers one more. (1) The inner-exit simulation no longer discards
the pre-store arithmetic: the emitted exit now runs a non-discarding step
sequence, so the outer conservation and the accumulator relation are in scope at
the arithmetic residual, and the residual is exactly the conservation goal (the
frame conjuncts are discharged). (2) The machine-semantic `SUBS_LS_*` lemmas are
registered in `research/axis-a/kernel-lemmas.json` and selected into the inlined
library. The pre-store decomposition and the survival of `R` across the store
are proved on paper here; the kernel-level reusable update rule and the
`NESTED_CONSERVATION` application are **not** emitted, so goal 1 remains. The
body congruence witness, the `SUBS` instantiation and the zero-trip epilogue are
also still open. No evaluator is run, no judge `OK`/`PROFILE` is claimed, both
`madd` rows stay `superseded`, the ledger is untouched at 253, and the six
published anchors are byte-identical.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created. No target template and no
`CHEAT_TAC`; the construction is generated from the decoded plan and the typed
relation.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125         101          12           0          10          23
Swap:            125         124           1
```

Available was **23 GB**, so the brief's formula gives `min(12G, 23/3) = 7G`
(and `min(12G, floor(23/3)=7G)`). Every build and capture ran through
`tools/cap.sh … 7G`, one at a time, reusing the stamped image
`.bench/hol-light-stamp3` and the genuine prelude `.bench/xcii34/gen` with no
rebuild. `free -g` at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125         100          19           0           6          24
Swap:            125         125           0
```

The kernel-library check and the full suite stayed ≤ ~8.6 GB sampled group RSS
(reported by `tools/cap.sh`); no cap fired.

## 2. What changed

```
 src/tools/emit.rs                      |  17 +  ( 6 -)   (exit simulation only)
 src/tools/arith_derive/madd_library.rs |   8 +  ( 0 -)   (SUBS roots)
 research/axis-a/kernel-lemmas.json     |   5 +  ( 0 -)   (SUBS prelude entries)
 3 files changed                                          (before receipt/TODO/CHANGELOG)
```

No file is reformatted. The `emit.rs` change is confined to `inner_padown_close`'s
`exit_sim` string.

## 3. Why the exit lost the pre-store arithmetic

`ARM_SIM_TAC` is `REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC
"s0" THEN ARM_STEPS_TAC … THEN ENSURES_FINAL_STATE_TAC …`. Each step runs
`DISCARD_OLDSTATE_TAC s`, which deletes every assumption mentioning a state
variable other than the current one (`arm.ml`, `DISCARD_OLDSTATE_TAC`). The exit
is five steps, so by `s5` the assumptions about `s0` are gone — including the
outer conservation and the accumulator relation that the residual needs. This is
exactly why the XCII.167 goal 1 had only the frame hypotheses and the arithmetic
goal: the arithmetic premises had been discarded, not used.

The fix uses the non-discarding stepper (`ARM_VSTEPS_TAC` =
`ARM_VERBOSE_STEP_TAC`, which does **not** call `DISCARD_OLDSTATE_TAC`) and wraps
it in the same `ENSURES_INIT_TAC`/`ENSURES_FINAL_STATE_TAC` frame and the same
pre-canonicalisation `ARM_SIM_TAC` performs:

```
REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
ARM_VSTEPS_TAC BIGNUM_MADD_EXEC (1--5) THEN ENSURES_FINAL_STATE_TAC THEN
ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[]
```

The captured residual now carries, among its hypotheses:

* `33` — the outer conservation at `s0`
  (`2 EXP (64*i)*(B*h0 + l0) + bignum_from_memory(z,p) s0 = c + S_i(s0)`);
* `35` — the exit accumulator at `s0`
  (`val X6 s0 + B*val X7 s0 + B^2*val X8 s0 = B*h0 + l0 + z_i(s0) + D(s0)`);
* the step facts `read X6 s3 = read X7 s2`, `read X7 s4 = read X8 s3`,
  `read X7 s5 = read X8 s3`, `read X6 s5 = read X7 s2`, and
  `read (memory :> bytes64 (z+8i)) s5 = read X6 s1`.

The frame conjuncts (`bignum_from_memory(x,m) s5 = a`, `… (y,n) … = b`) that the
plain verbose stepper left in the goal are discharged by the pre-canon rewrite,
so the residual is exactly the arithmetic.

## 4. The pre-store decomposition and the survival of `R` (T11.34.1)

This is the mathematical certificate the emitted tactic must still instantiate.
Write `B = 2^64`, `Z = bignum_from_memory(z,p)` and `z_j = val(read (memory :>
bytes64 (z + 8j)))`. The decoded exit (`b.ls` not taken; `str l,[z,k,lsl#3]`;
`mov l,h`; `mov h,c`; `add k,k,#1`) acts at the inner test of the pass whose
outer index is `i`:

```
        pre-store:   Z  = B^i * z_i + R,          R = Σ_{j≠i} B^j z_j
        store:       znew = A MOD B = l
        carry:       C  = B*c + h = A DIV B
        post-store:  Z' = B^i * znew + R
```

where the accumulator after the inner loop is `A = l + B*h + B^2*c`, so
`A = B*C + znew` with `znew = l`. The inner invariant at `progress = 0` gives
`A = C_0 + z_i + D` with `C_0 = B*h0 + l0` and `D = P_i` the pass diagonal.
`NESTED_CONSERVATION` (with `rest = R`, `C = C_0`, `C' = C`) then yields

```
B^(i+1) * C + (B^i * znew + R) = c + (S_i + B^i * P_i)
```

and `S_{i+1} = S_i + B^i * P_i` is the one-term `nsum` append (`NSUM_APPEND_ONE`).
Substituting `Z' = B^i*znew + R` gives exactly the residual goal.

**What is proved and what is not.** The decomposition and survival above are a
paper proof; they are *not yet a kernel lemma or an emitted tactic*. The missing
kernel object is a reusable memory-to-arithmetic update rule

```
bignum_from_memory(base,p) s = B^i * z_i + R
  ==> bignum_from_memory(base,p) (write (bytes64 (base+8i)) (word znew) s)
        = B^i * znew + R
```

proved for arbitrary `base`, `p`, `i` (not a `madd` instance), and then an
`NESTED_CONSERVATION` instantiation with `rest := R` and the `nsum` append. The
change in this ticket is the representation that makes those two steps
*possible*: the premises are now in the residual instead of being discarded.

## 5. The congruence witness (T11.34.2)

Not constructed. With `xy = l + B*h` (the product word pair) and
`A = a0 + B*a1 + B^2*a2`, the carry chain gives `A + xy = A' + B^3*q`;
`ACC_BOUND_3WORD` (already inlined, now carrying the `h0,l0 < B` bounds) gives
`A + xy < B^3`, hence `q = 0` and `A' = A + xy`. The exact residual solver
`arith_derive::defect` was **not** invoked in this change to recover the
witness; the goal-2 residual is unchanged. This is a missing theorem
instantiation, not a missing bound: the bounds are carried (hypotheses `26`,`27`
in the body goal).

## 6. `SUBS_*` registration (T11.34.3)

`SUBS_LS_BRIDGE`, `SUBS_LS_STATE` and `SUBS_WRAP_NOT_NATURAL` are now:

* roots in `MADD_ROOTS` (`src/tools/arith_derive/madd_library.rs`), so they are
  selected into the inlined `madd` answer; and
* recorded in `research/axis-a/kernel-lemmas.json` under `prelude_library`
  (`hyps: 0`, `axiom_mask: [1,2,3]`, matching the XCII.167 genuine-prelude
  replay).

`tools/check_kernel_library.sh` now reports
`roots=22 selected=39 core=30 prelude=9 bytes=25045 sha256=56caefbb…` and
`===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)`. The lemmas are
available to the answer but are **not yet applied**: the decoded prologue
(`csel`/`subs`/`bls` at `pc+0x28…0x38`) still makes the initial PC symbolic, so
goal 3 remains. Registration is the first half of T11.34.3; the instantiation
against the decoded `subs` is open.

## 7. Pointer/index invariant (T11.34.4)

Not completed. The inner summand already reads the operands at the derived
indices `u = (i+1)-n+j` and `v = i-u` (`word_add (word x|y) (word (8*index))`),
so the *mathematical* indexing is correct. The *machine pointer registers*
`X14` (`xx`, incremented by `ldr a,[xx],#8`) and `X15` (`yy`) are not carried in
the invariant, so the certificate that the decoded load reads `a_u`/`b_v` is not
yet a conjunct. This is an insufficient-invariant gap; adding it without a
matching preservation proof would only enlarge the residual, so it is left
unchanged.

## 8. Zero-trip (T11.34.5)

Not emitted. The zero-trip branch is still `ALL_TAC`; the plan is the same
store/conservation mechanism with `P_k = 0` (`CONSERV_ZERO`, already inlined) and
the decoded epilogue `b.ls → innerend` simulated from `pc+0x38`. Goal 4 is the
untouched `ensures` from `pc+16` to `pc+132` under `N_i = 0`.

## 9. The emitted artifact and the per-goal result

Emitter (twice; identical):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out …
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=13508 outer_composed=true summed=["X10"]
wrote … mode=answer … bytes=385373
sha256= c2ff267e8885b4a72a674e584a3f468a43dd227faba3bbcd85f76b5d98eda568
```

Sealed capture against the stamped kernel + genuine prelude, emitted artifact only:

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 7G --timeout 1800 --workdir .bench/xcii169/final
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=2f36057bd7bfbc10a4bfb25c2a6e4ddd08c4545f524e387cbf55e737626daa25
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"2691eb48d514521a0cb43e6b5b635fb77128150ce264b93c5f4b1170490022a4",
  "snapshot_bytes":17547, "verified_close":false}
EMITTED_SUBGOALS=4
```

The snapshot is reproducible across two emissions (`2691eb48…`, 17547 bytes).
It differs from XCII.167's `8db4d45e…` because the residual now *contains* the
pre-store conservation and accumulator; the subgoal count is unchanged.

### 9.1 Per-goal outcome (measured, verbatim heads)

**Goal 1 — inner exit (arithmetic).**

```
word_add (word i) (word 1) = word (i + 1) /\
 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) +
 read (memory :> bytes (word z,8 * p)) s5 =
 c +
 nsum {x9 | x9 < i + 1}
 (\x9. 2 EXP (64 * x9) *
       nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
       (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s5) *
             val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s5)))
```

*Classification:* **missing semantic fact** — the memory-to-arithmetic survival
rule `Z' = B^i*znew + R` (and the `nsum` append); secondarily missing
instantiation of `NESTED_CONSERVATION`. The premises are now present (§3), which
is the representation fix.

**Goal 2 — inner body.**

```
val (read X6 s8) + 18446744073709551616 * val (read X7 s8) +
 340282366920938463463374607431768211456 * val (read X8 s8) =
 18446744073709551616 * h0 + l0 +
 val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
 nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (…) /\
 i' <= MIN (i + 1) m - ((i + 1) - n) /\
 word_sub (word (i' + 1)) (word 1) = word i' /\
 ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)
```

*Classification:* **missing instantiation** — the 192-bit congruence witness for
`EQUAL_FROM_CONGRUENT_REAL` + `ACC_BOUND_3WORD`. The bound is carried; the
witness is not generated.

**Goal 3 — inner initial.**

```
ensures arm (… read PC s = word (pc + 16) … invariant at extent …)
            (… read PC s = word (pc + 80)  … invariant at extent …)
```

*Classification:* **missing instantiation** — the decoded `subs`/`b.ls` flag
premises are not yet attached with `SUBS_LS_STATE` during the prologue
simulation, so the target PC is symbolic. The lemma is registered (§6).

**Goal 4 — zero-trip.**

```
ensures arm (… read PC s = word (pc + 16) …)
            (… read PC s = word (pc + 132) …)
   under  MIN (i + 1) m - ((i + 1) - n) = 0
```

*Classification:* **unsupported reasoning** — the early-return epilogue
simulation with `CONSERV_ZERO` is not emitted.

## 10. The six anchors byte-identical

Live identity guard on the six published anchors
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii169/anchors`):

```
$ sha256sum .bench/xcii169/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt          376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt          376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt          372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt          376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt  373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt  377206 B
```

All six match exactly. The change is confined to the `madd` path (the anchors do
not carry `TEKMERION_MADD_STITCH`, so the enlarged library and the changed exit
never enter them).

## 11. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3600 7G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `FAILED`/`panicked`/`error[` lines; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.18s
cap.sh: group=4045159 rc=0 sampled_group_peak_rss_kb=8291396 max_process_vmhwm_kb=2562316

$ tools/cap.sh --timeout 1800 7G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.66s
cap.sh: group=4068500 rc=0 sampled_group_peak_rss_kb=1354268 max_process_vmhwm_kb=673036
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`) and is not
modified; no ledger/aggregate file is touched.

Kernel-library drift check after the registry addition:

```
$ tools/cap.sh --timeout 1800 7G -- bash tools/check_kernel_library.sh --cap 7G --timeout 1800
  30 expected, 30 printed
  roots=22 selected=39 core=30 prelude=9 bytes=25045 sha256=56caefbb273eedfee473b089e47a9f6b929a649262495e3fbfb9e404c067a5c2
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 12. Honest limits

* **The four `madd` inner obligations are not discharged.** The capture's
  residual is 4 (snapshot `2691eb48…`). The evaluator is not run and no judge
  `OK`/`PROFILE` is claimed; both `madd` rows stay `superseded`.
* **The survival rule is a paper proof, not a kernel lemma.** The decomposition
  `Z = B^i*z_i + R` and `Z' = B^i*znew + R` are derived in §4 but not proved in
  HOL and not emitted. That lemma plus an `NESTED_CONSERVATION` instantiation is
  the concrete next step.
* **The pre-store arithmetic is now retained** (§3), which is the representation
  fix this ticket contributes: before, `DISCARD_OLDSTATE_TAC` deleted it.
* **The congruence witness is not constructed and the solver was not invoked**
  (goal 2). The bounds it needs are carried.
* **The `SUBS_*` lemmas are registered but not applied** (goal 3).
* **The zero-trip epilogue is not simulated** (goal 4).
* **The pointer-register invariant is not carried** (T11.34.4).
* **Scope.** ARM `madd`, base `B = 2^64`; x86 `madd` and family reuse are
  untouched.
* **One commit, pushed to `staging`.** `.bench/` artefacts are git-ignored; no
  `.o` is committed.

## 13. Reproduction

```
free -g
tools/cap.sh --timeout 1200 7G -- cargo build --offline --bin emit
tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 7G --timeout 1800 --workdir .bench/xcii169/final          # EMITTED_SUBGOALS=4, snapshot 2691eb48
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii169/anchors \
  tools/cap.sh --timeout 1500 7G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 1800 7G -- bash tools/check_kernel_library.sh --cap 7G --timeout 1800
tools/cap.sh --timeout 3600 7G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 7G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii169/**`) are git-ignored.
