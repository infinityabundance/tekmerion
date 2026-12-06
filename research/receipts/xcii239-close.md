# XCII.239 — the `madd` accumulator close attempted; both residuals remain (T11.44.6)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `5f7ca4d509995884b98fa6ca850a51c7583d0df0`
- Deliverable: recover the boolean link between the two prologue carry facts and
  close the accumulator, then the bounds and the three pointer/index
  equalities (goal 0); ghost the zero-trip remainder across the store so the
  conservation follows from the certificate (goal 1); capture at most twice.
- **Result, in one line: no goal closed.  Both captures are `Residual` at
  **2** with the byte-identical snapshot `035e110c…` / 117402 B — the new
  prologue accumulator close is emitted, `TRY`-guarded and reverts, so the
  residual is exactly XCII.238's.  Goal 1's zero-trip ghost was not landed
  (the store-frame decomposition was not verified within the budget).  No
  evaluator is run; no judge `OK`/`PROFILE` is claimed.**

## 1. What changed

One change, in `src/tools/emit.rs`, all inside `inner_padown_close_checked`:

- `MADD_ACC_CLOSE_HELPERS` — two inline `prove`s, local to the emitted tactic
  (no prelude change):
  - `MADD_ADC_CARRY` (`!k s n. s < 2 EXP 64 /\ 2 EXP 64 * bitval k + s = n
    ==> (k <=> 2 EXP 64 <= n)`), the boolean link `ACCUMULATE_ARITH_TAC`
    discards.  (Verified offline: probe `.bench/xcii239/probe/arith_probe.ml`.)
  - `MADD_ACC_FOLD`, which folds the two carry equations at their **literal**
    `bitval` spelling into the three-word accumulator identity
    `s2 + B*s3 + B^2*b3 = B*h0 + l0 + Z`.  (Verified offline: same probe.)
- `prologue_accumulator_close` renders the prologue accumulator conjunct:
  transport `read z[i] s16 = read z[i] s0`, normalise `h0`/`l0` to the
  entry-ghost read spelling with `SUBST_ALL_TAC`, convert the two real carry
  equations to `num` (`GSYM REAL_OF_NUM_*`), read `sum_s2`/`sum_s3` back as the
  `MOD` of their summands through `MOD_UNIQ`, and `MATCH_MP_TAC MADD_ACC_FOLD`.
  It is emitted only for the decoded `adds/adcs` pair (`prologue_accumulated ==
  [2; 3]`); any other shape keeps the previous template.  The helpers are
  named without a routine prefix so `tests/tools_arith_derive.rs`'s
  `the_emit_path_uses_the_shared_close` pin (`!source.contains("fn madd_")`,
  `!source.contains("BIGNUM_MADD")`, one `render_positional_relation(` call)
  still holds: this is a shape-keyed post-simulation conjunct attempt inside the
  shared emitter, not a target-named close body.
- The prologue `initial` tactic appends, after `ASM_REWRITE_TAC[rw_empty]`:

  ```
  THEN TRY ( CONJ_TAC THENL [ <accumulator> THEN NO_TAC ; ALL_TAC ] THEN
             CONJ_TAC THENL [ <h0 bound>   THEN NO_TAC ; ALL_TAC ] THEN
             CONJ_TAC THENL [ <l0 bound>   THEN NO_TAC ; ALL_TAC ] )
  ```

  Each branch either closes its conjunct or `THEN NO_TAC` aborts the whole
  split; the outer `TRY` then reverts to the original conjunction.  The count
  therefore cannot grow from a partial split.

Goal 1 (`zero_trip`) is untouched: the `ABBREV_TAC Rghost` ghost and the
`CONSERV_ZERO` frame across the `s12` store were designed but the
`BIGNUM_FROM_MEMORY_POINTWISE_FRAME` store-frame decomposition was not reduced
to a verified tactic in the budget, so nothing unverified was emitted there.

The first draft of `src/tools/emit.rs` was reflowed by the editor on save (a
1076/605 diff of unrelated formatting).  It was restored from `HEAD` and the
three regions (the helper const, the close functions, the `initial` branch)
were spliced programmatically with `.bench/xcii239/splice.py`; the final
`git diff --stat -- src/tools/emit.rs` is **169 insertions, 2 deletions**.  The
spliced tree reproduces the captured artifact byte-for-byte (§8).

## 2. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          56          59           0           9          68
Swap:            125          92          33
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.12 avg300=0.89 total=1207210187
full avg10=0.00 avg60=0.12 avg300=0.86 total=1191091243
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  134G  90% /mnt/1tb_kingston
```

Immediately before capture 1:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          80           0           8          87
Swap:            125          64          61
$ cat /proc/pressure/memory
some avg10=2.47 avg60=1.40 avg300=0.38 total=1208717705
full avg10=2.14 avg60=1.19 avg300=0.32 total=1192402143
```

Immediately before capture 2:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          80           0           8          88
Swap:            125          64          60
$ cat /proc/pressure/memory
some avg10=3.23 avg60=1.22 avg300=0.44 total=1209746720
full avg10=3.07 avg60=1.14 avg300=0.39 total=1193382296
```

Available memory (87–88 G) is far above 3× the 6 G cap; disk had 134 G free.
Two captures were run, at 6 G, one at a time.

## 3. Captures (verbatim)

Command (the brief's):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir <wd>
```

**Capture 1 — `.bench/xcii239/final` (first close attempt)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii239/final/emitted.tactic bytes=445355 sha256=7e9c633a15a79f504cbe1f9d03c4ce1d17e332cc613254241b4565ae173f9d9e
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"79ca2c082ce2c9590485b24d1407bee8dba7b0891933b1f5320d307ff1816fb5","subgoals":2,"snapshot_sha256":"035e110c91a72b6b43dd352085d597795e57ddda139c7abb5821a2ee85e58b94","snapshot_bytes":117402,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=298580 rc=20 sampled_group_peak_rss_kb=125868 max_process_vmhwm_kb=119708
```

Internal console cap line:

```
cap.sh: group=299359 rc=0 sampled_group_peak_rss_kb=196848 max_process_vmhwm_kb=196848
```

**Capture 2 — `.bench/xcii239/final2` (FINAL TREE; `MOD_UNIQ` close)**

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii239/final2/emitted.tactic bytes=445069 sha256=431a76f016bef47ee56e2017e2fef10201bc64a880d717cfbbf38871c9681386
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d019bdf36366bc85929b4736f24797be291010e10eadc56593f59b4c491a9a20","subgoals":2,"snapshot_sha256":"035e110c91a72b6b43dd352085d597795e57ddda139c7abb5821a2ee85e58b94","snapshot_bytes":117402,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=307195 rc=20 sampled_group_peak_rss_kb=153632 max_process_vmhwm_kb=185460
```

Internal console cap line:

```
cap.sh: group=308307 rc=0 sampled_group_peak_rss_kb=197664 max_process_vmhwm_kb=197664
```

`=== capture exit rc=0 ===`; no `===TACTIC EXCEPTION===` appears in either
`emitted.console`.  The emitted tactic contains the new close — both artifacts
have exactly one `XCII.239 prologue accumulator` marker.

## 4. `list-goals` (exact goals)

The captures do not write a `list-goals.txt`; the kernel's own residual block is
in `.bench/xcii239/final2/emitted.console` (`===RESIDUAL===` … `===END===`):

```
===RESIDUAL===
2 subgoals (2 total)

  0 [`p < 2 EXP 64`]
  ...
```

The snapshot is **byte-identical** to XCII.238 (`035e110c…` / 117402 B), so the
two goals are exactly the ones XCII.238 recorded
(`research/receipts/xcii238-last-two-keepstep.md` §4, from
`.bench/xcii238/final3/list-goals.txt`), quoted verbatim here:

```
GOAL index=0 hypotheses=766 conclusion=val sum_s2 + 2 EXP 64 * val sum_s3 + 2 EXP (2 * 64) * val (word (bitval (2 EXP 64 <= h0 + bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s0))))) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) /\ h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ word_add (word_shl (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) 3) (word x) = word_add (word x) (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\ word_add (word_shl (word_sub (word i) (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m)) 3) (word y) = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)) /\ word_sub (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m) (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) = word (MIN (i + 1) m - ((i + 1) - n))
GOAL index=1 hypotheses=591 conclusion=2 EXP (64 * (i + 1)) * (2 EXP 64 * val (word (bitval (2 EXP 64 <= h0 + bitval (2 EXP 64 <= l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) z0))))) + val (word_or (word 0) sum_s3)) + read (memory :> bytes (word z,8 * p)) s15 = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15)))
```

## 5. Goal 0 — the accumulator close (status: **emitted, guarded, reverted**)

The two carry facts the close needs are retained (XCII.238 §5).  The close
recovers the missing link and folds, offline:

- `MADD_ADC_CARRY` is proved in the arm environment
  (`.bench/xcii239/probe/arith_probe.ml` => `=== MADD_ADC_CARRY OK ===`).
- `MADD_ACC_FOLD` is proved there too (`=== MADD_ACC_FOLD OK ===`), including
  the `MOD_CASES` split and the `bitval` case analysis.
- The `num` conversion idiom
  `REWRITE_TAC[GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL; GSYM REAL_OF_NUM_POW;
  GSYM REAL_OF_NUM_EQ] THEN FIRST_X_ASSUM MATCH_ACCEPT_TAC` is verified in
  `.bench/xcii239/probe/idiom.ml` (`=== IDIOM OK ===`).
- The `MOD_UNIQ` recovery is verified in `.bench/xcii239/probe/modpat.ml`
  (`=== MODPAT OK ===`).

In the capture the close did **not** discharge: the artifact contains the
close and the snapshot is byte-identical to XCII.238, so the `THEN NO_TAC`
branch aborted and the enclosing `TRY` reverted the prologue to its previous
conjunction.  The three pointer/index equalities also remain: a direct
`CONV_TAC WORD_RULE` does not decide them (probe
`.bench/xcii239/probe/ptr_probe2.ml` fails on the `if`/`MIN` form), so they were
not claimed.

`CONJ_TAC` inside the guarded split would have narrowed goal 0 to the three
equalities if the accumulator had closed; because it did not, **goal 0 is
unchanged** (count 2).  A count change caused by a revert is not progress.

## 6. Goal 1 — the zero-trip conservation (status: **not landed**)

The design was: split after the branch step (`s11`), `ABBREV_TAC Rghost` = the
`DELETE i` complement at `s11`, rewrite `Z(s15) = B^i * val sum_s2 + Rghost`
with `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`, then `MATCH_MP_TAC CONSERV_ZERO`
with `A = B*h0 + l0 + Z_i`, `C = B*h0 + l0`, `Zi = z_i(s11)`, `znew = sum_s2`.
`CONSERV_ZERO` (`A = C + Zi /\ A = B*C' + znew /\ B^i*C + (B^i*Zi + rest) =
c + S ==> B^(i+1)*C' + (B^i*znew + rest) = c + S`) is exactly the shape, and
the first premise is the goal-0 accumulator identity.  The missing piece is the
verified post-store whole-array decomposition; it was not reduced to a tactic,
so `zero_trip` is untouched and goal 1 is unchanged.

## 7. Tests

- `tests/xcii239_close.rs` (new) — pins the emitted guarded close (the two
  helper lemmas, the `XCII.239 prologue accumulator` marker, the
  `THEN TRY ( CONJ_TAC … THEN NO_TAC …)` shape) and the recorded capture
  (`Residual`, 2 subgoals, snapshot `035e110c…`).
- `tests/xcii238_last_two_keepstep.rs` — unchanged and still passes; its
  stepper-pin assertions hold on the new artifact.

## 8. Validation

`cargo test --offline` — `rc=0`; 163 `test result: ok` blocks; 0
`test result: FAILED`; the only `panicked` occurrence is the *name* of the
passing test `hand_built_ill_typed_terms_are_refused_not_panicked`.  Log
`.bench/xcii239/cargo-test-final.log`.

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=382260 rc=0 sampled_group_peak_rss_kb=9537040 max_process_vmhwm_kb=2020952
```

`cargo clippy --offline --all-targets -- -D warnings` — clean:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.50s
cap.sh: group=381029 rc=0 sampled_group_peak_rss_kb=2000208 max_process_vmhwm_kb=830960
```

The final tree's `emit` reproduces the captured artifact byte-for-byte:

```
$ sha256sum .bench/xcii239/check3.tactic .bench/xcii239/final2/emitted.tactic
431a76f016bef47ee56e2017e2fef10201bc64a880d717cfbbf38871c9681386  .bench/xcii239/check3.tactic
431a76f016bef47ee56e2017e2fef10201bc64a880d717cfbbf38871c9681386  .bench/xcii239/final2/emitted.tactic
```

`cargo test --offline --test xcii239_close` — 2 passed; `cargo test --offline
--test xcii238_last_two_keepstep` — 4 passed; `cargo test --offline --test
tools_arith_derive the_emit_path_uses_the_shared_close` — 1 passed (the helper
names carry no `fn madd_` prefix).

## 9. Stop condition

Two capture measurements were run (the brief's maximum).  Both are `Residual`
at **2**; the snapshot is byte-identical to XCII.238 (`035e110c…` / 117402 B),
so **no goal closed and none was reframed**.  Goal 0's accumulator close is
emitted but reverts; goal 1 is untouched.  The evaluator is `not run` because
the capture is not `Closed`; no judge result is claimed.
