# XCII.165 — the four `madd` inner obligations as general mechanisms (T11.30.6–T11.30.10)

**Status: the five mechanisms are established as committed, kernel-proved, reusable
lemmas and are generated into the emitted `madd` library; the sealed capture still
leaves four subgoals, so the evaluator is not run, no judge `OK`/`PROFILE` is
claimed, both `madd` rows stay `superseded`, the ledger is untouched at 253, and
the six published anchors are byte-identical. This receipt records the mechanisms,
the per-goal result, and the exact four remaining goals.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created. No target template and no
`CHEAT_TAC`; the construction is generated from the decoded plan and the typed
relation.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          86          29           0          10          38
Swap:            125         125           0
```

Available was **38 GB**, so the brief's formula gives `min(12G, 38/3) = 12G`.
Every HOL proof, capture and build ran through `tools/cap.sh` at `12G` (the
capture/build peaks in this session were ~1.9 GB), one at a time, reusing the
stamped image `.bench/hol-light-stamp3` and the genuine prelude
`.bench/xcii34/gen` with no rebuild. `free -g` at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125          86          26           0          14          39
Swap:            125         125           0
```

## 2. What changed

Tracked files (plus this new receipt):

```
 CHANGELOG.md                           |  21 +
 TODO.md                                |  43 +-
 research/axis-a/kernel-lemmas.json     |  74 +-
 src/tools/arith_derive/madd_library.rs |   7 +
 src/tools/arith_derive/positional.rs   |  14 +-
 src/tools/emit.rs                      |   4 +-
 tools/madd_prelude_check.ml            |  26 +
 tools/mul_forms_check.ml               | 114 +
 8 files changed, 296 insertions(+), 7 deletions(-)
```

## 3. The mechanisms

Each is a general `num`/word lemma proved from the prelude definitions — no `madd`
instance, no routine name, no restatement of a setup lemma. The pure-`num` lemmas
live in `tools/mul_forms_check.ml` (the canonical core script) and are re-proved
in the plain stamped kernel; the word/memory lemmas live in
`tools/madd_prelude_check.ml` and are re-proved in the genuine prelude. Both
scripts are parsed by `arith_derive::madd_library_from_repo`; the new lemmas are
added to `MADD_ROOTS`, so the emitted `madd` answer inlines and re-proves them.

### 3.1 T11.30.6 — conditional subtraction and the decoded branch

`COND_SUB_BRANCH` and `COND_SUB_MINMAX`:

```
COND_SUB_BRANCH:
  !U L. (U - L = 0) <=> U <= L  /\  (U <= L ==> U - L = 0)  /\  (L < U ==> 0 < U - L)
COND_SUB_MINMAX:
  !k m n. with U = MIN (k+1) m, L = (k+1)-n  (natural subtraction already max 0):
      (U - L = 0 <=> U <= L) /\ (U <= L ==> U - L = 0) /\ (L < U ==> 0 < U - L)
```

This is the `subs`/`b.ls` relationship: `subs` computes `U - L` in `num`, and
`b.ls` is taken exactly when `U <= L`, i.e. when the result is zero. The **wrap
case** `U < L` is covered (`U - L = 0` there) and the counter is **not** claimed
to equal `N` on the empty branch — only the empty/positive dichotomy is stated.
`WORD_SUB_WORD` gives the machine decrement form for the in-range case:
`b <= a ==> word_sub (word a) (word b) = word (a - b)`.

### 3.2 T11.30.7 — the one-term inner-sum append

`NSUM_APPEND_ONE`:

```
!f n. nsum {k | k < SUC n} f = nsum {k | k < n} f + f n
```

The core `NSUM_CLAUSES_NUMSEG_LT` read as an append: the inner body's partial sum
grows by exactly the single operand product `a_u * b_v` at the derived indices
`u = U_k - r`, `v = k - U_k + r`. The 192-bit accumulator congruence stays
`EQUAL_FROM_CONGRUENT_REAL` with the `A < B^3` window from the already-proved
`ACC_BOUND_3WORD` (cited in `inner_body_obligation`).

### 3.3 T11.30.8 — generic nested conservation

`NESTED_CONSERVATION` (with its two sub-rules `CONSERV_STORE_FACTOR`,
`CONSERV_CARRY_EXPAND`):

```
!A B C C' c S D Zi znew rest i.
  A = C + Zi + D /\ A = B * C' + znew /\
  B EXP i * C + (B EXP i * Zi + rest) = c + S
  ==> B EXP (i+1) * C' + (B EXP i * znew + rest) = c + (S + B EXP i * D)
```

An outer invariant `Z + B^i*C = c + S` (carried value `C`), an inner accumulator
`A = C + Zi + D` (`Zi` the destination limb the pass reads, `D` the pass
contribution), and the epilogue store/carry `A = B*C' + znew`, `Z = B^i*Zi + rest`
advance the outer invariant by the weighted contribution `B^i*D`. It is generic in
the radix `B`, index `i` and decomposition; it names no routine. The inner
invariant carries `C_k = l0 + B*h0` through the inner induction and the epilogue
composes back to the outer invariant by this rule.

### 3.4 T11.30.9 — zero-trip is the same rule with `D = 0`

`CONSERV_ZERO` is derived from `NESTED_CONSERVATION` by instantiating `D = 0`
(no separate proof of the conservation). The zero-trip pass has `P_k = 0`, so the
same conservation applies.

### 3.5 T11.30.10 — memory-region containment

`REGION_SUBBLOCK_CONTAINED` (general base, and `WORD_SUB_WORD` in the same file):

```
!base p k. k < p ==> contained (word_add (word base) (word (8*k)),8) (word base,8*p)
```

This is the reusable memory-region rule `region(z + 8k, 8) ⊆ region(z, 8p)` for
`k < p`, derived from the established non-overlap of the destination region. The
emitter now uses `REGION_SUBBLOCK_CONTAINED` (not the `z`-specialised
`SUBBLOCK_CONTAINED`) in the exit store's containment subgoal
(`src/tools/emit.rs`, `inner_padown_close`), so the store non-modification fact is
supplied in the general form.

### 3.6 Kernel and prelude replay

`tools/check_kernel_library.sh` (stamped image, no rebuild) — 30/30 core theorems
`hyps=0 mask=[1,2,3]` with matching digests, and generation agreement:

```
COND_SUB_BRANCH         sha256=bdcb7fff75c5d8e4c49b07e238f2a6d061fdd8471082050c5067930d98ef314c
COND_SUB_MINMAX         sha256=a24f837f72d24159224d586e9d606e05000615842fa07682a5162f7b59ce1059
NSUM_APPEND_ONE         sha256=a4233558681afb07ecef13a90e073853f688b4abf39a41fba675138d22c1da5c
CONSERV_STORE_FACTOR    sha256=4fb94ee7a5a22acc7607d62a79e2ba8153e425dd538dcae78d5249da266615b8
CONSERV_CARRY_EXPAND    sha256=625a6011a0aba5c3c6c1c25d197a4838a527d886cc362d12217afa1f5d0de668
NESTED_CONSERVATION     sha256=9b3628bfada20731deadbdc0dc95b116f6ed34ecd0438914cced976a7f00b136
CONSERV_ZERO            sha256=fe512ab63b4fb89ac8b38044525eae8084433f0c90250f8e64eb7e04ddf831a0
...
=== generation agreement ===
  roots=19 selected=36 core=30 prelude=6 bytes=24033 sha256=41ae5c90d6879a3ba6b4a9028dbc4a1d41b9505c494aa937cf5913f4e8ce4f7d
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

The two new prelude lemmas were re-proved in the genuine word/memory prelude (the
same environment `tools/capture_emitted.sh` builds), reporting:

```
SUM_RECOVER hyps=0 mask=[1,2,3]
SUBBLOCK_CONTAINED hyps=0 mask=[1,2,3]
REGION_SUBBLOCK_CONTAINED hyps=0 mask=[1,2,3]
WORD_SUB_WORD hyps=0 mask=[1,2,3]
CONTAINED_SELF hyps=0 mask=[1,2,3]
SUBBLOCK_NONOVERLAPPING hyps=0 mask=[1,2,3]
===REPLAY_OK===
```

## 4. The emitted artifact and the per-goal result

`emit` still writes the full `madd` candidate (the inlined library now carries the
new lemmas):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out ...
ROUTE_REASON reason=madd-answer bytes=12176 ... ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=12176 outer_composed=true summed=["X10"]
bytes=383029 sha256=5d8542fcad1d7f33dbe744c79aca8f7a4cf818e615aa71d62dbf4d5cd8cc4378
```

Sealed capture against the stamped kernel + genuine prelude, emitted artifact only:

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 12G --timeout 1800 --workdir .bench/xcii165/after
CAPTURE_CONTEXT_KEY=2361d916279e41035058e4d66ab1d3e342c714491806f3aba53290b4360c053c
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual", ..., "subgoals":4,
  "snapshot_sha256":"d666a74a8cbfd1f16b38f45e97bcb27f28daf2214b18718b59dacbdc342c30f6",
  "snapshot_bytes":13062, "verified_close":false}
EMITTED_SUBGOALS=4
```

The residual snapshot is byte-identical to the pre-change baseline
(`d666a74a…`), so the mechanisms are established and inlined but they do **not**
yet discharge the four goals. Because the residual is 4, the evaluator
(`retrieve` / `emit` / `combine` / `run-answers`) is **not** run; no judge `OK` or
`PROFILE` is claimed.

### 4.1 The four remaining goals (exact)

**Goal 1 — inner exit** `ensures arm`, `read PC s = word (pc + 112)` →
`word (pc + 132)`. The precondition carries the threaded outer relation at `i`
and the accumulator relation at progress `0`; the conclusion is the outer
invariant at `i + 1`. The decoded `str x6,[z,8*i]` / `mov` / `add` simulation and
carry must compose back by `NESTED_CONSERVATION`; the store still cannot be
discharged.

**Goal 2 — inner body** the three-conjunct value goal:

```
val (read X6 s8) + B*val (read X7 s8) + B^2*val (read X8 s8)
 = B*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8*i)))) s8)
   + nsum {j | j < MIN (i+1) m - ((i+1)-n) - i'}
       (\j. val (read (... x ... (8*((i+1)-n+j)))) s8) *
            val (read (... y ... (8*(i-((i+1)-n+j))))) s8)
 /\ word_sub (word (i'+1)) (word 1) = word i'
 /\ ((i'+1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)
```

The one-term append (`NSUM_APPEND_ONE`), the decrement (`WORD_SUB_WORD`) and the
192-bit congruence (`EQUAL_FROM_CONGRUENT_REAL` + `ACC_BOUND_3WORD`) are named;
the `z`-witness that turns the simulated modulus into the displayed equality is
still missing.

**Goal 3 — inner initial** `ensures arm`, `read PC s = word (pc + 16)` →
`word (pc + 80)`. The 16-step prologue stops at the decoded `b.ls` at `pc+0x38`,
whose symbolic PC needs a mid-simulation split resolved by `COND_SUB_MINMAX`
(`U = MIN (k+1) m`, `L = (k+1)-n`, untaken exactly when `U > L`).

**Goal 4 — zero-trip** `ensures arm`, `read PC s = word (pc + 16)` →
`word (pc + 132)`, under `MIN (i+1) m - ((i+1)-n) = 0`. The decoded `b.ls` is
taken straight to `pc+0x74`, then the epilogue stores the low limb; the same
conservation with `P_k = 0` (`CONSERV_ZERO`) applies.

### 4.2 Evaluation of the mechanisms against the goals

| mechanism | lemma(s) | kernel/prelude | wired where | goal result |
|---|---|---|---|---|
| T11.30.6 conditional subtraction / branch | `COND_SUB_BRANCH`, `COND_SUB_MINMAX`, `WORD_SUB_WORD` | core 2 + prelude 1, `hyps=0` | cited in `inner_initial_obligation` / `inner_body_obligation` | goal 3 still open (split not yet emitted) |
| T11.30.7 one-term append / frame | `NSUM_APPEND_ONE` + `ACC_BOUND_3WORD` + `EQUAL_FROM_CONGRUENT_REAL` | core, `hyps=0` | cited in `inner_body_obligation` | goal 2 still open (congruence witness) |
| T11.30.8 nested conservation | `NESTED_CONSERVATION`, `CONSERV_STORE_FACTOR`, `CONSERV_CARRY_EXPAND` | core, `hyps=0` | cited in `inner_exit_obligation` | goal 1 still open |
| T11.30.9 zero-trip reuse | `CONSERV_ZERO` (from `NESTED_CONSERVATION`, `D=0`) | core, `hyps=0` | library | goal 4 still open |
| T11.30.10 region containment | `REGION_SUBBLOCK_CONTAINED` | prelude, `hyps=0` | store containment in `inner_padown_close` | store fix applied; goal 1 still open on the arithmetic |

## 5. Non-regression: six anchors byte-identical

Live identity guard on the six published anchors
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii165/anchors2`):

```
$ sha256sum .bench/xcii165/anchors2/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt          376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt          376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt          372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt          376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt 373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt 377206 B
```

All six match exactly. The change is confined to the `madd` path (the anchors never
carry `TEKMERION_MADD_STITCH`, so the enlarged library is not inlined for them).

## 6. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `FAILED`/`panicked` lines; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.56s
cap.sh: group=3857802 rc=0 sampled_group_peak_rss_kb=8383340 max_process_vmhwm_kb=2619904

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.98s
cap.sh: group=3881885 rc=0 sampled_group_peak_rss_kb=2059152 max_process_vmhwm_kb=725968
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`) and is not
modified; no ledger/aggregate file is touched.

## 7. Honest limits

* **The four `madd` inner obligations are not discharged.** The mechanisms are
  proved and generated into the answer, but the capture's residual is unchanged at
  4 (snapshot `d666a74a…`). The exact goals are §4.1; the evaluator is not run and
  no judge `OK`/`PROFILE` is claimed. Both `madd` rows stay `superseded`.
* **The branch split for the inner initial (goal 3) is named, not emitted.**
  `COND_SUB_MINMAX` decides `U <= L`; wiring the mid-simulation split at
  `pc+0x38` is the next step.
* **The body congruence witness (goal 2) is not constructed.** The append and the
  window lemma are available; the `z`-witness turning the simulated modulus into
  the equality is still missing.
* **The exit composition (goals 1 and 4) is named by `NESTED_CONSERVATION` /
  `CONSERV_ZERO`, not yet applied** to close the store/carry arithmetic.
* **Scope.** ARM `madd`, base `B = 2^64`; x86 `madd` and family reuse are
  untouched.
* **One commit, pushed to `staging`.** `.bench/` artefacts are git-ignored; no
  `.o` is committed.

## 8. Reproduction

```
free -g
tools/check_kernel_library.sh --timeout 900 --log-dir .bench/xcii165/kernel-check   # 30 core + 6 prelude + generation
tools/cap.sh --timeout 900 12G -- cargo build --offline --bin emit
tools/cap.sh --timeout 300 4G -- target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
  --mode answer --out .bench/xcii165/after2.tactic        # 383029 B, sha256=5d8542fc…
tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 12G --timeout 1800 --workdir .bench/xcii165/after                    # EMITTED_SUBGOALS=4
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii165/anchors2 \
  tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3000 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

The genuine-prelude replay (`.bench/xcii165/replay.sh`, git-ignored) compiles
`tools/madd_prelude_check.ml` after `open X25_prelude_arm;; open X25_defs;;` and
prints the `hyps`/`mask` facts of §3.6.
