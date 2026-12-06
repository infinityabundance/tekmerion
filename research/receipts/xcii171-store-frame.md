# XCII.171 — the within-array non-overlap and the store frame (T11.34.1)

**Status: the two facts that blocked the exit close are now kernel lemmas with
`hyps=0`, mask `[1,2,3]`, and are registered and inlined into the `madd` answer.
`WITHIN_ARRAY_NONOVERLAPPING` derives the pointwise non-overlap of two distinct
destination limbs from `8*p < 2 EXP 64` (and the wrapper
`WITHIN_ARRAY_POINTWISE` has exactly the premise shape the update rule
consumes); `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64` is the whole-array store frame
`read (bytes(base,8*p)) (write (bytes64 (base+8i)) (word znew) s) = B^i*znew + R`,
proved by instantiating `BIGNUM_FROM_MEMORY_UPDATE_64`. The exit still does
**not** close: the sealed capture is `Residual` at 4 subgoals (snapshot
`e79ec552…`, byte-identical to XCII.170), because the residual does not carry a
*state-to-state* frame tying the destination array at `s5` to the written state
at `s1` (the branch and the three `mov`s preserve the array; only the store
touches it). No evaluator is run, no judge `OK`/`PROFILE` is claimed, both
`madd` rows stay `superseded`, the ledger is untouched at 253, and the six
published anchors are byte-identical.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created. No target template and no
`CHEAT_TAC`; the lemmas are constructions from the genuine word/memory prelude.

## 1. Resources (`AGENTS.md` §7a)

`free -g` at task start, before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          97          24           0           5          28
Swap:            125         123           2
```

Available was **28 GB**, so the formula gives `min(12, 28/3) = 9G`. Every run
(lemma replay, kernel-library check, sealed capture, full suite, clippy) went
through `tools/cap.sh … 9G`, one process at a time, reusing
`.bench/hol-light-stamp3` and the genuine prelude `.bench/xcii34/gen` with no
rebuild. Observed group peaks: lemma replay **~160 MB**, kernel-library check
**~44 MB**, capture **~133 MB**, anchors **6.8 GB**, full suite **8.3 GB**,
clippy **1.9 GB**. No cap fired. `free -g` at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125          95          27           0           3          30
Swap:            125         125           0
```

## 2. What changed

```
 research/axis-a/kernel-lemmas.json     | 11 +++++++-   (three prelude entries)
 src/tools/arith_derive/madd_library.rs | 12 ++++++--    (two roots; closure adds the rest)
 tools/madd_prelude_check.ml            | 80 +++++++++   (the three lemmas)
 3 files changed, 99 insertions(+), 4 deletions(-)
```

No file is reformatted and the emitter's exit logic is unchanged; the lemmas are
inlined into the answer by the existing `MADD_ROOTS` closure.

## 3. Lemma 1 (T11.34.1): the within-array non-overlap

The update rule's hypothesis is `nonoverlapping (base+8i,8) (base+8j,8)` for
every other limb `j`. The target statement supplies only the destination array
against code/`x`/`y`, never limb-against-limb. The bound that makes it true is
`8*p < 2 EXP 64`: with `i,j < p` both offsets lie in `[0,8p)`, and
`t ↦ (val base + t) mod 2^64` is injective on `[0,8p)` exactly when
`8p <= 2^64` (otherwise offsets `i`, `i+2^61` name the same address). The form
the prelude supports is its offset rule
`NONOVERLAPPING_MODULO_OFFSET_SIMPLE_BOTH`; the word-level statement proved is

```
!base:int64 p i j:num.
   8 * p < 2 EXP 64 /\ i < p /\ j < p /\ ~(i = j)
   ==> nonoverlapping (word_add base (word (8 * i)),8)
                      (word_add base (word (8 * j)),8)        [WITHIN_ARRAY_NONOVERLAPPING]
```

The proof splits `i < j` / `j < i`; in each case the offset rule (on naturals,
modulo `2^64`, so wrap-safe) yields `nonoverlapping_modulo (2 EXP 64)`, converted
to the word form by `NONOVERLAPPING_MODULO` and normalised with `WORD_ADD` /
`WORD_VAL` (`word (val base + 8*k) = word_add base (word (8*k))`); the `j < i`
case is the symmetric region. The exact hypothesis shape the update rule needs is

```
!base:int64 p i:num.
   8 * p < 2 EXP 64 /\ i < p
   ==> !j:num. j < p /\ ~(j = i) ==>
       nonoverlapping (word_add base (word (8 * i)),8)
                      (word_add base (word (8 * j)),8)       [WITHIN_ARRAY_POINTWISE]
```

**The bound itself is derivable, not assumed.** From the statement's code-region
non-overlap and `~(p = 0)`, `NONOVERLAPPING_IMP_SMALL_2` gives
`8*p + 148 <= 2 EXP 64`, hence `8*p < 2 EXP 64`. This is exactly the step the
upstream human proof takes (`bignum_madd.ml`: "Get basic bbounds from the
nonoverlapping assumptions"). It is not yet emitted into the tactic (§6).

Measured report lines (verbatim):

```
WITHIN_ARRAY_NONOVERLAPPING hyps=0 mask=[1,2,3] sha256=e4cd03da92362aae266f395f799cacef3f9b0be2e05361a5b0c75dc6b1ed0e76
WITHIN_ARRAY_POINTWISE     hyps=0 mask=[1,2,3] sha256=eac6c8434ea0de4abbcaad3456d2ad5e74a12f8e621f8712e835f4902d9a5416
```

Statement digests are the project convention
(`canon (string_of_term (concl th))`). The block is `tools/madd_prelude_check.ml`
(XCII.171 section); it uses only prelude lemmas, with no `mk_thm`.

## 4. Lemma 2 (T11.34.1): the whole-array store frame

The simulation records the stored limb
(`read (bytes64 (z+8i)) s5 = read X6 s1`) but never ties the whole-array read to
the written state. The reusable frame, obtained by instantiating the XCII.170
rule `BIGNUM_FROM_MEMORY_UPDATE_64` and moving between `bignum_from_memory` and
`read (memory :> bytes (base,8*p))` via `BIGNUM_FROM_MEMORY_BYTES`, is

```
!base:int64 p i znew:num (s:armstate) R.
   i < p /\ znew < 2 EXP 64 /\
   (!j. j < p /\ ~(j = i) ==> nonoverlapping (base+8i,8) (base+8j,8)) /\
   read (memory :> bytes (base,8*p)) s =
      2 EXP (64*i) * val(read (bytes64 (base+8i)) s) + R
   ==> read (memory :> bytes (base,8*p))
         (write (memory :> bytes64 (base+8i)) (word znew) s) =
       2 EXP (64*i) * znew + R                         [BIGNUM_FROM_MEMORY_UPDATE_BYTES_64]
```

`R` is the XCII.170 ghost `Rghost` (`nsum ({j | j < p} DELETE i) (…) s1`): the
unaffected positional contribution. The proof rewrites the goal with
`GSYM BIGNUM_FROM_MEMORY_BYTES`, applies `BIGNUM_FROM_MEMORY_UPDATE_64`, and the
four premises are exactly the hypotheses (the pre-store decomposition is the
whole-array read rewritten). Measured report line (verbatim):

```
BIGNUM_FROM_MEMORY_UPDATE_BYTES_64 hyps=0 mask=[1,2,3] sha256=0efafde1aee27b1c98f14a838ead37690cbfcdfa34bccc28111e25248fb42bda
```

## 5. Instantiation (T11.34.1)

`BIGNUM_FROM_MEMORY_UPDATE_BYTES_64` **is** the instantiation the task asks for:
it substitutes `base = word z`, `znew`, `s = s1`, `R = Rghost` into
`BIGNUM_FROM_MEMORY_UPDATE_64`. The pure-`num` half of the exit step is already
in the selected library and kernel-checked (`hyps=0`, mask `[1,2,3]`):

```
NESTED_CONSERVATION  sha256=9b3628bfada20731deadbdc0dc95b116f6ed34ecd0438914cced976a7f00b136
NSUM_APPEND_ONE      sha256=a4233558681afb07ecef13a90e073853f688b4abf39a41fba675138d22c1da5c
```

with `NESTED_CONSERVATION` concluding, for `B = 2 EXP 64`,
`B EXP (i+1) * C' + (B^i*znew + rest) = c + (S + B^i*D)` from
`A = C + Zi + D`, `A = B*C' + znew`, `B^i*C + (B^i*Zi + rest) = c + S`. With the
store frame giving `rest = R` and `read (bytes(z,8*p)) s5 = B^i*znew + R`, the
exit goal's second conjunct follows. **The gap is what the residual does not
carry**: see §6.

Registration:

* `research/axis-a/kernel-lemmas.json` → `mul_library.prelude_library.lemmas`
  gains the three entries (`hyps: 0`, `axiom_mask: [1,2,3]`, the digests above,
  `recording: research/receipts/xcii171-store-frame.md`);
* `MADD_ROOTS` gains `WITHIN_ARRAY_POINTWISE` and
  `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64`; the closure selects
  `WITHIN_ARRAY_NONOVERLAPPING` and re-selects `BIGNUM_FROM_MEMORY_UPDATE_64`.

`tools/check_kernel_library.sh` before and after:

```
  roots=25 selected=43 core=30 prelude=13 bytes=31985 sha256=56e59c59ea8457228f035df03f33c373e4859fa5be963a367ec4b9c91c692ee7
  selected: …, BIGNUM_FROM_MEMORY_UPDATE_64, WITHIN_ARRAY_NONOVERLAPPING,
            WITHIN_ARRAY_POINTWISE, BIGNUM_FROM_MEMORY_UPDATE_BYTES_64
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

## 6. The exit result (measured) and the remaining goals

Sealed capture of the emitter's artifact, against the stamped kernel and the
genuine prelude:

```
$ tools/cap.sh --timeout 2400 9G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 9G --timeout 1800 --workdir .bench/xcii171/final
emitted tactic: …/emitted.tactic bytes=392635 sha256=63d559025c472a3227192741986fcc612c66d4f2f2685a753b196e23708e7c84
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=2ffa802e466b44765ac55cf17e5c1c610ae930d26d19714ac45052bc4bc28bbd
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5",
  "snapshot_bytes":17729, "verified_close":false}
EMITTED_SUBGOALS=4
```

The artifact grew from 389820 to **392635** bytes only because the answer now
inlines and proves the three new lemmas; the exit tactic itself is unchanged, so
the residual snapshot is **byte-identical** to XCII.170 (`e79ec552…`, 4 goals).
The evaluator is **not** run (not 0 subgoals).

**Why it does not close.** The residual does not carry a state-to-state frame
for the destination array. Concretely, it has the stored-limb fact
(`read (bytes64 (z+8i)) s5 = read X6 s1`, hyp 104) and the step's
`MAYCHANGE … s0 s5` (hyp 117), but never
`read (bytes(z,8*p)) s5 = read (bytes(z,8*p)) (write (bytes64 (z+8i)) (read X6 s1) s1)`.
Without that equality the store frame of §4 cannot be applied at `s5`, so
`read (bytes(z,8*p)) s5` cannot be rewritten to `B^i*znew + R` and
`NESTED_CONSERVATION` cannot advance the outer invariant. The within-array
premise is no longer a blocker at the lemma level (Lemma 1 + its derivable
bound); the remaining blocker is **this array frame**, which is a memory fact the
simulation does not expose. The four goals (verbatim, abbreviated contexts):

1. (inner exit arithmetic; the conservation step)
   ```
   word_add (word i) (word 1) = word (i + 1) /\
   2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) +
   read (memory :> bytes (word z,8 * p)) s5 =
   c + nsum {x9 | x9 < i + 1} (…)
   ```
2. (inner body tail: the accumulated relation at the loop end)
   ```
   val (read X6 s8) + 2^64*val (read X7 s8) + 2^128*val (read X8 s8) =
   2^64*h0 + l0 + val (read (bytes64 (z+8i)) s8) +
   nsum {j | j < MIN (i+1) m - ((i+1) - n) - i'} (…) /\
   i' <= MIN (i+1) m - ((i+1) - n) /\
   word_sub (word (i'+1)) (word 1) = word i' /\
   ((i'+1) MOD 2^64 = 1 <=> i' = 0)
   ```
3. (outer body tail: the typed relation at the body's end)
   ```
   <outer invariant at s> /\
   val (read X6 s) + 2^64*val (read X7 s) + 2^128*val (read X8 s) = … /\
   MIN (i+1) m - ((i+1) - n) <= MIN (i+1) m - ((i+1) - n) /\
   (h0 < 2^64 /\ l0 < 2^64) /\
   read X10 s = word (MIN (i+1) m - ((i+1) - n))
   ```
4. (outer back edge / loop continuation)
   ```
   ensures arm (…) (… 2 EXP (64*(i+1))*(2^64*val(read X7 s)+val(read X6 s)) +
   bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i+1} (…) /\ c < 2 EXP (64*p))
   (MAYCHANGE …)
   ```

## 7. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii171/anchors`):

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match exactly. The change is confined to the `madd` path.

## 8. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3600 9G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `FAILED`/`panicked at`/`error` lines; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.19s
cap.sh: group=8996 rc=0 sampled_group_peak_rss_kb=8267360 max_process_vmhwm_kb=698612

$ tools/cap.sh --timeout 1800 9G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.73s
cap.sh: group=29089 rc=0 sampled_group_peak_rss_kb=1917972 max_process_vmhwm_kb=616000
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 … | wc -l` → `253`) and is not modified; no ledger/aggregate file
is touched.

## 9. Honest limits

* **The exit does not close.** The capture is `Residual` at 4 subgoals
  (snapshot `e79ec552…`). No evaluator, no judge `OK`/`PROFILE`; both `madd`
  rows stay `superseded`.
* **The two blocker lemmas are now real and inlined**, `hyps=0`,
  `mask=[1,2,3]`: the within-array pointwise non-overlap and the whole-array
  store frame. They are the reusable rule the exit step needs.
* **The bound is derivable, not assumed**: `NONOVERLAPPING_IMP_SMALL_2` on the
  statement's code-region non-overlap gives `8*p < 2 EXP 64` (the same step the
  upstream proof takes). It is documented here but **not yet emitted** into the
  tactic.
* **The remaining blocker is the state-to-state array frame** at `s5`, not
  arithmetic and not the within-array premise. The residual carries the stored
  limb and a `MAYCHANGE s0 s5`, but not the whole-array equality across the
  branch/store/`mov`s. Until that equality is exposed (or the exit invariant is
  phrased so the simulation synthesises it), `NESTED_CONSERVATION` cannot
  advance. This is proof plumbing; the mathematics is unchanged.
* **Scope.** ARM `madd`, base `B = 2^64`; x86 `madd` and family reuse untouched.
* **One commit, pushed to `staging`.** `.bench/` artefacts are git-ignored; no
  `.o` is committed.

## 10. Reproduction

```
free -g
# lemmas (against the genuine prelude, not the plain stamp):
bash .bench/xcii171/lemma/run_lemma.sh 9G .bench/xcii171/lemma/final_lemmas.ml
#   → three `hyps=0 mask=[1,2,3]` lines above; ===LEMMA_OK===
tools/cap.sh --timeout 2400 9G -- bash tools/check_kernel_library.sh --cap 9G --timeout 1800
tools/cap.sh --timeout 900 9G -- cargo build --offline --bins
tools/cap.sh --timeout 2400 9G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 9G --timeout 1800 --workdir .bench/xcii171/final     # EMITTED_SUBGOALS=4, snapshot e79ec552
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii171/anchors \
  tools/cap.sh --timeout 1800 9G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3600 9G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 9G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts and the lemma replay live under `.bench/xcii171/**` and
are git-ignored.  The replay body is the committed XCII.171 block of
`tools/madd_prelude_check.ml` (the three lemmas) concatenated with the committed
XCII.170 `BIGNUM_FROM_MEMORY_UPDATE_64` block and a `hyp`/`stamp_of`/`sha256_hex`
report harness; `final_lemmas.ml` is that transient concatenation, not a
tracked file.
