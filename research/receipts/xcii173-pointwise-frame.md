# XCII.173 — the pointwise destination frame (T11.37.1–T11.37.3)

**Status: the pointwise destination-frame lemma is proved and registered
(`hyps=0`, mask `[1,2,3]`), and `exit_arith` now invokes it and instantiates
`NESTED_CONSERVATION` instead of only rewriting. The exit still does **not**
close: the sealed capture is `Residual` at 4 subgoals, snapshot `e79ec552…`
(byte-identical to XCII.170–172), because the residual does not expose the
pointwise preservation `z_j(s5) = z_j(s1)` for `j ≠ i`, the register
`X7`/`X8` preservation needed for `A = B*C' + z_new`, or the `nsum` transport
`N_{i+1}(s5) = N_i(s1) + B^i*D`. No evaluator is run, no judge `OK`/`PROFILE`
is claimed, both `madd` rows stay `superseded`, the ledger is untouched at 253,
and the six published anchors are byte-identical.**

Branch `staging`, base `7e37534` (clean, pushed). One commit adds this receipt,
the lemma, its registration, the emitter change, and the `TODO.md` /
`CHANGELOG.md` notes. No branch is created. No target template, no `CHEAT_TAC`;
the lemma is a construction from the genuine word/memory prelude.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **110 GB**, far above `3 × 3G`):

```
              total        used        free      shared  buff/cache   available
Mem:             125          14         109           0           1         110
Swap:            125           6         119
```

`free -g` after the last run (available **112 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          13         109           0           3         112
Swap:            125           6         119
```

Every compiling / proof / test / capture command went through
`tools/cap.sh`, one process at a time (`-j1`, `--test-threads=1`), reusing
`.bench/hol-light-stamp3` and the genuine prelude `.bench/xcii34/gen` with no
HOL rebuild. Caps: **3G** for the kernel/library/capture runs, **4G** for the
Rust builds and the full test/clippy runs. No cap exceeded 4G.

### 1a. A fired cap (recorded, not silently retried)

The first emitted exit attempt used `ASM_REWRITE_TAC[]` and `ARITH_TAC` over
the full 120-hypothesis invariant context. The 3G capture cap **fired**:

```
Fatal error: allocation failure during minor GC
cap.sh: group=58105 rc=134 sampled_group_peak_rss_kb=2879940 max_process_vmhwm_kb=2879940
```

That is a capped result at **3G**, not a retry reason. The artifact was changed
— the emitted `exit_arith` was made terse (no blanket `ASM_*`, no `ARITH_TAC`;
only the frame rewrite and the two matched lemmas), which removes the explosion
— and the capture was re-run **at the same 3G cap** on the new artifact. The cap
did not fire again (§6). Caps were never raised.

## 2. The lemma (T11.37.2)

`tools/madd_prelude_check.ml`, proved in HOL against the genuine prelude. It is
the pointwise route: it takes the two facts the transition can expose and
decomposes the array sum, with **no** non-overlap or component-orthogonality
premise.

```
!base:int64 p i znew:num (s:armstate) (s':armstate) R.
    i < p /\
    znew < 2 EXP 64 /\
    read (memory :> bytes64 (word_add base (word (8 * i)))) s' = word znew /\
    (!j:num. j < p /\ ~(j = i)
             ==> read (memory :> bytes64 (word_add base (word (8 * j)))) s' =
                 read (memory :> bytes64 (word_add base (word (8 * j)))) s) /\
    read (memory :> bytes (base,8 * p)) s =
      2 EXP (64 * i) *
      val(read (memory :> bytes64 (word_add base (word (8 * i)))) s) + R
    ==> read (memory :> bytes (base,8 * p)) s' =
        2 EXP (64 * i) * znew + R                        [BIGNUM_FROM_MEMORY_POINTWISE_FRAME]
```

Proof: `POP_ASSUM` the pre-store decomposition, rewrite it and the goal through
`GSYM BIGNUM_FROM_MEMORY_BYTES` then `BIGNUM_FROM_MEMORY` to `nsum` form, split
both sums with `NSUM_DELETE` at `i`, read the stored term at `s'` (`word znew`,
`VAL_WORD_EQ`), identify the two `DELETE i` sums with `NSUM_EQ` from the
pointwise hypothesis, and cancel. It is parameterised in base / length / index
and, unlike `BIGNUM_FROM_MEMORY_UPDATE_BYTES_64`, never unfolds the store.

Measured report line (verbatim):

```
BIGNUM_FROM_MEMORY_POINTWISE_FRAME hyps=0 mask=[1,2,3] sha256=ea7b3244bfa8d0ab24327b01653a2ac4a38844a68fa29e1be9e6bd7edd8dd28e
===LEMMA_OK===
```

The statement digest is the project convention (`canon (string_of_term (concl th))`),
computed in the proving session. Run:

```
$ bash .bench/xcii171/lemma/run_lemma.sh 3G .bench/xcii173/lemma/canon.ml
...
cap.sh: group=120223 rc=0 sampled_group_peak_rss_kb=158868 max_process_vmhwm_kb=158868
```

(`canon.ml` is the canonical block extracted from `tools/madd_prelude_check.ml`
plus the `report`/`check_axioms` harness; it is a transient `.bench` file.)

## 3. Registration

* `research/axis-a/kernel-lemmas.json` → `mul_library.prelude_library.lemmas`
  gains `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` (`hyps:0`, `axiom_mask:[1,2,3]`,
  the digest above, `recording: research/receipts/xcii173-pointwise-frame.md`).
* `MADD_ROOTS` gains `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`; the closure adds it.

`tools/check_kernel_library.sh`:

```
  roots=26 selected=44 core=30 prelude=14 bytes=34999 sha256=a4441adee24fa0b9ac819d103dc0a67d3b6d5a53ac8a0e4c35d173a7f7723919
  selected: …, BIGNUM_FROM_MEMORY_UPDATE_BYTES_64, BIGNUM_FROM_MEMORY_POINTWISE_FRAME
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
cap.sh: group=114850 rc=0 sampled_group_peak_rss_kb=44000 max_process_vmhwm_kb=6116
```

## 4. `exit_arith` now applies the theorems (T11.37.3)

`inner_padown_close` (`src/tools/emit.rs`) replaces the old
`REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP; LOWDIGITS_CLAUSES] …` with a structured
attempt. The three carried words are read from the role map (the only
`Word` roles; their BTreeMap order `x6 < x7 < x8` gives the low word `z_new`);
if the map does not expose exactly three, it falls back to the old rewrite.

```
CONJ_TAC THENL
 [ REWRITE_TAC[WORD_ADD];
   SUBGOAL_THEN
     `read (memory :> bytes (word z,8 * p)) s5 =
      2 EXP (64 * i) * val (read X6 s1) + Rghost`
     (fun th -> ONCE_REWRITE_TAC[th]) THENL
    [ MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME;
      REWRITE_TAC[EXP_MULT; ADD_ASSOC] THEN
      MATCH_MP_TAC NESTED_CONSERVATION ] ]
THEN FAIL_TAC "XCII.173: pointwise frame and nested conservation residual"
```

So the exit **invokes** `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` (the pointwise
lemma; §2) and **instantiates** `NESTED_CONSERVATION`. `FAIL_TAC` makes the step
all-or-nothing: a missing premise is a failure, not a silently weakened goal, so
the outer `TRY` leaves the pre-exit residual byte-identical. The emitted artifact
contains exactly one `MATCH_MP_TAC BIGNUM_FROM_MEMORY_POINTWISE_FRAME` and one
`MATCH_MP_TAC NESTED_CONSERVATION`.

The corrected instantiation (XCII.172 §10) is the one used: `C = l0 + B*h0`,
`A = l + B*h + B^2*t`, `z_new = l`, `C' = h + B*t`, `z_old` distinct from `l`.
The §4 mistake (`A = B*h0 + l0`) is not reintroduced.

## 5. Which route closed

**Neither route closes the exit.** The pointwise *lemma* (§2) proves the
sum-decomposition half and is now in the answer, but the exit application cannot
discharge the lemma's premises from the sealed residual:

* **pointwise preservation `z_j(s5) = z_j(s1)`, `j ≠ i`** — the residual has the
  stored limb at each state (`read (bytes64 (z+8i)) s2..s5 = read X6 s1`) and
  one composite `MAYCHANGE [PC] ,, [events] ,, [bytes64 (z+8i)] ,, [X6] ,, [X7] ,, [X9]`
  `s0 s5` (hyp 117), but **no** `s0→s1` memory relation and no per-limb
  `j ≠ i` read-preservation for `s1`. So the pointwise premise is not derivable
  without the `MAYCHANGE` unfolding — which is precisely the "MAYCHANGE route".
* **register frame `A = B*C' + z_new`** — the goal's `C'` is
  `2^64*val(read X8 s3) + val(read X7 s2)`, while `A` is the `s1` accumulator
  `val(read X6 s1) + B*val(read X7 s1) + B^2*val(read X8 s1)`; the equality needs
  `read X7 s2 = read X7 s1` and `read X8 s3 = read X8 s1`, which the residual
  does not state.
* **`nsum` transport** — the goal's sum is at `s5`; `NESTED_CONSERVATION`'s is
  at `s1`, and closing needs `NSUM_APPEND_ONE` plus `N_{i+1}(s5) = N_i(s1) + B^i*D`
  (again requiring the array-read preservation).

The MAYCHANGE route (unfold hyp 117 into nested writes and peel orthogonal
components) was not carried to completion: even with the pointwise premise
recovered that way, the register and `nsum` facts above remain absent from the
residual. This is proof plumbing, not new mathematics; the remaining work is to
**expose those frame facts from the simulation** (or fold them into the loop
invariant), not to invent a new lemma.

Certificate size: emitted artifact **396509 bytes**, sha256
`2044bbc149c03ebeda042cc163626c12e0020418e94aa49871d65949a343d95c`; residual
snapshot **17729 bytes**, `e79ec552…`.

## 6. Exit result (measured)

Sealed capture against the stamped kernel and the genuine prelude, reusing the
existing object and query, **3G cap**:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii173/final
emitted tactic: …/emitted.tactic bytes=396509 sha256=2044bbc149c03ebeda042cc163626c12e0020418e94aa49871d65949a343d95c
CAPTURE_PROBLEM_ID=bbaa7fcd57f8b686b17780300d4b86b5d97a5efc25c3ce799c8a2a1a763be1d4
CAPTURE_ATTEMPT_ID=9b31c6823f8b522d5717e54190412f5a0039f8ef817b9273b0aed34acdec57e4
CAPTURE_OUTCOME={"outcome":"Residual", …, "subgoals":4,
  "snapshot_sha256":"e79ec5529c7f4756b8047254f3e630e67f93fba1199450c0205f6a983aa8ece5",
  "snapshot_bytes":17729, "verified_close":false}
EMITTED_SUBGOALS=4
cap.sh: group=101102 rc=20 sampled_group_peak_rss_kb=154476 max_process_vmhwm_kb=149916
```

`EMITTED_SUBGOALS=4`, so the evaluator is **not** run (the brief runs it only on
0 subgoals). The four remaining goals, verbatim from this capture
(`.bench/xcii173/final/emitted.console`, `===RESIDUAL===`):

1. inner exit arithmetic (the conservation step)

   ```
   `word_add (word i) (word 1) = word (i + 1) /\
    2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) +
    read (memory :> bytes (word z,8 * p)) s5 =
    c + nsum {x9 | x9 < i + 1}
    (\x9. 2 EXP (64 * x9) *
          nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)}
          (\k1. val (read (memory :> bytes64
                    (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s5) *
                val (read (memory :> bytes64
                    (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s5)))`
   ```

2. inner body tail (the accumulated relation at the loop end)

   ```
   `val (read X6 s8) + 18446744073709551616 * val (read X7 s8) +
    340282366920938463463374607431768211456 * val (read X8 s8) =
    18446744073709551616 * h0 + l0 +
    val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) +
    nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'}
    (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) *
         val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\
    i' <= MIN (i + 1) m - ((i + 1) - n) /\
    word_sub (word (i' + 1)) (word 1) = word i' /\
    ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)`
   ```

3. outer body tail (the typed relation at the body's end) — an `ensures arm …`
   over the invariant at `pc + 80`; verbatim head:

   ```
   `ensures arm
    (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
         read PC s = word (pc + 16) /\
         read X0 s = word p /\ … /\
         2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s =
         c + nsum {x9 | x9 < i} (…) /\
         c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\
         val (read X7 s) = h0 /\ val (read X6 s) = l0)
    (\s. … read PC s = word (pc + 80) … )`
   ```

4. outer back edge / loop continuation — an `ensures arm …` over the invariant at
   `pc + 132`; verbatim head:

   ```
   `ensures arm
    (\s. … read PC s = word (pc + 16) … 2 EXP (64 * i) * … + bignum_from_memory (word z,p) s =
         c + nsum {x9 | x9 < i} (…) …)
    (\s. … read PC s = word (pc + 132) /\ read X9 s = word (i + 1) … )`
   ```

(Goals 3–4 are the same two `ensures` obligations XCII.170/171 recorded; the
printed form is unchanged. The full text is in the console block above.)

## 7. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`,
`TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii173/anchors`):

```
$ … tools/cap.sh --timeout 1800 4G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.39s
cap.sh: group=103551 rc=0 sampled_group_peak_rss_kb=1462460 max_process_vmhwm_kb=1448272
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 8. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3600 4G -- cargo test --offline -- --test-threads=1
rc=0; 106 `test result:` blocks; 0 `FAILED`/`panicked at`/`error` lines
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=105685 rc=0 sampled_group_peak_rss_kb=2452968 max_process_vmhwm_kb=1055980

$ tools/cap.sh --timeout 1800 4G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 2.37s
cap.sh: group=114091 rc=0 sampled_group_peak_rss_kb=2320732 max_process_vmhwm_kb=724112
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 … | wc -l` → `253`) and is not modified; no ledger or aggregate
file is touched.

## 9. Honest limits

* **The exit does not close.** The capture is `Residual` at 4 subgoals
  (snapshot `e79ec552…`). No evaluator, no judge `OK`/`PROFILE`; both `madd`
  rows stay `superseded`.
* **The pointwise lemma is real and inlined**, `hyps=0`, `mask=[1,2,3]`. It is
  the reusable sum-decomposition rule the pointwise route needs; it does **not**
  on its own discharge the exit, because its premise (per-limb preservation plus
  the pre-store decomposition at `s1`) is not exposed by the current residual.
* **Both routes were assessed, neither closed.** The pointwise route's premise is
  missing (no `s0→s1` memory relation, no `j ≠ i` limb preservation); the
  MAYCHANGE route's unfolding supplies that premise but not the register
  `X7`/`X8` frame or the `nsum` transport. The correct next step is to expose
  those frame facts from the simulation, not to add more algebra.
* **A 3G cap fired once** on an over-aggressive first attempt; it is recorded in
  §1a, the artifact was changed, and the re-run used the same 3G cap. Caps were
  never raised.
* **Scope.** ARM `madd`, base `B = 2^64`; x86 and the family reuse are untouched.
* **One commit, pushed to `staging`.** `.bench/` artefacts are git-ignored; no
  `.o` is committed.

## 10. Reproduction

```
free -g                                   # require available >= 3 * cap; cap <= 4G
bash .bench/xcii171/lemma/run_lemma.sh 3G .bench/xcii173/lemma/canon.ml
tools/cap.sh --timeout 2400 3G -- bash tools/check_kernel_library.sh --cap 3G --timeout 1800
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 900 4G -- cargo build --offline --bins
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii173/final     # EMITTED_SUBGOALS=4, snapshot e79ec552
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii173/anchors \
  tools/cap.sh --timeout 1800 4G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3600 4G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 4G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts and the lemma replay live under `.bench/xcii173/**` and
are git-ignored.
