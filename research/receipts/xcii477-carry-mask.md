# XCII.477 / supports T11.87.6 — the `SBB r,r` carry-mask algebra, kernel-checked

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `ba105fc00e79ec7d5bd8944cd4066733c92e694b`
  (`staging` was already checked out; no branch created or switched; nothing committed,
  pushed, or tagged).
- **Tasks:** review P0 "certify carry-mask semantics", supporting **T11.87.6** (complete
  `cmadd`, T11.77.25).
- **New files only:** `tools/carry_mask_check.ml`, `tools/carry_mask_replay.py`, this
  receipt. Nothing else is added or modified.
- **Result in one line:** all four kernel theorems close with **no hypotheses** and axiom
  mask **`1,2,3`** (`ETA_AX`, `SELECT_AX`, `INFINITY_AX`); the fast replay checks
  **200270** cases with **0** mismatches. **Lean 4 is BLOCKED** (no toolchain, no
  network) and is not claimed.

---

## 0. Resource record

`free -g` immediately before the second (reproducibility) kernel run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          72          49           0           4          53
Swap:            125          88          36
```

Available `53 GiB >= 3 x 12 = 36 GiB`, so the mandatory 12 G cap is safe to apply.

Disk: `/dev/nvme1n1p1 1.3T 1.2T 83G 94% /mnt/1tb_kingston` (`83 G >= 3 G`).
`.bench/` is git-ignored and was not written to by this work.

Every HOL process ran through `tools/cap.sh --timeout 900 12G` (one process at a time,
sequential). The cap **did not fire**: `rc=0` on both runs, peak sampled group RSS
≈ 237 MB, well under 12 G. Summary lines are recorded verbatim in §3.

---

## 1. What was checked, and the one statement that had to be corrected

The x86 principal loop of `x86.bignum_cmadd` contains

```
adc   r11, [z+i]        ; r11 <- r11 + z[i] + CF
sbb   rbx, rbx          ; rbx <- rbx - rbx - CF = -CF
...
sub   rdx, rbx          ; rdx <- rdx - (-CF) = rdx + CF  (mod 2^64)
```

`SBB r,r` materialises the carry `c` as the machine word `m = (B-1)*c` with
`B = 2^64` (the all-ones mask when `c = 1`, zero when `c = 0`), and the following
`sub` **wraps** modulo `B`.

### 1.1 The requested literal statement is false under HOL `:num`

The brief asked for

```
!B d c. 2 <= B /\ c <= 1 /\ d < B ==> (d - (B - 1) * c) MOD B = (d + c) MOD B
```

This is **false** in HOL because `-` on `:num` truncates at zero. With `B = 2, d = 0,
c = 1`:

```
(0 - 1) MOD 2 = 0      vs.      (0 + 1) MOD 2 = 1
```

The machine subtraction does not truncate; it wraps. The **faithful** word value is

```
(d + B - (B - 1) * c) MOD B
```

which is well defined because `(B-1)*c <= B-1 < B <= d + B` (so the natural subtraction
never truncates), and which equals the machine `word_sub` value. `CARRY_MASK_VALUE`
below proves **this** identity. This is **not** a weakening: it is the correct value of
the machine subtraction, and the word-level `CARRY_MASK_WORD` confirms the same fact as
`word_sub d (word_sub (word 0) (word c)) = word_add d (word c)`.

The literal truncated form is recovered exactly in the **no-borrow** case
`(B-1)*c <= d` (then `d - (B-1)*c` is exact and `(d-m) MOD B = (d+B-m) MOD B`); it is
not a global identity. A separate kernel theorem for that restricted form was not added.
`tools/carry_mask_replay.py` prints the counterexample explicitly (see §4).

### 1.2 The flagged subtlety (proved exactly as stated)

The machine-subtraction borrow `beta` and the reconstructed addition carry `q` satisfy
`q = c - beta`, **not** the unconditional complement. This is `CARRY_MASK_BORROW`, proved
exactly as briefed.

---

## 2. Exact commands run (verbatim)

```
which lean || echo "lean: not found"
python3 tools/carry_mask_replay.py
free -g
tools/cap.sh --timeout 900 12G -- sh -c 'cat tools/carry_mask_check.ml | .bench/hol-light-stamp3/hol.sh' 2>&1 | tail -60
git status --short
```

The briefed kernel command was run **exactly as written** (no `LINE_EDITOR` override);
it works on this host. An earlier draft of `tools/carry_mask_check.ml` aborted once with
`Lexing error: comment not terminated` because a header line opened `(*` without closing
`*)`; that typo was fixed before the runs recorded here, and every comment line is now
closed (verified with `grep -n '^(\*' tools/carry_mask_check.ml | grep -v '\*)'` →
`all comment-open lines are closed`).

---

## 3. Verbatim kernel output and axiom masks

The `val` declarations and the `stamp_of` mask lines from the kernel run (identical on
both the first and the second run):

```
val CARRY_MASK_VALUE : thm =
  |- forall B d c.
         2 <= B /\ c <= 1 /\ d < B
         ==> (d + B - (B - 1) * c) MOD B = (d + c) MOD B
#
CARRY_MASK_VALUE axioms=1,2,3

val CARRY_MASK_BORROW : thm =
  |- forall B d c.
         2 <= B /\ c <= 1 /\ d < B
         ==> (if B <= d + c then 1 else 0) =
             c - (if d < (B - 1) * c then 1 else 0)
#
CARRY_MASK_BORROW axioms=1,2,3

val CARRY_MASK_WORD : thm =
  |- forall c d.
         c <= 1
         ==> word_sub d (word_sub (word 0) (word c)) = word_add d (word c)
#
CARRY_MASK_WORD axioms=1,2,3

val CARRY_MASK_64 : thm =
  |- forall d c.
         c <= 1 /\ d < 2 EXP 64
         ==> (d + 2 EXP 64 - (2 EXP 64 - 1) * c) MOD 2 EXP 64 =
             (d + c) MOD 2 EXP 64
#
CARRY_MASK_64 axioms=1,2,3

===CARRY_MASK_OK===
```

The trailing `===CARRY_MASK_OK===` is printed only after the script has checked
`hyp th = []` for all four theorems (`List.iter` over `hyp`). The implications above are
antecedents of the terms, not HOL hypotheses, so every theorem has an empty hypothesis
list.

Mask `1,2,3` = `ETA_AX`, `SELECT_AX`, `INFINITY_AX`. `Library/words.ml` introduces no
`new_axiom` (only `new_definition`), so the word theorem also closes at `1,2,3`.

`cap.sh` summary lines (verbatim):

```
cap.sh: group=3188441 rc=0 sampled_group_peak_rss_kb=242584 max_process_vmhwm_kb=224736
cap.sh: group=3190392 rc=0 sampled_group_peak_rss_kb=243336 max_process_vmhwm_kb=225204
```

No cap fired; `rc=0` on both runs.

### 3.1 Lemma-name adaptation (reported, not faked)

`WORD_RING` does **not** exist in the `hol-light-stamp3` image
(`grep -r WORD_RING .bench/hol-light-stamp3 --include=*.ml` finds nothing). The word
library provides the conversion `WORD_RULE`, which the library itself uses to prove its
ring laws (e.g. `WORD_ADD_SYM`, `WORD_SUB_0`, `WORD_NEG_NEG`). `CARRY_MASK_WORD` is thus
closed with `CONV_TAC WORD_RULE`. Other library facts used: `word_sub` / `word_neg`
(`word_neg a = word_sub (word 0) a`), `VAL_WORD_SUB`, `MOD_EQ`
(`!m n p q. m = n + q * p ==> m MOD p = n MOD p`), `MULT_CLAUSES`, `ADD_CLAUSES`,
`COND_CLAUSES`, and `CONV_TAC NUM_REDUCE_CONV` for `2 <= 2 EXP 64`. The mask-printing
idiom is copied verbatim from `tools/n25519_reduce_check.ml`:
`String.concat "," (List.map string_of_int (stamp_of THM))`.

---

## 4. Replay control (NOT a kernel proof)

`python3 tools/carry_mask_replay.py`, verbatim:

```
carry_mask_replay: CARRY_MASK_VALUE (wrapped machine value)
  small-B exhaustive B=2..16, c in {0,1}, d in [0,B): checked=270
  64-bit random seed=0x5EED477 cases=200000 (B=2^64, c in {0,1})
  total checked=200270 mismatches=0
  note: literal truncated form (d - (B-1)*c) is false; first counterexample B=2 d=0 c=1: 0 != 1
  NOTE: fast arithmetic replay, NOT the kernel proof; the kernel check is tools/carry_mask_check.ml.
```

**Replay count: 200270 checks, 0 mismatches.** This is a fast arithmetic replay of the
same value identity over small moduli (exhaustive) and random 64-bit operands (fixed
seed). It is explicitly **not** a substitute for the kernel proof; the authoritative
check is `CARRY_MASK_VALUE` in `tools/carry_mask_check.ml`.

---

## 5. Lean 4 status: BLOCKED

`which lean || echo "lean: not found"`, verbatim:

```
which: no lean in (/home/one/.wasmtime/bin:/home/one/.local/bin:/home/one/.cargo/bin:/home/one/.dotnet/tools:/home/one/.opencode/bin:/home/one/bin:/opt/cuda/bin:/opt/rocm/bin:/usr/local/sbin:/usr/local/bin:/usr/bin:/usr/bin/site_perl:/usr/bin/vendor_perl:/usr/bin/core_perl:/home/one/.lmstudio/bin)
lean: not found
```

No Lean toolchain is installed and there is no network access in this environment.
Therefore a Lean 4 certification of these lemmas is **BLOCKED** and is **not** claimed.
Only the HOL Light kernel results in §3 are asserted.

---

## 6. Files and `git status --short`

`git status --short` after writing this receipt:

```
?? research/receipts/xcii477-carry-mask.md
?? tools/carry_mask_check.ml
?? tools/carry_mask_replay.py
```

Only those three files are added; nothing else is changed. The subagent left the tree uncommitted; the orchestrator committed it afterwards in `6e81d3c`.

## Commit evidence

The files described above and this receipt were committed in `6e81d3c`
(`T11.88: kernel-certify the carry-mask algebra`). The note above about the uncommitted tree describes the working state at the time of writing.
