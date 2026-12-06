# XCII.167 — the six-component inner invariant, the flag bridge, and store isolation (T11.32.1–T11.32.4, T11.32.6)

**Status: the six components are carried in the emitted inner invariant; the
machine-semantic flag bridge is proved in the genuine word/memory prelude
(`hyps=0`); and the exit store is isolated so its outcome is observable. With
individual `nonoverlapping` hypotheses the exit **store simulation now succeeds**
— the inner-exit residual drops from the full `ensures` goal to the conservation
arithmetic. The sealed capture still leaves **4** subgoals (exit arithmetic,
inner body, inner initial, zero-trip), so the evaluator is not run, no judge
`OK`/`PROFILE` is claimed, both `madd` rows stay `superseded`, the ledger is
untouched at 253, and the six published anchors are byte-identical.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created. No target template and no
`CHEAT_TAC`; the construction is generated from the decoded plan and the typed
relation.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125         102          18           0           4          22
Swap:            125         119           6
```

Available was **22 GB**, so the brief's formula gives `min(12G, 22/3) = 7G`.
Every build and capture ran through `tools/cap.sh … 7G`, one at a time, reusing
the stamped image `.bench/hol-light-stamp3` and the genuine prelude
`.bench/xcii34/gen` with no rebuild. The bridge replay and the 384 KB capture
peaked at ~1.25 GB. `free -g` at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125          99          21           0           5          25
Swap:            125         124           0
```

## 2. What changed

```
 src/tools/arith_derive/positional.rs |  29 +++-
 src/tools/emit.rs                    |  38 ++++++++++++++--------
 tools/madd_prelude_check.ml          |  37 +++++++++++++++
 3 files changed, 65 insertions(+), 1 deletion(−)   (before receipt/TODO/CHANGELOG)
```

(The `emit.rs` change is confined to `inner_padown_close`; no file is
reformatted.)

## 3. The six components (T11.32.1)

`inner_recursion_lowered` now carries all six in the `P*` invariant. As emitted:

```
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x50` `pc + 0x70`
  `\p1:num s. (
      ( frame /\ outer conservation /\ accumulator /\
        (p1 <= (MIN (i + 1) m) - ((i + 1) - n)) /\
        (h0 < 2 EXP 64) /\ (l0 < 2 EXP 64) /\
        read X10 s = word p1 )
      /\ (read ZF s <=> p1 = 0) )`
```

| # | component | emitted form |
|---|---|---|
| 1 | iteration domain `0 ≤ r ≤ N_k` | `p1 <= (MIN (i + 1) m) - ((i + 1) - n)` |
| 2 | frozen entry carry `C_k = l0 + B·h0`, **`0 ≤ l0,h0 < B`** | `2 EXP (64 * i) * (2 EXP 64*h0 + l0) + …` **and the added** `(h0 < 2 EXP 64) /\ (l0 < 2 EXP 64)` |
| 3 | operand indexing `u = a + j`, `v = i − u` | `word_add (word x) (word (8 * ((((i + 1) - n) + j))))` and `word_add (word y) (word (8 * ((i - (((i + 1) - n) + j)))))` — the `y` index is the preferred `k − u`, not a saturating `k − U_k + r` |
| 4 | frozen outer conservation | `2 EXP (64 * i) * (2 EXP 64*h0 + l0) + bignum_from_memory(word z,p) s = c + nsum {x9 | x9 < i}(…)` |
| 5 | evolving accumulator | `val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2*64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read …(8*i)) s + nsum {j | j < … - p1}(…)` |
| 6 | memory/control frame | the `read X0…X9` frame, `bignum_from_memory(word x,m)`, `bignum_from_memory(word y,n)`, and `c < 2 EXP (64*p)` |

The word bounds of component 2 are what `ACC_BOUND_3WORD` needs for the 192-bit
`A < B^3` window; they are constant entry ghosts (`l0`,`h0`), so the back edge
preserves them without arithmetic. The bounds appear in the captured exit
precondition as hypotheses `h0 < 2 EXP 64`, `l0 < 2 EXP 64`, and in the body
goal as hypotheses `26`,`27`.

## 4. The machine-semantic branch bridge (T11.32.3)

Proved in `tools/madd_prelude_check.ml` against the genuine word/memory prelude
(the same environment `tools/capture_emitted.sh` builds). Replay output:

```
SUBS_LS_BRIDGE hyps=0 mask=[1,2,3]
SUBS_LS_STATE hyps=0 mask=[1,2,3]
SUBS_WRAP_NOT_NATURAL hyps=0 mask=[1,2,3]
WORD_SUB_WORD hyps=0 mask=[1,2,3]
REGION_SUBBLOCK_CONTAINED hyps=0 mask=[1,2,3]
===REPLAY_OK===
```

The statements:

```
SUBS_LS_BRIDGE:
  !u l:int64. val u <= val l <=> (~(val l <= val u) \/ word_sub u l = word 0)

SUBS_LS_STATE:
  !u l:int64 (s:armstate).
    (read CF s <=> val l <= val u) /\ (read ZF s <=> word_sub u l = word 0)
    ==> ((~read CF s \/ read ZF s) <=> val u <= val l)

SUBS_WRAP_NOT_NATURAL:
  ~(word_sub (word 3:int64) (word 5) = word 0)
```

`SUBS_LS_BRIDGE` is the machine-semantic form: `CF` on `subs` is the no-borrow
flag (`val l <= val u`), `ZF` is `u = l`, and `¬CF ∨ ZF` is exactly `u ≤ l`.
`SUBS_WRAP_NOT_NATURAL` records that the decrement is modular, not the saturating
natural subtraction (`3 − 5` is not `0`; the machine value is `2^64 − 2`).

**Not inlined.** These three lemmas are proved and committed but are **not** in
`MADD_ROOTS`, so they are not selected into the emitted answer. Selection is
gated by the generation check in `tools/check_kernel_library.sh`, which requires
every selected lemma's `hyps`/`mask`/digest to be recorded in
`research/axis-a/kernel-lemmas.json`; that registry is outside this brief's write
set (and is part of the trusted base, `AGENTS.md` §9). Wiring the bridge into the
answer therefore needs a registry update as a separate, recorded decision.

## 5. Store isolation (T11.32.6) — the decisive result

The exit tactic was split into three independently observable pieces:

```
TRY (exit_facts) THEN TRY (exit_sim) THEN TRY (exit_arith)
```

and the containment facts are now supplied in the shape the update prover reads.

* **Before.** A single `TRY (exit_facts THEN exit_sim THEN exit_arith)` left the
  whole `ensures` goal; exposing the exception showed
  `Failure("could not prove that updates will not modify the program code")`.
  Cause: `NONOVERLAPPING_DRIVERS` matches **individual**
  `nonoverlapping (a,l) (b,n)` hypotheses, but the facts were a single
  conjunction (and a `contained` hypothesis), which it cannot see.
* **After.** `SUBGOAL_THEN … (STRIP_ASSUME_TAC o REWRITE_RULE[ALL])` splits the
  `ALL (nonoverlapping …) [...]` list into three separate assumptions
  (`nonoverlapping (z+8i,8) (pc,148)`, `… (x,8m)`, `… (y,8n)`). The store
  simulation then **succeeds**: the exit residual is no longer the `ensures`
  but the conservation arithmetic at the post-store state `s5` (§6, goal 1).

Captured exit context (verbatim hypotheses):

```
19 contained (word_add (word z) (word (8 * i)),8) (word z,8 * p)
20 nonoverlapping (word_add (word z) (word (8 * i)),8) (word pc,148)
21 nonoverlapping (word_add (word z) (word (8 * i)),8) (word x,8 * m)
22 nonoverlapping (word_add (word z) (word (8 * i)),8) (word y,8 * n)
...
38 MAYCHANGE [PC; events; memory :> bytes64 (z+8i); X6; X7; X9] s0 s5
39 read X9 s5 = word_add (word i) (word 1)
40 read PC s5 = word (pc + 132)
```

So the containment itself succeeded, the non-overlap transfer succeeded, and the
store update was applied; the residual is the arithmetic, not the store.

## 6. The emitted artifact and the per-goal result

`emit` writes the full `madd` candidate (sha256 `dd5b516f…`, **384055 bytes**;
the tactic is `13202` bytes):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out …
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=13202 outer_composed=true summed=["X10"]
```

Sealed capture against the stamped kernel + genuine prelude, emitted artifact only:

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 7G --timeout 1800 --workdir .bench/xcii167/final2
CAPTURE_OUTCOME={"outcome":"Residual", ..., "subgoals":4,
  "snapshot_sha256":"8db4d45e1f23c729e627aabbeea22876b22937a5e8db7ba83e8eae190abdfbc7",
  "snapshot_bytes":11965, "verified_close":false}
EMITTED_SUBGOALS=4
```

The snapshot is reproducible across two emissions (identical `8db4d45e…`). It is
**smaller** than the pre-change baseline (`d666a74a…`, 13062 bytes) because goal 1
is now the reduced arithmetic goal, not the full `ensures`.

### 6.1 Per-goal outcome (measured)

| goal | residual (verbatim head) | classification |
|---|---|---|
| **1 — inner exit** | `word_add (word i) (word 1) = word (i + 1) /\ 2 EXP (64*(i+1)) * (2 EXP 64*val(read X7 s5) + val(read X6 s5)) + read(memory :> bytes(z,8p)) s5 = c + nsum {x9 | x9 < i+1}(…)` | **structure / tactic.** Store simulation now succeeds. The pre-store decomposition `Z = B^i*Zi + rest` is erased by `ASSUMPTION_STATE_UPDATE_TAC` (a `bytes` read *contains* the `bytes64` write, so it is neither identical nor orthogonal and cannot be updated), leaving the recurrence without its `i` premise. Ghosting `Z = B^i*Zi + rest` before the simulation makes `NESTED_CONSERVATION` apply. |
| **2 — inner body** | `val(read X6 s8) + B*val(read X7 s8) + B^2*val(read X8 s8) = B*h0 + l0 + z_i(s8) + nsum {j < … − i'}(…) /\ word_sub(word(i'+1))(word 1) = word i' /\ ((i'+1) MOD 2^64 = 1 ⇔ i'=0)` | **mathematics.** The 192-bit congruence witness for `EQUAL_FROM_CONGRUENT_REAL` + `ACC_BOUND_3WORD` is still missing; the added `h0,l0 < B` bounds now support the `A < B^3` window. Conjuncts 2–3 are pure word arithmetic. |
| **3 — inner initial** | `ensures arm`, `read PC s = word (pc + 16)` → `word (pc + 80)` | **tactic.** The decoded `b.ls` at `pc+0x38` makes the PC symbolic; the split must happen *during* `ARM_ACCSIM_TAC`. The deciding relation is the newly proved `SUBS_LS_BRIDGE`, which is not yet inlined (§4). |
| **4 — zero-trip** | `ensures arm`, `read PC s = word (pc + 16)` → `word (pc + 132)` under `MIN (i+1) m − ((i+1) − n) = 0` | **tactic / frame.** Still `ALL_TAC`: the early-return epilogue simulation (with the same store isolation) is not emitted; `CONSERV_ZERO` is the conservation rule to apply. |

### 6.2 Load addresses against `u`/`v` (T11.32.2)

The emitted summary reads the operands at the derived indices (`u = (i+1)−n+j`,
`v = i−u`) via `word_add (word x|y) (word (8*index))` — the pointer/index relation
is explicit in the term. What is **not** yet constructed is the explicit
operand-memory preservation certificate inside the body (that the read at
`word_add (word x) (word 8u)` is the `u`-th limb of `bignum_from_memory(x,m)`),
i.e. the same `SUM_RECOVER`-style bridge the exit stitch already uses. Hence
T11.32.2 remains open.

## 7. The six anchors byte-identical

Live identity guard on the six published anchors
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii167/anchors`):

```
$ sha256sum .bench/xcii167/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt          376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt          376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt          372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt          376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt  373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt  377206 B
```

All six match exactly. The change is confined to the `madd` path (the anchors do
not carry `TEKMERION_MADD_STITCH`, so the enlarged library and the new invariant
never enter them).

## 8. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3600 7G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `FAILED`/`panicked`/`error[` lines; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.18s
cap.sh: group=3949531 rc=0 sampled_group_peak_rss_kb=3668148 max_process_vmhwm_kb=1707816

$ tools/cap.sh --timeout 1800 7G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.66s
cap.sh: group=3957806 rc=0 sampled_group_peak_rss_kb=1404764 max_process_vmhwm_kb=695812
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`) and is not
modified; no ledger/aggregate file is touched.

## 9. Honest limits

* **The four `madd` inner obligations are not discharged.** The store simulation
  now succeeds (goal 1 is reduced to arithmetic) and the six components and the
  flag bridge are in place, but the capture's residual is 4 (snapshot
  `8db4d45e…`). The evaluator is not run and no judge `OK`/`PROFILE` is claimed;
  both `madd` rows stay `superseded`.
* **The flag bridge is proved but not inlined.** Inlining it needs its
  `hyps`/`mask`/digest recorded in `research/axis-a/kernel-lemmas.json`, which is
  outside this brief's write set.
* **Goal 1's remaining obstruction is structural, not mathematical.** The outer
  decomposition is erased through the store; ghosting `Z = B^i*Zi + rest` before
  the simulation is the next step, after which `NESTED_CONSERVATION` applies.
* **The body congruence witness is not constructed** (goal 2). The bounds it
  needs are now carried.
* **The initial branch split is not emitted** (goal 3) and **the zero-trip
  epilogue is not simulated** (goal 4).
* **Scope.** ARM `madd`, base `B = 2^64`; x86 `madd` and family reuse are
  untouched.
* **One commit, pushed to `staging`.** `.bench/` artefacts are git-ignored; no
  `.o` is committed.

## 10. Reproduction

```
free -g
tools/cap.sh --timeout 1200 7G -- cargo build --offline --bin emit
# bridge replay (genuine prelude), .bench/xcii165/replay.sh cats the lemma file:
bash .bench/xcii165/replay.sh tools/madd_prelude_check.ml .bench/xcii167/replay-bridge \
  '("SUBS_LS_BRIDGE",SUBS_LS_BRIDGE);("SUBS_LS_STATE",SUBS_LS_STATE);("SUBS_WRAP_NOT_NATURAL",SUBS_WRAP_NOT_NATURAL)'
tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 7G --timeout 1800 --workdir .bench/xcii167/final2          # EMITTED_SUBGOALS=4, snapshot 8db4d45e
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii167/anchors \
  tools/cap.sh --timeout 1500 7G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3600 7G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1800 7G -- cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii167/**`) are git-ignored.
