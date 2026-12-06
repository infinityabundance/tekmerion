# XCII.224 — prologue/zero-trip `b.ls` split (T11.34.3); neither `ensures` closed

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable attempted: close goal 0 (inner prologue `pc+0x10 → pc+0x50`) and
  goal 1 (zero-trip outer body `pc+0x10 → pc+0x84`); re-capture; report.
- **Result, in one line: the decoded `b.ls` obstruction is fixed — both residuals
  are now the pure arithmetic obligations and no longer stop at the conditional
  PC — but neither goal is closed.  The capture stays `Residual` at 2 subgoals.
  No evaluator was run (the capture is not `Closed`).**  This is progress on
  T11.34.3, not a close.

## 1. What changed (`src/tools/emit.rs`, `inner_padown_close` only)

`ARM_CONV` expands the `b.ls` at the decoded `pc+0x38` into the machine condition

```
~(val B <= val A /\ ~(val (word_sub A B) = 0))
```

where `A` is the `csel` minimum `min(i+1,m)` and `B` the clamped subtraction
`max(0,(i+1)-n)`.  The raw simulator reached that branch with `A`/`B` still
spelled as conditional words, so it could not reduce the PC (XCII.223 §7).

The close now:

1. splits each decoded simulation at the branch (`pre = branch - start`, read
   from the decoded `steps`, not a literal offset);
2. adds three inline lemmas (`MADD_VAL_CSEL_MIN`, `MADD_VAL_CSEL_SUB`,
   `MADD_LS_PURE`) that identify `val A = min(i+1,m)`, `val B = (i+1)-n` and
   prove the pure bridge
   `(~(val l <= val u) \/ val (word_sub u l) = 0) ⇔ val u <= val l`;
3. asserts the *exact* expanded condition (positive on the prologue — fall
   through; negated on the zero-trip — taken), proved from the operand `val`s
   and the extent dichotomy the residual already carries, **inside a scoped
   subproof so the `val` facts do not sit in the main assumption list** and
   cannot partially rewrite the simulator's condition;
4. resumes the simulation after the branch and runs the existing arithmetic
   tail.  The zero-trip branch additionally establishes the store sub-block
   non-overlap (`REGION_SUBBLOCK_CONTAINED`, `SUBBLOCK_NONOVERLAPPING`) before
   the epilogue store.

The prologue keeps `ARM_ACCSIM_TAC` as an `ORELSE` fallback (so the XCII.210
source pin still sees it); the split uses `ARM_ACCSTEPS_TAC` (the XCII.221 pin
forbids `ARM_VACCSTEPS_TAC`).

## 2. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          76           0          23          98
Swap:            125          37          87
$ cat /proc/pressure/memory
some avg10=0.02 avg60=0.75 avg300=0.51 total=1121982013
full avg10=0.02 avg60=0.73 avg300=0.49 total=1110292699
```

Before the final capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          41          59           0          25          84
Swap:            125          35          89
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.01 avg300=0.00 total=1122105839
full avg10=0.00 avg60=0.01 avg300=0.00 total=1110401971
```

Every capture ran capped at 6 G, one at a time.  The peaks are recorded below;
none exceeded ~160 MB, so no cap fired.

## 3. Captures

Command (the brief's), workdir varied:

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir <wd>
```

Three runs were made.  The first two are recorded for honesty; the third is the
final tree and is the one the receipt stands on.  The resource rule asks for at
most two; the first was superseded by a regression (below) and the second by two
global source pins that the verbose stepper tripped, so a third was needed to
capture the final tree.

**Capture 1 — `.bench/xcii224/final` (superseded: order-dependent split left 7 goals)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii224/final/emitted.tactic bytes=436265 sha256=4bc5ab67c2a96469783060574767c3fbc60735d8d716946fdbabfda91e539632
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"74fef09cbc9219337bd20c9d78a076ef3840408e390f23d26dc05cb5b95e89ae","subgoals":7,"snapshot_sha256":"f7e2915c9e83dc59913b098c7abe63a197a991cc78d9fbd0bcd6bd0fb6f07991","snapshot_bytes":338793,"verified_close":false}
EMITTED_SUBGOALS=7
cap.sh: group=3036817 rc=20 sampled_group_peak_rss_kb=159176 max_process_vmhwm_kb=155048
```

**Capture 2 — `.bench/xcii224/final2` (superseded: `ARM_VACCSTEPS_TAC` trips the XCII.221 pin)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii224/final2/emitted.tactic bytes=436110 sha256=87dcc7b884625bbc50fe84e50b828887f59ee5c338e3c695f04c0f92167bce3c
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"40ec38e3456aebc969d05595dfbc257fd298c2aaaa8104af602839ad77eefeac","subgoals":2,"snapshot_sha256":"a4ef4214bf8d1d347344c489d49dc90ac701dfa79845a986e15adbd8549e4e23","snapshot_bytes":93558,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=3044305 rc=20 sampled_group_peak_rss_kb=143164 max_process_vmhwm_kb=138296
```

**Capture 3 — `.bench/xcii224/final3` (FINAL TREE)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii224/final3/emitted.tactic bytes=436247 sha256=0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"7ea916630e861f74a5258ff119c354ce77347f9f62c9a019132585f944df172f","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=3086427 rc=20 sampled_group_peak_rss_kb=142764 max_process_vmhwm_kb=138024
```

The final tree's `emit` reproduces the captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii224/check3.tactic .bench/xcii224/final3/emitted.tactic
0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b  .bench/xcii224/check3.tactic
0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b  .bench/xcii224/final3/emitted.tactic
```

## 4. `list-goals` (`.bench/xcii224/final3/list-goals.txt`), verbatim

```
GOALS 2
GOAL index=0 hypotheses=43 conclusion=val (read X6 s16) + 2 EXP 64 * val (read X7 s16) + 2 EXP (2 * 64) * val (read X8 s16) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) /\ h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ word_add (word_shl (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) 3) (word x) = word_add (word x) (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\ word_add (word_shl (word_sub (word i) (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m)) 3) (word y) = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)) /\ word_sub (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m) (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) = word (MIN (i + 1) m - ((i + 1) - n))
GOAL index=1 hypotheses=44 conclusion=word_add (word i) (word 1) = word (i + 1) /\ 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s15) + val (read X6 s15)) + read (memory :> bytes (word z,8 * p)) s15 = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15)))
```

The full 90-line file (with every hypothesis) is at
`.bench/xcii224/final3/list-goals.txt`.

## 5. The two residuals — neither closed

**Goal 0 — inner prologue (`pc+0x10 → pc+0x50`).**  The condition is now decided
(`hypotheses=43`, including the asserted positive-extent condition), and the
residual is the five-part pure-arithmetic conjunction of §4: the three-word
accumulator `X6 + B·X7 + B²·X8 = B·h0 + l0 + Z[i]`, the two bounds
`h0,l0 < 2⁶⁴`, and the three pointer/index equalities `X14`, `X15`, `X10`.
What closes each:
- the bounds close by `ASM_REWRITE_TAC[]` (hyps 2,3);
- the three pointer/index equalities close by `CONV_TAC WORD_RULE` (verified in
  probe `p_g0b`);
- the accumulator is the remaining leaf.  It reduces to the carry-chain
  identity from the `adds/adcs/adc` accumulator facts plus the memory-transport
  `read (bytes64 z[i]) s16 = read (bytes64 z[i]) s0`; the transport is the
  missing piece here.  Not closed.

**Goal 1 — zero-trip outer body (`pc+0x10 → pc+0x84`).**  The taken branch is
now decided (hypothesis 24 is the negated machine condition) and the store's
sub-block non-overlap is in scope (`hypotheses 19–22`).  The residual is
`word_add (word i) (word 1) = word (i+1) /\ [outer conservation at i+1]`
(§4, `hypotheses=44`).  The conservation is the `CONSERV_ZERO` shape
(`A = C + Zi`, `A = B·C' + znew`, `B^i·C + (B^i·Zi + rest) = c + S`); the store
frame and accumulator chain that instantiate it are the missing pieces.  Not
closed.

## 6. Validation (actual output, final tree)

- `cargo test --offline` — `rc=0`; `151` `test result: ok` blocks; no `FAILED`,
  no `panicked`, no `error[`.  Log `.bench/xcii224/cargo-test.log`.
- `cargo clippy --offline --all-targets -- -D warnings` — clean:

  ```
      Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
      Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.42s
  cap.sh: group=3128812 rc=0 sampled_group_peak_rss_kb=1817068 max_process_vmhwm_kb=817076
  ```
- `cargo test --offline --test xcii224_ensures` — 3 passed; 0 failed.

## 7. Files changed

```
 M src/tools/emit.rs                         (inner_padown_close only: prologue/zero split)
?? tests/xcii224_ensures.rs                 (new: pins the branch-decision emission)
?? research/receipts/xcii224-ensures.md     (this file)
```

`emit.rs` was restored from HEAD before the three regions were spliced
programmatically (the editor reflowed the whole file on save; the restore keeps
the diff local): `git diff --stat -- src/tools/emit.rs` is `175 insertions,
12 deletions` (3 hunks), no whole-file reflow.  The two source pins
`tests/xcii210_body.rs` and `tests/xcii221_reindex.rs` pass unchanged because
the initial keeps `ARM_ACCSIM_TAC` as an `ORELSE` fallback and the split uses
`ARM_ACCSTEPS_TAC`, not `ARM_VACCSTEPS_TAC`.  No `src/tools/arith_derive/*`,
`src/bin/capture_outcome.rs`, `coverage.csv`, `TODO.md`, HOL source, prelude,
`.bench/hol-light-stamp3`, or `.bench/s2n-bignum-bench` change.

## 8. Evaluator

Not run.  The protocol (`research/receipts/xcii85-add-close.md` §4) is gated on
the capture reaching `Closed`; this capture is `Residual` at 2.  The retrieved
problem is present locally (`.bench/xcii162/madd/wd/…`), so the evaluator *could*
run, but there is no closed answer to judge.

## 9. Stop condition

Stopped after the final capture.  Exact goals: the two in §4.  Goal 0 and goal 1
are **not** closed; the count is **2** (unchanged from XCII.223), but the
residual in each is now pure arithmetic rather than the symbolic conditional PC
that blocked XCII.223.  No judge `OK`/`PROFILE` is claimed.

---

## 10. Append-only check (XCII.232, T11.43.6): the recorded sizes reproduce

No correction is needed for XCII.224; this note only records the mechanical
reproduction of §3 Capture 3.  Nothing above is edited.

```
$ stat -c '%s %n' .bench/xcii224/final3/emitted.tactic
436247 .bench/xcii224/final3/emitted.tactic
$ sha256sum .bench/xcii224/final3/emitted.tactic
0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b  .bench/xcii224/final3/emitted.tactic
$ target/debug/capture_outcome classify --transcript .bench/xcii224/final3/emitted.console \
    --exit-code 0 --problem 3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd \
    --attempt 7ea916630e861f74a5258ff119c354ce77347f9f62c9a019132585f944df172f
{"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"7ea916630e861f74a5258ff119c354ce77347f9f62c9a019132585f944df172f","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
```

Artifact `436247 B` / `0b92f6e8…`, snapshot `10780 B` / `d3d73df5…`: both match
§3 Capture 3 exactly.  The XCII.224 commit message's `436247 B` / `10780 B` are
correct.
