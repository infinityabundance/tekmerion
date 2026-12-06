# XCII.170 — the memory-update survival lemma (T11.34.1)

**Status: the reusable update rule is proved in HOL, `hyps=0`, axiom mask
`[1,2,3]`, and registered in the canonical `madd` library. The exit store's
ghost capture is now emitted: the non-discarding stepper is split after the
branch so the pre-store remainder `R` is captured at `s1`, *before* the store.
The exit still does not close: the sealed capture is `Residual` at 4 subgoals
(snapshot `e79ec552…`). The instantiation of the rule is blocked by two facts
the residual does not carry — the within-destination-array non-overlap the
lemma requires, and the whole-destination-array read at `s5` — so the
`NESTED_CONSERVATION` + `NSUM_APPEND_ONE` step cannot run. No evaluator is run,
no judge `OK`/`PROFILE` is claimed, both `madd` rows stay `superseded`, the
ledger is untouched at 253, and the six published anchors are byte-identical.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created. No target template and no
`CHEAT_TAC`; the construction is generated from the decoded plan and the typed
relation.

## 1. Resources (`AGENTS.md` §7a)

`free -g` at task start, before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125         114           4           0           6          11
Swap:            125         109          15
```

Available was **11 GB**, so the formula gives `min(12, 11/3) = 3G`; the lemma
replay and its early iterations ran through `tools/cap.sh … 3G`, one process at
a time, reusing `.bench/hol-light-stamp3` and the genuine prelude
`.bench/xcii34/gen` with no rebuild. Sampled group peak: **160 MB**
(`max_process_vmhwm_kb=160272`).

The host freed memory before validation; `free -g` was then available **29–30 GB**,
so the validation and sealed captures used the formula's `min(12, 29/3) = 9G`.
`free -g` at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125          95          28           0           2          30
Swap:            125         125           0
```

Peaks under the 9G cap: anchors `4.6 GB`, full suite `8.5 GB`, clippy `1.7 GB`,
capture `1.4 GB`. No cap fired.

## 2. What changed

```
 research/axis-a/kernel-lemmas.json     |   5 +-   (prelude entry)
 src/tools/arith_derive/madd_library.rs |   5 +    (root)
 src/tools/emit.rs                      |  53 +-   (exit split + ghost only)
 tools/madd_prelude_check.ml            |  97 +     (the lemma block)
 4 files changed
```

No file is reformatted. The `emit.rs` change is confined to `inner_padown_close`'s
`exit_sim`.

## 3. The lemma (T11.34.1): `BIGNUM_FROM_MEMORY_UPDATE_64`

Proved against the benchmark's own word/memory prelude (the environment the
`madd` answer runs in), in `tools/madd_prelude_check.ml`:

```
!base:int64 p i znew:num (s:armstate) R.
    i < p /\
    znew < 2 EXP 64 /\
    (!j:num. j < p /\ ~(j = i)
             ==> nonoverlapping (word_add base (word (8 * i)),8)
                                (word_add base (word (8 * j)),8)) /\
    bignum_from_memory(base,p) s =
      2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
    ==> bignum_from_memory(base,p)
          (write (memory :> bytes64 (word_add base (word (8 * i))))
                 (word znew) s) =
        2 EXP (64 * i) * znew + R
```

Measured report line (verbatim):

```
BIGNUM_FROM_MEMORY_UPDATE_64 hyps=0 mask=[1,2,3] sha256=bf813650080354fb75458d95992a07c768d2716c714d531f116a625155c0f272
```

Statement digest `bf813650…` is the project convention (`canon (string_of_term (concl th))`).
The statement is parameterised in `base`, `p`, `i`, width 8; the two required
conditions are `i < p` and the pointwise non-overlap of the single stored word
with every other limb. `znew < 2 EXP 64` is needed for `val(word znew) = znew`.

**Proof.** `bignum_from_memory` is unfolded to its defining `nsum`
(`BIGNUM_FROM_MEMORY`). The pre-state sum is split at `i` with `NSUM_DELETE`
(valid because `i < p`): `nsum S f = f i + nsum (S DELETE i) f`, and the
hypothesis becomes `f i + nsum (S DELETE i) f = f i + R`, hence
`nsum (S DELETE i) f = R`. On the written state the same split gives
`f' i + nsum (S DELETE i) f'`; the touched term is
`f' i = 2^(64i) * znew` (`READ_WRITE_VALID_COMPONENT` +
`VALID_COMPONENT_CONV` for `memory :> bytes64 (base+8i)`, then `VAL_WORD_EQ`),
and every untouched term is unchanged: for `j < p`, `j ≠ i`, the region is
non-overlapping, so `orthogonal_components (bytes64 (base+8i)) (bytes64 (base+8j))`
holds (`ORTHOGONAL_COMPONENTS_BYTES`, `bytes64 = bytes(·,8) :> asword`, the two
`SUB_*` lifts) and the memory lift
(`ORTHOGONAL_COMPONENTS_COMPOSE_RIGHT` with `valid_component memory`) plus
`READ_WRITE_ORTHOGONAL_COMPONENTS` leaves the read unchanged. `NSUM_EQ` then
identifies the untouched sums. The full block, verbatim, is
`tools/madd_prelude_check.ml` (XCII.170 section); the proof is a construction
from the prelude definitions, with no `mk_thm` and no `CHEAT_TAC`.

Registration:

* `research/axis-a/kernel-lemmas.json` → `mul_library.prelude_library.lemmas`
  entry `{id, hyps: 0, axiom_mask: [1,2,3], statement_sha256: bf813650…,
  recording: research/receipts/xcii170-mem-update.md}`;
* `MADD_ROOTS` (`src/tools/arith_derive/madd_library.rs`) gains
  `"BIGNUM_FROM_MEMORY_UPDATE_64"`, so it is selected into the inlined answer.

`tools/check_kernel_library.sh` after the addition:

```
  roots=23 selected=40 core=30 prelude=10 bytes=29170 sha256=c118065b83e15377647a0b60bd57a0e689def088c22b0dde0a4abce10957cd10
  selected: …, SUBS_WRAP_NOT_NATURAL, BIGNUM_FROM_MEMORY_UPDATE_64
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 4. The ghost capture before the store (T11.34.1)

The decoded exit is `b.ne` (step 1, `pc+112 → pc+116`) then `str` (step 2,
`pc+116 → pc+120`), then `mov l,h`, `mov h,c`, `add k,k,#1`. The emitter now
splits the non-discarding stepper after step 1 and ghosts the pre-store
remainder at `s1`:

```
REWRITE_TAC(!simulation_precanon_thms) THEN ENSURES_INIT_TAC "s0" THEN
ARM_VSTEPS_TAC BIGNUM_MADD_EXEC (1--1) THEN
TRY (ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i)
      (\j. 2 EXP (64 * j) *
           val (read (memory :> bytes64 (word_add (word z) (word (8 * j)))))
               (s1:armstate))`) THEN
ARM_VSTEPS_TAC BIGNUM_MADD_EXEC (2--5) THEN ENSURES_FINAL_STATE_TAC THEN
ASM_REWRITE_TAC[] THEN REWRITE_TAC[VAL_WORD_SUB_EQ_0] THEN ASM_REWRITE_TAC[]
```

`Rghost` is the `rest` of `Z(s1) = B^i*Zi(s1) + R`, i.e. the hypothesis of
`BIGNUM_FROM_MEMORY_UPDATE_64`. It is captured **before** the store, so it is
in scope at the arithmetic residual (`Rghost` appears in the residual context).
The `TRY` is a safety net; when it succeeds the residual is unchanged in shape
and count. This is the representation the instantiation needs.

## 5. The exit result (measured)

Sealed capture of the emitter's artifact, twice, against the stamped kernel and
the genuine prelude:

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 9G --timeout 1800 --workdir .bench/xcii170/final2
emitted tactic: …/emitted.tactic bytes=389820 sha256=20904910634053c12e31efeda48a94ae018f2e1c08ceb6f211df28d54ea089fd
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=652fc15b9ecf0c9e047997e4577f5439f1a8c4250af33d21223a91b5b98946cc
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5",
  "snapshot_bytes":17729, "verified_close":false}
EMITTED_SUBGOALS=4
```

The snapshot is reproducible (same `e79ec552…` before and after the
minimal-diff rebuild). It differs from XCII.169's `2691eb48…` only because the
ghost `Rghost` is now in the residual context; the subgoal count is unchanged
(4).

**Why the exit does not close.** Goal 1 (the inner exit arithmetic) is:

```
word_add (word i) (word 1) = word (i + 1) /\
 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) +
 read (memory :> bytes (word z,8 * p)) s5 =
 c + nsum {x9 | x9 < i + 1} (…)
```

Two facts are missing, and neither is the lemma's algebra:

1. **The lemma's non-overlap premise is not in the target statement.** The
   residual carries `contained (z+8i,8) (z,8p)` and
   `nonoverlapping (z+8i,8)` against `[pc,148; x,8m; y,8n]` (hyps 19–22), but
   never `nonoverlapping (z+8i,8) (z+8j,8)` for `j < p`, `j ≠ i`. The
   statement's only non-overlap is the destination array against code/`x`/`y`;
   it does not imply the within-array pointwise non-overlap the lemma requires
   (that needs `8*p <= 2 EXP 64`, which is not assumed). So the rule cannot be
   instantiated on this target without an extra premise.
2. **The whole-destination-array read at `s5` is not carried.** The residual has
   `read (memory :> bytes (z,8*p)) s0`, `… s1` and the goal's `… s5`, but no
   hypothesis ties `s5`'s array to the written state; the simulation records the
   stored limb (`read (bytes64 (z+8i)) s5 = read X6 s1`, hyp 103) and the `x`/`y`
   arrays (`= a`, `= b`), not the whole `z` array. So even with the rule, the
   goal's `Z(s5)` cannot be rewritten to `B^i*znew + R`.

Both are proof plumbing about the memory frame, not the arithmetic the lemma
supplies. The smallest next step is a whole-destination-array frame across the
store (`read (bytes(z,8p)) s5 = read (bytes(z,8p)) (write (bytes64 (z+8i)) v s1)`)
and a premise `8*p <= 2 EXP 64` (or `p < 2 EXP 61`) to discharge the
pointwise non-overlap.

## 6. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii170/anchors`):

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match exactly. The change is confined to the `madd` path.

## 7. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3600 9G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `FAILED`/`panicked at`/`error` lines; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.18s
cap.sh: group=4143405 rc=0 sampled_group_peak_rss_kb=8505580 max_process_vmhwm_kb=2485176

$ tools/cap.sh --timeout 1800 9G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.55s
cap.sh: group=4173603 rc=0 sampled_group_peak_rss_kb=1749860 max_process_vmhwm_kb=702864
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 … | wc -l` → `253`) and is not modified; no ledger/aggregate file
is touched.

## 8. Honest limits

* **The four `madd` inner obligations are not discharged.** The capture is
  `Residual` at 4 (snapshot `e79ec552…`). No evaluator, no judge
  `OK`/`PROFILE`; both `madd` rows stay `superseded`.
* **The lemma is real and registered**, but it is not applied on this target:
  the statement does not supply its non-overlap premise or the `s5` array frame
  (§5).
* **The ghost is emitted, not wasted**: `Rghost` is the pre-store remainder at
  `s1`, captured before the store.
* **`NESTED_CONSERVATION` + `NSUM_APPEND_ONE` are not run** for the same reason:
  without `Z(s5) = B^i*znew + R` the outer invariant cannot be advanced.
* The congruence witness (goal 2), the `SUBS` instantiation (goal 3), the
  zero-trip epilogue (goal 4) and the pointer-register invariant are unchanged
  and still open.
* **Scope.** ARM `madd`, base `B = 2^64`; x86 `madd` and family reuse untouched.
* **One commit, pushed to `staging`.** `.bench/` artefacts are git-ignored; no
  `.o` is committed.

## 9. Reproduction

```
free -g
# lemma (against the genuine prelude, not the plain stamp):
bash .bench/xcii170/lemma/run_lemma.sh 3G .bench/xcii170/lemma/lemma.ml
#   → BIGNUM_FROM_MEMORY_UPDATE_64 hyps=0 mask=[1,2,3] sha256=bf813650…; ===LEMMA_OK===
tools/cap.sh --timeout 1800 9G -- bash tools/check_kernel_library.sh --cap 9G --timeout 1800
tools/cap.sh --timeout 1800 9G -- cargo build --offline --bin emit
tools/cap.sh --timeout 2400 9G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 9G --timeout 1800 --workdir .bench/xcii170/final2     # EMITTED_SUBGOALS=4, snapshot e79ec552
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii170/anchors \
  tools/cap.sh --timeout 1800 9G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3600 9G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 9G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii170/**`) are git-ignored.
