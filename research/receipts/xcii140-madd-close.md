# XCII.140 — the two missing kernel steps for ARM `bignum_madd`, emitted and attempted (T11.26.1 / T11.7.1)

**Task.** XCII.139 left the `madd` close refusing with the inner accumulator recursion and the
terminal `nsum`/`lowdigits` bridge as placeholders (`<start> <stop>`, `NSUM_CLAUSES, …`). This
receipt emits both steps concretely from typed data and the decoded plan, verifies the bridge
lemmas in the **genuine** prelude (they are not the cheated shared-library prefix), and attempts
the close.

**Verdict: the two steps are emitted; the close does not complete.** The emitter now renders

1. `ENSURES_WHILE_PADOWN_TAC` over the **decoded** diagonal extent
   `(MIN (k + 1) m) - ((k + 1) - n)` — the decoded `b - a`, not a constant — at the decoded inner
   head/test `pc + 0x50` / `pc + 0x70`; and
2. the terminal bridge over the exact goal
   `bignum_from_memory(z,val p) = lowdigits (a * b + c) (val p)`, citing the genuine
   `BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`, `NSUM_SUPERSET`, `BIGNUM_FROM_MEMORY_EQ_LOWDIGITS`.

They are *rendered*, not applied: the body that relates the abstract inner index to the decoded
descending counter is still not emitted, and the bridge has not been run against the composed
relation. A sealed-environment kernel capture (no upstream proof read) applies the generated
outer-loop candidate and leaves the **exact** residual goal state quoted in §5. No `answer.txt` is
produced, no judge `OK` is claimed, and both `madd` rows stay `superseded`.

---

## 1. Environment

`free -g` before the work (AGENTS §7):

```
               total        used        free      shared  buff/cache   available
Mem:             125          35          51           0          39          89
Swap:            125          31          94
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          37          46           0          41          87
Swap:            125          29          96
```

Cap = `min(12 G, available/3) = min(12 G, 29 G) = 12 G`. Every build/test/clippy and every
`emit`/anchor/capture run went through `tools/cap.sh`, one process at a time: 8 G for
cargo build/test/clippy, 4 G for `emit`/anchors, 12 G for the stamp3 capture. No cap was raised
mid-run; no HOL rebuild; no network.

Disk (≥ 3 GB required):

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  160G  88% /mnt/1tb_kingston
```

---

## 2. The emitted inner accumulator recursion (requirement 1)

`src/tools/arith_derive/positional.rs` adds `KernelPlan` (the decoded loop geometry) and
`PositionalRelation::inner_recursion`. The variant follows the decoded inner direction
(`down`), the extent is `b - a` from the decoded `csel`/`subs` start/stop, and the invariant is
the typed inner summary re-indexed to the remaining count `i`. Verbatim from the final
`emit --mode answer` (`.../xcii140/madd/emit.log`):

```
inner recursion:
  (* inner accumulator recursion over the decoded diagonal b - a = (MIN (k + 1) m) - ((k + 1) - n) *)
  ENSURES_WHILE_PADOWN_TAC `(MIN (k + 1) m) - ((k + 1) - n):num` `0`
    `pc + 0x50` `pc + 0x70`
    `\i s. x6@i + 2 EXP 64*x7@i + 2 EXP 64^2*x8@i = x6@0 + 2 EXP 64*x7@0 + 2 EXP 64^2*x8@0 + seq_sum (\k. (x11 k * x12 k)) N`
```

- The extent is the **decoded diagonal**, not a constant: `MIN (k+1) m` is the decoded
  `stop` (`csel x12, x11, x2, lo`) and `(k+1) - n` is the decoded `start`
  (`csel x11, x11, xzr, hs`), both read from the CFG plan and the parsed operands.
- `PADOWN` takes `(b, a)`; the extent the setup computes inside `sth` is `b - a` (the
  `EXISTS_TAC [`b - a:num`; …]` in `rth`, `setup.ml` 22516). The emitted `b` is the full diagonal
  length `(MIN (k+1) m) - ((k+1) - n)` and `a` is `0`; the two renderings agree.
- The invariant is `PositionalRelation::inner_summary` at `@N` re-indexed to `@i`. **Open:** the
  register/state lowering (`x6` → `read X6 s`, the limb sequence `x11 k` → `bigdigit a …`) is the
  emitted body's obligation and is *not* produced; the tactic is a typed skeleton, not yet a
  kernel-applyable loop invariant. This is stated, not hidden.

## 3. The emitted terminal bridge (requirement 2)

`PositionalRelation::terminal_bridge` renders the exact exit goal shape and the genuine setup
lemmas. Verbatim:

```
terminal bridge:
  (* terminal bridge: the exact exit goal shape *)
  (*   bignum_from_memory(z,val p) = lowdigits (a * b + c) (val p) *)
  REWRITE_TAC[BIGNUM_FROM_MEMORY_EQ_LOWDIGITS] THEN
  MP_TAC(ISPECL [`a:num`; `m:num`] BIGDIGITSUM_WORKS) THEN
  MP_TAC(ISPECL [`b:num`; `n:num`] BIGDIGITSUM_WORKS) THEN
  REWRITE_TAC[NSUM_NSUM_PRODUCT; FINITE_NUMSEG_LT] THEN
  MATCH_MP_TAC NSUM_SUPERSET THEN
  REWRITE_TAC[SUBSET; LOWDIGITS_CLAUSES; FINITE_NUMSEG_LT] THEN
  REPEAT STRIP_TAC THEN ASM_ARITH_TAC
```

### 3.1 Lemma verification — genuine, not the cheated shared-library prefix

The brief asks that the lemmas be in the genuine setup and not the cheated prefix. The result is
mixed and stated exactly:

| lemma | in `retrieve-problem` setup | proof there | genuine proof |
|---|---|---|---|
| `BIGDIGITSUM_WORKS` | yes, `setup.ml:34498` | `prove (…, CHEAT_TAC)` — **cheated prefix** | `common/bignum.ml:19-22`, `REWRITE_TAC[bigdigit; EXP_MULT; DIGITSUM_WORKS]`; also `x25_prelude_arm.ml:42028-42031` (0 `CHEAT_TAC` in that prelude) |
| `NSUM_NSUM_PRODUCT` | via `open Hol_lib` | genuine core | `hol-light/iterate.ml:1684`, `ITERATE_ITERATE_PRODUCT` |
| `NSUM_SUPERSET` | via `open Hol_lib` | genuine core | `hol-light/iterate.ml:1469`, `ITERATE_SUPERSET` |
| `BIGNUM_FROM_MEMORY_EQ_LOWDIGITS` | `setup.ml:35208` | `CHEAT_TAC` in the retrieve prefix | proved upstream in the s2n-bignum library; present in the genuine prelude (`x25_prelude_arm.ml:43102`, `REWRITE_TAC[BIGNUM_FROM_MEMORY_STEP; LOWDIGITS_CLAUSES]`) |
| `LOWDIGITS_CLAUSES` | `setup.ml:34551` | `CHEAT_TAC` in the retrieve prefix | `x25_prelude_arm.ml:42107` (0 `CHEAT_TAC` in that prelude) |

So `BIGDIGITSUM_WORKS` **does** exist in the retrieve output, but its proof there is `CHEAT_TAC`:
it *is* the cheated shared-library prefix. Its genuine proof is upstream `common/bignum.ml` and is
present un-cheated in the approved sealed prelude `.bench/xcii34/gen/x25_prelude_arm.ml`
(`grep -c CHEAT_TAC` = 0). The two `NSUM` lemmas are genuine HOL Light core. The bridge therefore
cites genuine lemmas; it does **not** introduce or rest on a `CHEAT_TAC` prefix of its own.
`BIGNUM_FROM_MEMORY_EQ_LOWDIGITS` is cheated in the retrieve prefix but proved upstream; the same
caveat is recorded for it because it appears in the theorem's own statement library.

**Open:** the bridge is an instantiation skeleton. The two `DIGITSUM`/`NSUM` rewrites are ordered
for the intended goal shape, but the tactic has not been run against the composed relation, so its
exact subgoal sequence is not verified.

---

## 4. The close attempt (requirement 3)

Problem materialised locally (no network):

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii140/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
```

`emit --mode answer` (capped, the brief's command):

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii140/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
...
REFUSED at close: ... the two kernel steps are now emitted above ... No answer is emitted and no judge OK is claimed ...
cap.sh: group=2142749 rc=1 ...
emit_rc=1        answer.txt ABSENT
```

Because `answer.txt` is absent, `combine-answer-and-setup.py` and `run-answers.sh` were correctly
not run: there is no answer to combine or evaluate, and an empty answer would be neither an `OK`
nor a `PROFILE`. **No judge `OK`, no `PROFILE`, no answer size, no answer SHA.**

### 4.1 A real kernel capture of the emitted outer step

To report an exact goal state rather than a summary, a generated **partial** candidate
(`TEKMERION_PARTIAL=1 … --mode partial`, `outer_loop_partial_tactic`) was applied in the sealed
environment: the stamp3 kernel `.bench/hol-light-stamp3`, the approved genuine prelude
`.bench/xcii34/gen/x25_prelude_arm.cmx` + `x25_defs.cmx`, the machine code built from the ELF
(`define_from_elf`), and the goal from the retrieved statement. The upstream `bignum_madd.ml` was
**not read** and was not on the load path. The candidate is generated (intro + decoded frame +
the decoded outer `ENSURES_WHILE_UP_TAC`), not hand-written:

```
W64_GEN_TAC `p:num` THEN W64_GEN_TAC `m:num` THEN W64_GEN_TAC `n:num` THEN
W64_GEN_TAC `z:num` THEN W64_GEN_TAC `x:num` THEN W64_GEN_TAC `y:num` THEN
X_GEN_TAC `a:num` THEN X_GEN_TAC `b:num` THEN X_GEN_TAC `c:num` THEN
X_GEN_TAC `pc:num` THEN
REWRITE_TAC[NONOVERLAPPING_CLAUSES] THEN
REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; fst BIGNUM_MADD_EXEC] THEN
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
PRINT_GOAL_TAC THEN
ASM_CASES_TAC `p:num = 0` THENL
[ ALL_TAC;
  ENSURES_WHILE_UP_TAC `p:num` `pc + 0x10` `pc + 0x84`
    `\k s. read X9 s = word k /\ read X0 s = word p /\ read X1 s = z /\
           read X3 s = x /\ read X5 s = y` THEN
  PRINT_GOAL_TAC THEN ASM_REWRITE_TAC[] ]
```

Command (full transcript `.bench/xcii140/madd/capture.outlog`, 22,274 lines):

```
$ tools/cap.sh --timeout 1800 12G -- .bench/xcii140/madd/capture/capture.exe
===RESIDUAL===
2 subgoals (2 total)
...
===END===
cap.sh: group=2128723 rc=0 sampled_group_peak_rss_kb=186148 max_process_vmhwm_kb=158688
```

There is **no `===TACTIC EXCEPTION===`**: the generated opening and the decoded outer loop tactic
apply. The exact remaining goal state (verbatim, `.bench/xcii140/madd/residual.txt`) is:

```
`ensures arm
 (\s. … read PC s = word pc /\ (read X0 s = word p /\ … read X5 s = word y) /\
      bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\
      bignum_from_memory (word z,p) s = c)
 (\s. read PC s = word (pc + 144) /\
      bignum_from_memory (word z,p) s = lowdigits (a * b + c) p /\
      (m + n <= p
       ==> 2 EXP (64 * p) * val (read X0 s) + bignum_from_memory (word z,p) s = a * b + c))
 (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,,
  MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)])`
```

After the emitted outer tactic the first subgoal is the conjunction of the four outer obligations
(init `pc+16`, **body** `pc+16 → pc+132`, back `pc+132 → pc+16`, exit `pc+132 → pc+144`). The
**body** obligation — where the inner accumulator recursion lives — is, verbatim:

```
 (forall i.
      i < p /\ ~(i = p) /\ 0 < p
      ==> ensures arm
          (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
               read PC s = word (pc + 16) /\ read X9 s = word i /\
               read X0 s = word p /\ read X1 s = z /\
               read X3 s = x /\ read X5 s = y)
          (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\
               read PC s = word (pc + 132) /\ read X9 s = word (i + 1) /\
               read X0 s = word p /\ read X1 s = z /\
               read X3 s = x /\ read X5 s = y)
          (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,,
           MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,,
           MAYCHANGE [memory :> bignum (word z,p)])) /\
```

and the exit obligation is:

```
 ensures arm
 (\s. … read PC s = word (pc + 132) /\ read X9 s = word p /\ …)
 (\s. read PC s = word (pc + 144) /\
      bignum_from_memory (word z,p) s = lowdigits (a * b + c) p /\
      (m + n <= p ==> 2 EXP (64 * p) * val (read X0 s) +
                      bignum_from_memory (word z,p) s = a * b + c))
 (MAYCHANGE …)
```

The second subgoal is the zero-trip branch under `p = 0`.

### 4.2 What is still missing, precisely

The emitted inner recursion targets the inner loop that begins at `pc + 0x50`, inside the body
obligation's `pc+16 → pc+132` region. Reaching it requires the decoded outer-body preamble
(`csel`/`subs` computing `start`, `stop`, `N_k`) to be simulated down to `pc + 0x50`; that body is
not emitted, so the inner tactic cannot yet be applied. Correspondingly the terminal bridge needs
the composed relation on the exit obligation; that instantiation is emitted but not run. The
blocker is **proof plumbing**: the register/state lowering of the typed invariant and the outer-body
simulation. The arithmetic (`A < B^3` replayed `Proved`, residue
`3138550867693340381917894711603833208041954350195162480640`; `V_k = 2 EXP 64*x7 + x6`, terminal
`V_(p-1) ∈ {0,1}`) is unchanged from XCII.137/XCII.138 and still holds.

---

## 5. Code change

| file | change |
|---|---|
| `src/tools/arith_derive/positional.rs` | `PositionalRefusal::NoInner`; `KernelPlan` (decoded loop geometry + `diagonal_start`/`diagonal_stop`/`diagonal_extent`); `PositionalRelation::{inner_invariant, inner_recursion, terminal_bridge}`; `render_kernel_steps` |
| `src/tools/emit.rs` | the `VarArith::Madd` arm builds `KernelPlan` from the decoded plan and parsed statement and emits both steps; a generated `outer_loop_partial_tactic` behind `TEKMERION_PARTIAL` (162 insertions / 1 deletion, confined to the arm and the new helper) |
| `tests/tools_arith_derive.rs` | three tests (§6) |

`git diff --stat`:

```
 src/tools/arith_derive/positional.rs | 141 +++++++++++++++++++++++++++++++++++++++
 src/tools/emit.rs                    | 162 ++++++++++++++++++++++++++++++++++++++-
 tests/tools_arith_derive.rs          | 111 +++++++++++++++++++++++++++++++++++++-
```

No reformatting of `emit.rs`: the change is 162 insertions and 1 deletion, and no anchor path
reaches the `madd` arm.

---

## 6. Tests and clippy

Three new tests:

| test | what it pins |
|---|---|
| `the_inner_recursion_uses_the_decoded_diagonal` | the emitted constructor is `ENSURES_WHILE_P*_TAC`; the extent is exactly `(MIN (k + 1) m) - ((k + 1) - n)`; the decoded head/test are `pc + 0x50`/`pc + 0x70`; no placeholder remains; renaming the typed operand changes the extent; no inner loop ⇒ `NoInner` |
| `the_terminal_bridge_names_the_genuine_lemmas_and_goal` | the exact goal `bignum_from_memory(z,val p) = lowdigits (a * b + c) (val p)`; `BIGDIGITSUM_WORKS`, `NSUM_NSUM_PRODUCT`, `NSUM_SUPERSET`, `BIGNUM_FROM_MEMORY_EQ_LOWDIGITS` cited; renaming an operand changes the bridge |
| `the_kernel_steps_are_both_emitted` | both sections are rendered together from the typed relation |

Targeted suite:

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 112 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Full suite (103 result lines, `.bench/xcii140/cargo-test.log`):

```
result_lines=103 passed=1240 failed=0 ignored=7
0 error lines
test accepted_count_matches_the_verdict_csvs ... ok
```

The 1,237 of XCII.139 plus the 3 new tests. `accepted_count_matches_the_verdict_csvs` passes, so
the ledger is untouched at **253**.

Clippy:

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.90s
cap.sh: group=2143008 rc=0 ...
```

rc = 0, no warning.

---

## 7. Six anchors byte-identical

`emit` and `emit_x86` rebuilt from this final tree, then all six anchors re-emitted, one capped
process at a time, into `/tmp/anchors140/` (nothing under `.bench/s2n-bignum-bench` was written):

```
$ sha256sum /tmp/anchors140/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   (377206 B)
```

All six match the published identities and byte counts.

---

## 8. What this does **not** prove

- **No kernel proof ran to completion and no answer was emitted.** `emit --mode answer` refuses at
  the close (`rc=1`), so `combine-answer-and-setup.py` / `run-answers.sh` were not run. No judge
  `OK`, no `PROFILE`, no answer size/SHA.
- **The emitted steps are not applied.** The inner recursion is a typed tactic skeleton over the
  decoded diagonal; its register/state lowering and the outer-body simulation are not emitted. The
  bridge names the genuine lemmas and the exact goal but has not been run. The sealed capture
  reports the exact remaining goal (§4.1), not a close.
- **`BIGDIGITSUM_WORKS` is cheated in the retrieve prefix** (`setup.ml:34498`, `CHEAT_TAC`). The
  bridge relies on its genuine upstream proof (`common/bignum.ml`), present un-cheated in the
  approved prelude, and on the genuine core `NSUM` lemmas. It does not add a `CHEAT_TAC` prefix.
- **Scope.** Base `B = 2^64`, `p` a 64-bit word count, equality case `m+n ≤ p`. Nothing is claimed
  for `m+n > p`.
- **Rows.** Both `madd` rows stay `superseded`; the ledger is untouched at 253; the six anchors and
  the full suite are the non-regression evidence.

## 9. Reproduce

```
$ free -g
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii140/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii140/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt   # rc=1, absent
$ TEKMERION_PARTIAL=1 ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode partial \
    --out ../../.bench/xcii140/madd/partial.txt
$ .bench/xcii140/madd/capture.sh .bench/xcii140/madd/partial.txt   # sealed prelude, no upstream read
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
